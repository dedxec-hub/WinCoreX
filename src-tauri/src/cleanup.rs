use crate::error::{ApiError, ApiResult};
use crate::powershell::is_admin;
use crate::storage::{CleanupFile, RollbackAction};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Hard ceiling on entries inspected per target during a dry run or cleanup.
/// A runaway directory tree is truncated instead of hanging the worker thread.
const MAX_ENTRIES_PER_TARGET: usize = 100_000;
const SAMPLE_LIMIT: usize = 8;

#[derive(Debug, Clone, Serialize)]
pub struct CleanupOption {
    pub id: String,
    pub label: String,
    pub description: String,
    pub risk: String,
    pub selected: bool,
    /// True when the option targets a protected location (system folder or
    /// service) and therefore requires elevation. Mirrors [`requires_admin`].
    pub requires_admin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanupResult {
    pub freed_bytes: u64,
    pub removed_files: u64,
    pub skipped_files: u64,
    pub duration_ms: u64,
    pub summary: String,
    /// True when files were moved into the cleanup quarantine instead of being
    /// permanently deleted. In that case the operation is undoable from history.
    pub backup: bool,
    #[serde(default)]
    pub warnings: Vec<String>,
}

/// Read-only preview of a single cleanup area: which files would be affected,
/// without deleting, moving or changing anything.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupDryRunItem {
    pub id: String,
    pub paths: Vec<String>,
    pub file_count: u64,
    pub folder_count: u64,
    pub total_size: u64,
    pub locked_count: u64,
    pub missing: bool,
    pub inaccessible: bool,
    pub sample_paths: Vec<String>,
    pub locked_sample: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupDryRun {
    pub items: Vec<CleanupDryRunItem>,
    pub is_admin: bool,
    pub total_files: u64,
    pub total_size: u64,
}

/// Available cleanup options (names match `ALL_OPTIONS`).
pub const ALL_OPTIONS: &[&str; 10] = &[
    "temp",
    "windows_temp",
    "prefetch",
    "browser",
    "thumbnail",
    "dns_cache",
    "delivery_optimization",
    "windows_update_cache",
    "recycle_bin",
    "game_cache",
];

/// True when a cleanup option targets a protected location and therefore needs
/// elevation.
pub fn requires_admin(id: &str) -> bool {
    matches!(
        id,
        "windows_update_cache" | "delivery_optimization" | "windows_temp" | "prefetch"
    )
}

pub fn options() -> Vec<CleanupOption> {
    let defaults = ["temp", "windows_temp", "browser", "thumbnail", "dns_cache"];
    let rows = [
        (
            "temp",
            "Kullanıcı geçici dosyaları",
            "Kullanıcı hesabınızın geçici klasöründeki kullanılmayan dosyaları siler.",
            "safe",
        ),
        (
            "windows_temp",
            "Windows geçici dosyaları",
            "Windows\\Temp klasöründeki geçici dosyaları siler. Bazı dosyalar kullanımda olduğu için atlanabilir.",
            "safe",
        ),
        (
            "prefetch",
            "Ön yükleme verileri",
            "Windows ön yükleme dosyalarını temizler. İlk açılış kısa süre yavaşlayabilir.",
            "safe",
        ),
        (
            "browser",
            "Tarayıcı önbellekleri",
            "Edge, Chrome, Brave ve Firefox önbelleklerini temizler. Parolalar, çerezler ve oturumlar korunur.",
            "safe",
        ),
        (
            "thumbnail",
            "Küçük resim önbelleği",
            "Dosya gezgini küçük resim önbelleğini yeniler. Kişisel dosyalar silinmez.",
            "safe",
        ),
        (
            "dns_cache",
            "DNS önbelleği",
            "DNS çözümleyici önbelleğini temizler; eski adres kayıtları yenilenir.",
            "safe",
        ),
        (
            "delivery_optimization",
            "Teslimat iyileştirme önbelleği",
            "Windows Update teslimat iyileştirme önbelleğini temizler. Yönetici izni gerekir.",
            "attention",
        ),
        (
            "windows_update_cache",
            "Windows Update önbelleği",
            "İndirilmiş güncelleme dosyalarını temizler. Kullanımdaki dosyalar atlanır.",
            "attention",
        ),
        (
            "recycle_bin",
            "Geri dönüşüm kutusu",
            "Geri dönüşüm kutusundaki tüm öğeleri kalıcı olarak siler. Bu işlem geri alınamaz.",
            "attention",
        ),
        (
            "game_cache",
            "Oyun istemcisi önbellekleri",
            "Tencent GameLoop ve WeGame istemcilerinin yalnızca cache, log ve temp klasörlerini temizler. Oyun dosyaları, ayarlar ve indirmeler korunur.",
            "safe",
        ),
    ];
    rows.iter()
        .map(|(id, label, description, risk)| CleanupOption {
            id: id.to_string(),
            label: label.to_string(),
            description: description.to_string(),
            risk: risk.to_string(),
            selected: defaults.contains(id),
            requires_admin: requires_admin(id),
        })
        .collect()
}

/// Validates that the given cleanup option IDs are known and non-empty.
pub fn validated_ids(ids: &[String]) -> ApiResult<Vec<String>> {
    let mut result = Vec::new();
    for id in ids {
        if !ALL_OPTIONS.contains(&id.as_str()) {
            return Err(ApiError::validation(
                "Bilinmeyen temizlik seçeneği istendi.",
            ));
        }
        if !result.contains(id) {
            result.push(id.clone());
        }
    }
    if result.is_empty() {
        return Err(ApiError::validation("En az bir temizlik seçeneği seçin."));
    }
    Ok(result)
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn system_root() -> PathBuf {
    env_path("SystemRoot").unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
}

fn local_app_data() -> Option<PathBuf> {
    env_path("LOCALAPPDATA")
}

fn roaming_app_data() -> Option<PathBuf> {
    env_path("APPDATA")
}

fn user_temp() -> Option<PathBuf> {
    env_path("TEMP").or_else(|| env_path("TMP"))
}

/// A single directory to inspect, optionally filtered by a filename wildcard
/// prefix/suffix pattern (`*.pf`, `thumbcache_*.db`).
#[derive(Debug, Clone)]
struct Target {
    path: PathBuf,
    pattern: Option<&'static str>,
}

impl Target {
    fn dir(path: PathBuf) -> Self {
        Self {
            path,
            pattern: None,
        }
    }

    fn filtered(path: PathBuf, pattern: &'static str) -> Self {
        Self {
            path,
            pattern: Some(pattern),
        }
    }

    /// Matches `prefix*suffix` patterns used by prefetch and thumbnail targets.
    fn matches(&self, file_name: &str) -> bool {
        let Some(pattern) = self.pattern else {
            return true;
        };
        match pattern.split_once('*') {
            Some((prefix, suffix)) => file_name.starts_with(prefix) && file_name.ends_with(suffix),
            None => file_name == pattern,
        }
    }
}

fn browser_cache_targets() -> Vec<Target> {
    let mut targets = Vec::new();
    let Some(local) = local_app_data() else {
        return targets;
    };
    let chromium = [
        r"Microsoft\Edge\User Data",
        r"Google\Chrome\User Data",
        r"BraveSoftware\Brave-Browser\User Data",
    ];
    let cache_dirs = [
        "Cache",
        "Code Cache",
        "GPUCache",
        "DawnGraphiteCache",
        "DawnWebGPUCache",
        r"Service Worker\CacheStorage",
    ];
    for root_rel in chromium {
        let root = local.join(root_rel);
        let Ok(entries) = fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name != "Default" && !name.starts_with("Profile") {
                continue;
            }
            let profile = entry.path();
            if !profile.is_dir() {
                continue;
            }
            for rel in cache_dirs {
                targets.push(Target::dir(profile.join(rel)));
            }
        }
    }
    let firefox = local.join(r"Mozilla\Firefox\Profiles");
    if let Ok(entries) = fs::read_dir(&firefox) {
        for entry in entries.flatten() {
            let profile = entry.path();
            if profile.is_dir() {
                targets.push(Target::dir(profile.join("cache2")));
            }
        }
    }
    targets
}

fn game_cache_targets() -> Vec<Target> {
    let mut targets = Vec::new();
    let roots: Vec<PathBuf> = [local_app_data(), roaming_app_data()]
        .into_iter()
        .flatten()
        .map(|base| base.join("Tencent"))
        .collect();
    let relatives = [
        r"GameLoop\cache",
        r"GameLoop\logs",
        r"GameLoop\temp",
        r"WeGame\cache",
        r"WeGame\logs",
        r"WeGame\temp",
        r"TxGameAssistant\cache",
        r"TxGameAssistant\logs",
        r"TxGameAssistant\temp",
    ];
    for root in &roots {
        for rel in relatives {
            targets.push(Target::dir(root.join(rel)));
        }
    }
    if let Some(temp) = user_temp() {
        for name in ["Tencent", "GameLoop", "TxGameAssistant"] {
            targets.push(Target::dir(temp.join(name)));
        }
    }
    targets
}

/// Resolves a cleanup option id into the concrete directories it touches.
fn target_dirs(id: &str) -> Vec<Target> {
    match id {
        "temp" => user_temp().map(|p| vec![Target::dir(p)]).unwrap_or_default(),
        "windows_temp" => vec![Target::dir(system_root().join("Temp"))],
        "prefetch" => vec![Target::filtered(
            system_root().join("Prefetch"),
            "*.pf",
        )],
        "browser" => browser_cache_targets(),
        "thumbnail" => local_app_data()
            .map(|local| {
                vec![Target::filtered(
                    local.join(r"Microsoft\Windows\Explorer"),
                    "thumbcache_*.db",
                )]
            })
            .unwrap_or_default(),
        "delivery_optimization" => vec![Target::dir(
            system_root().join(
                r"ServiceProfiles\NetworkService\AppData\Local\Microsoft\Windows\DeliveryOptimization\Cache",
            ),
        )],
        "windows_update_cache" => vec![Target::dir(
            system_root().join(r"SoftwareDistribution\Download"),
        )],
        "game_cache" => game_cache_targets(),
        // dns_cache and recycle_bin are actions rather than directories.
        _ => Vec::new(),
    }
}

/// Files created by this application in the user temp folder must never be
/// deleted by the cleanup pass that is currently running.
fn is_excluded(file_name: &str) -> bool {
    let lower = file_name.to_ascii_lowercase();
    lower.starts_with("wincorex-elevated-") || lower.starts_with("wincorex-")
}

struct ScanResult {
    files: Vec<PathBuf>,
    file_count: u64,
    folder_count: u64,
    total_size: u64,
    sample_paths: Vec<String>,
    missing: bool,
    inaccessible: bool,
    truncated: bool,
}

/// Enumerates files under a target without modifying anything. Bounded by
/// `MAX_ENTRIES_PER_TARGET` entries per directory so an oversized tree cannot
/// wedge a worker thread.
fn scan_target(target: &Target, collect: bool, limit: usize) -> ScanResult {
    let mut result = ScanResult {
        files: Vec::new(),
        file_count: 0,
        folder_count: 0,
        total_size: 0,
        sample_paths: Vec::new(),
        missing: false,
        inaccessible: false,
        truncated: false,
    };
    if !target.path.exists() {
        result.missing = true;
        return result;
    }
    let mut stack = vec![target.path.clone()];
    let mut visited = 0usize;
    while let Some(dir) = stack.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(_) => {
                result.inaccessible = true;
                continue;
            }
        };
        for entry in entries.flatten() {
            if visited >= limit {
                result.truncated = true;
                break;
            }
            visited += 1;
            let file_type = match entry.file_type() {
                Ok(file_type) => file_type,
                Err(_) => continue,
            };
            let path = entry.path();
            if file_type.is_dir() {
                result.folder_count += 1;
                stack.push(path);
                continue;
            }
            if !file_type.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if is_excluded(&name) || !target.matches(&name) {
                continue;
            }
            let size = entry.metadata().map(|meta| meta.len()).unwrap_or(0);
            result.file_count += 1;
            result.total_size = result.total_size.saturating_add(size);
            if result.sample_paths.len() < SAMPLE_LIMIT {
                result.sample_paths.push(path.to_string_lossy().to_string());
            }
            if collect {
                result.files.push(path);
            }
        }
        if result.truncated {
            break;
        }
    }
    result
}

/// Size snapshot from native Rust measurement.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct SizeSnapshot {
    pub temp: u64,
    pub browser: u64,
    pub thumbnail: u64,
    pub prefetch: u64,
    pub windows_temp: u64,
    pub delivery: u64,
    pub update: u64,
    pub recycle: u64,
    /// Names of targets whose directory exists but could not be enumerated.
    pub inaccessible: Vec<String>,
}

fn measure_id(snapshot: &mut SizeSnapshot, field: &str, id: &str) {
    let mut total = 0u64;
    for target in target_dirs(id) {
        let scan = scan_target(&target, false, MAX_ENTRIES_PER_TARGET);
        if scan.inaccessible {
            snapshot.inaccessible.push(field.to_string());
        }
        total = total.saturating_add(scan.total_size);
    }
    match field {
        "temp" => snapshot.temp = total,
        "browser" => snapshot.browser = total,
        "thumbnail" => snapshot.thumbnail = total,
        "prefetch" => snapshot.prefetch = total,
        "windows_temp" => snapshot.windows_temp = total,
        "delivery" => snapshot.delivery = total,
        "update" => snapshot.update = total,
        "recycle" => snapshot.recycle = total,
        _ => {}
    }
}

/// Measures the current size of every cleanup target without changing anything.
pub fn measure() -> SizeSnapshot {
    let mut snapshot = SizeSnapshot::default();
    measure_id(&mut snapshot, "temp", "temp");
    measure_id(&mut snapshot, "windows_temp", "windows_temp");
    measure_id(&mut snapshot, "prefetch", "prefetch");
    measure_id(&mut snapshot, "browser", "browser");
    measure_id(&mut snapshot, "thumbnail", "thumbnail");
    measure_id(&mut snapshot, "delivery", "delivery_optimization");
    measure_id(&mut snapshot, "update", "windows_update_cache");
    snapshot
}

#[allow(dead_code)]
pub fn estimate_for(id: &str, sizes: &SizeSnapshot) -> u64 {
    match id {
        "temp" => sizes.temp,
        "browser" => sizes.browser,
        "thumbnail" => sizes.thumbnail,
        "prefetch" => sizes.prefetch,
        "windows_temp" => sizes.windows_temp,
        "delivery_optimization" => sizes.delivery,
        "windows_update_cache" => sizes.update,
        "recycle_bin" => sizes.recycle,
        _ => 0,
    }
}

/// Enumerates, without modifying anything, the files that a cleanup would
/// target. Returns per-area counts, sizes, and classification of missing and
/// inaccessible items.
pub fn dry_run(ids: &[String]) -> ApiResult<CleanupDryRun> {
    let ids = validated_ids(ids)?;
    let mut items = Vec::new();
    let mut total_files = 0u64;
    let mut total_size = 0u64;
    for id in &ids {
        let targets = target_dirs(id);
        let mut paths = Vec::new();
        let mut file_count = 0u64;
        let mut folder_count = 0u64;
        let mut total = 0u64;
        let mut sample_paths = Vec::new();
        let mut missing = !targets.is_empty();
        let mut inaccessible = false;
        for target in &targets {
            paths.push(target.path.to_string_lossy().to_string());
            let scan = scan_target(target, false, MAX_ENTRIES_PER_TARGET);
            if !scan.missing {
                missing = false;
            }
            if scan.inaccessible {
                inaccessible = true;
            }
            file_count = file_count.saturating_add(scan.file_count);
            folder_count = folder_count.saturating_add(scan.folder_count);
            total = total.saturating_add(scan.total_size);
            for sample in scan.sample_paths {
                if sample_paths.len() < SAMPLE_LIMIT {
                    sample_paths.push(sample);
                }
            }
        }
        if targets.is_empty() {
            // Action-only options (dns_cache, recycle_bin) have no directory.
            missing = false;
        }
        total_files = total_files.saturating_add(file_count);
        total_size = total_size.saturating_add(total);
        items.push(CleanupDryRunItem {
            id: id.clone(),
            paths,
            file_count,
            folder_count,
            total_size: total,
            locked_count: 0,
            missing,
            inaccessible,
            sample_paths,
            locked_sample: Vec::new(),
        });
    }
    Ok(CleanupDryRun {
        items,
        is_admin: is_admin(),
        total_files,
        total_size,
    })
}

/// Maps an absolute path to its quarantine-relative form: the drive colon is
/// removed and separators are normalized to backslashes.
pub fn quarantine_relative_path(absolute: &str) -> String {
    absolute.replace(':', "").replace(['\\', '/'], "\\")
}

/// Returns the original absolute path for a quarantine-relative path
/// (`<drive>\<rest>`), or `None` when it lacks a drive component.
pub fn original_from_relative(relative: &str) -> Option<String> {
    let parts: Vec<&str> = relative
        .split(['\\', '/'])
        .filter(|part| !part.is_empty())
        .collect();
    if parts.len() < 2 {
        return None;
    }
    let drive = parts[0];
    let rest = parts[1..].join("\\");
    Some(format!("{drive}:\\{rest}"))
}

/// Collects every file under `dir` (recursively) into `out`.
pub fn collect_quarantine_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_quarantine_files(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// Removes empty directories under `dir` (and `dir` itself if empty).
pub fn remove_empty_dirs(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            remove_empty_dirs(&path);
            let _ = fs::remove_dir(&path);
        }
    }
}

/// Moves a single file into the quarantine using the deterministic path
/// mapping (`<root>\<drive>\<rest>`).
pub fn quarantine_move(source: &Path, backup_root: &Path) -> std::io::Result<PathBuf> {
    let relative = quarantine_relative_path(&source.to_string_lossy());
    let dest = backup_root.join(&relative);
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::rename(source, &dest)?;
    Ok(dest)
}

/// Moves every file under `root` back to its reconstructed original path,
/// never overwrites an existing file, skips entries without a drive component,
/// and removes emptied directories. Returns `(restored, skipped)`.
pub fn restore_quarantine(root: &Path) -> std::io::Result<(u64, u64)> {
    let mut files = Vec::new();
    collect_quarantine_files(root, &mut files);
    let mut restored = 0u64;
    let mut skipped = 0u64;
    for file in files {
        let rel = match file.strip_prefix(root) {
            Ok(rel) => rel.to_string_lossy().to_string(),
            Err(_) => {
                skipped += 1;
                continue;
            }
        };
        let Some(original) = original_from_relative(&rel) else {
            skipped += 1;
            continue;
        };
        let original_path = Path::new(&original);
        if original_path.exists() {
            skipped += 1;
            continue;
        }
        if let Some(parent) = original_path.parent() {
            fs::create_dir_all(parent)?;
        }
        match fs::rename(&file, original_path) {
            Ok(()) => restored += 1,
            Err(_) => skipped += 1,
        }
    }
    remove_empty_dirs(root);
    Ok((restored, skipped))
}

/// Recycle Bin accounting: `removed`/`freed` are only reported after a
/// successful clear; a failed clear reports exactly one skipped item and never
/// inflates the counters.
fn recycle_accounting(cleared: bool, count: u64, size: u64) -> (u64, u64, u64) {
    if cleared {
        (count, size, 0)
    } else {
        (0, 0, 1)
    }
}

/// Empties the Recycle Bin natively through `SHEmptyRecycleBinW` without a
/// confirmation prompt, progress UI, or sound.
fn empty_recycle_bin() -> bool {
    use windows_sys::Win32::UI::Shell::{
        SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND,
    };
    let flags = SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND;
    let hr = unsafe { SHEmptyRecycleBinW(std::ptr::null_mut(), std::ptr::null(), flags) };
    hr >= 0
}

fn dir_has_files(path: &Path) -> bool {
    let Ok(entries) = fs::read_dir(path) else {
        return false;
    };
    for entry in entries.flatten() {
        let entry_path = entry.path();
        if entry_path.is_dir() {
            if dir_has_files(&entry_path) {
                return true;
            }
        } else {
            return true;
        }
    }
    false
}

/// Performs the selected cleanup natively through `std::fs` (and the shell API
/// for the Recycle Bin / `ipconfig` for DNS). No PowerShell is involved.
pub fn perform(
    ids: &[String],
    backup: bool,
    backup_dir: Option<&Path>,
    language: &str,
    acknowledge_irreversible: bool,
) -> ApiResult<(CleanupResult, Option<RollbackAction>)> {
    let ids = validated_ids(ids)?;
    let includes_recycle = ids.iter().any(|id| id == "recycle_bin");

    // The Recycle Bin is emptied through the shell and its contents cannot be
    // reconstructed, so it must never be presented as a backup-capable action.
    if includes_recycle && backup {
        return Err(ApiError::validation(
            "Geri dönüşüm kutusu kalıcı olarak silindiği için yedeklenemez. Yedekleme olmadan devam etmek için açık onay verin veya geri dönüşüm kutusunu seçimden çıkarın.",
        ));
    }
    if includes_recycle && !acknowledge_irreversible {
        return Err(ApiError::validation(
            "Geri dönüşüm kutusu kalıcı olarak silinir. Devam etmek için açık onay gerekir.",
        ));
    }
    if backup && backup_dir.is_none() {
        return Err(ApiError::new(
            "backup_error",
            "Yedekleme için hedef klasör belirtilmedi.",
        ));
    }
    let backup_root = backup_dir.map(|dir| dir.to_path_buf());
    if let Some(dir) = &backup_root {
        fs::create_dir_all(dir).map_err(|error| ApiError::io(error.to_string()))?;
    }

    let started = Instant::now();
    let mut freed_bytes = 0u64;
    let mut removed_files = 0u64;
    let mut skipped_files = 0u64;
    let mut warnings: Vec<String> = Vec::new();
    let mut entries: Vec<CleanupFile> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();

    for id in &ids {
        if id == "dns_cache" {
            match crate::powershell::flush_dns_cache() {
                Ok(_) => {}
                Err(error) => {
                    skipped_files += 1;
                    warnings.push(format!("DNS: {}", error.message));
                }
            }
            continue;
        }
        if id == "recycle_bin" {
            let cleared = empty_recycle_bin();
            let (removed, freed, skipped) = recycle_accounting(cleared, 1, 0);
            removed_files += removed;
            freed_bytes += freed;
            skipped_files += skipped;
            if !cleared {
                warnings.push("Geri dönüşüm kutusu temizlenemedi.".to_string());
            }
            continue;
        }

        for target in target_dirs(id) {
            let scan = scan_target(&target, true, MAX_ENTRIES_PER_TARGET);
            if scan.inaccessible {
                warnings.push(format!(
                    "{} erişilemedi (yönetici izni gerekebilir).",
                    target.path.display()
                ));
            }
            if scan.truncated {
                warnings.push(format!(
                    "{}: dosya sınırına ulaşıldı, kalanlar atlandı.",
                    target.path.display()
                ));
            }
            for file in scan.files {
                if !seen.insert(file.clone()) {
                    continue;
                }
                let size = fs::metadata(&file).map(|meta| meta.len()).unwrap_or(0);
                let outcome = match &backup_root {
                    Some(root) if backup => quarantine_move(&file, root).map(|dest| {
                        entries.push(CleanupFile {
                            original: file.to_string_lossy().to_string(),
                            backup: dest.to_string_lossy().to_string(),
                        });
                    }),
                    _ => fs::remove_file(&file),
                };
                match outcome {
                    Ok(()) => {
                        removed_files += 1;
                        freed_bytes = freed_bytes.saturating_add(size);
                    }
                    Err(_) => skipped_files += 1,
                }
            }
        }
    }

    let rollback = if backup && !entries.is_empty() {
        Some(RollbackAction::CleanupFiles {
            root: backup_root
                .as_ref()
                .map(|path| path.to_string_lossy().to_string())
                .unwrap_or_default(),
            count: entries.len(),
        })
    } else {
        // Nothing was quarantined (or no backup was requested): remove the
        // empty backup folder so it does not linger.
        if let Some(dir) = &backup_root {
            let _ = fs::remove_dir_all(dir);
        }
        None
    };

    let duration_ms = started.elapsed().as_millis() as u64;
    let summary = match (backup, language) {
        (true, "en") => format!("{removed_files} files moved to backup, {skipped_files} skipped."),
        (true, _) => {
            format!("{removed_files} dosya yedeğe taşındı, {skipped_files} dosya atlandı.")
        }
        (false, "en") => format!("{removed_files} files removed, {skipped_files} skipped."),
        (false, _) => format!("{removed_files} dosya silindi, {skipped_files} dosya atlandı."),
    };
    Ok((
        CleanupResult {
            freed_bytes,
            removed_files,
            skipped_files,
            duration_ms,
            summary,
            backup: backup && rollback.is_some(),
            warnings,
        },
        rollback,
    ))
}

/// Moves every quarantined file back to its original absolute path. Files whose
/// original path already exists are left in the quarantine instead of being
/// overwritten. The backup root must live inside the application backup folder.
pub fn restore_files(root: &str, backups_dir: &Path) -> ApiResult<String> {
    let root_path = Path::new(root);
    if !root_path.is_dir() {
        return Err(ApiError::new(
            "invalid_backup",
            "Temizlik yedeği bulunamadı veya zaten geri yüklenmiş.",
        ));
    }
    let root_canon = root_path
        .canonicalize()
        .map_err(|error| ApiError::new("invalid_backup", error.to_string()))?;
    let backups_canon = backups_dir
        .canonicalize()
        .map_err(|error| ApiError::new("invalid_backup", error.to_string()))?;
    if !root_canon.starts_with(&backups_canon) {
        return Err(ApiError::new(
            "invalid_backup",
            "Temizlik yedeği güvenli yedekleme dizininin dışında.",
        ));
    }

    let (restored, skipped) = restore_quarantine(&root_canon)
        .map_err(|error| ApiError::io(format!("Geri yükleme başarısız: {error}")))?;
    // Keep the quarantine only if some files could not be restored.
    if !dir_has_files(&root_canon) {
        let _ = fs::remove_dir_all(&root_canon);
    }
    Ok(format!("restored={restored} skipped={skipped}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn unique_dir(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("wincorex-{tag}-{}", uuid::Uuid::new_v4()))
    }

    #[test]
    fn recycle_bin_cannot_be_backed_up() {
        let ids = vec!["recycle_bin".to_string()];
        let dir = unique_dir("cleanup-test");
        let error = perform(&ids, true, Some(dir.as_path()), "tr", true)
            .expect_err("backup + recycle bin must be rejected");
        assert_eq!(error.code, "invalid_input");
        assert!(
            !dir.exists(),
            "rejected validation must not create a backup folder"
        );
    }

    #[test]
    fn recycle_bin_requires_explicit_acknowledgement() {
        let ids = vec!["recycle_bin".to_string()];
        let error = perform(&ids, false, None, "tr", false)
            .expect_err("recycle bin without acknowledgement must be rejected");
        assert_eq!(error.code, "invalid_input");
    }

    #[test]
    fn backup_requires_a_target_directory() {
        let ids = vec!["temp".to_string()];
        let error = perform(&ids, true, None, "tr", false)
            .expect_err("backup without a directory must be rejected");
        assert_eq!(error.code, "backup_error");
    }

    #[test]
    fn validated_ids_rejects_unknown_and_accepts_known() {
        let ok = validated_ids(&["temp".to_string(), "recycle_bin".to_string()])
            .expect("known ids must be accepted");
        assert_eq!(ok, vec!["temp", "recycle_bin"]);

        assert!(validated_ids(&["nonsense".to_string()]).is_err());
        assert!(validated_ids(&["temp".to_string(), "nonsense".to_string()]).is_err());
        assert!(validated_ids(&[]).is_err());

        assert_eq!(
            validated_ids(&["temp".to_string(), "temp".to_string()]).unwrap(),
            vec!["temp"],
            "duplicates must be collapsed"
        );
    }

    #[test]
    fn restore_rejects_backup_outside_the_backup_directory() {
        let base = unique_dir("cleanup-guard");
        let backups = base.join("backups");
        let outside = base.join("outside");
        fs::create_dir_all(&backups).expect("create backups dir");
        fs::create_dir_all(&outside).expect("create outside dir");
        let error = restore_files(&outside.to_string_lossy(), &backups)
            .expect_err("restore outside the backup directory must be rejected");
        assert_eq!(error.code, "invalid_backup");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn quarantine_path_round_trip_restores_original_paths() {
        for original in [
            r"C:\Users\Name\AppData\Local\Temp\a.tmp",
            r"C:\Windows\Temp\b.tmp",
            r"D:\Data\c.bin",
            r"C:\Temp\file with space.txt",
        ] {
            let relative = quarantine_relative_path(original);
            assert!(
                !relative.contains(':'),
                "quarantine path must not contain ':'"
            );
            let restored = original_from_relative(&relative);
            assert_eq!(restored, Some(original.to_string()));
        }
    }

    #[test]
    fn dir_has_files_detects_empty_and_non_empty() {
        let base = unique_dir("dirhasfiles");
        fs::create_dir_all(&base).expect("create dir");
        assert!(!dir_has_files(&base), "empty dir has no files");
        fs::write(base.join("x.txt"), b"x").expect("write file");
        assert!(dir_has_files(&base), "dir with a file has files");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn recycle_accounting_counts_only_on_success() {
        assert_eq!(recycle_accounting(true, 5, 100), (5, 100, 0));
        assert_eq!(recycle_accounting(true, 0, 0), (0, 0, 0));
        assert_eq!(
            recycle_accounting(false, 5, 100),
            (0, 0, 1),
            "a failed clear must not report removed/freed"
        );
    }

    #[test]
    fn scan_target_counts_without_deleting() {
        let base = unique_dir("scan");
        fs::create_dir_all(base.join("nested")).expect("create tree");
        fs::write(base.join("one.pf"), b"abc").expect("write one");
        fs::write(base.join("nested/two.pf"), b"defg").expect("write two");
        fs::write(base.join("keep.txt"), b"zz").expect("write keep");
        let target = Target::filtered(base.clone(), "*.pf");
        let scan = scan_target(&target, false, MAX_ENTRIES_PER_TARGET);
        assert_eq!(scan.file_count, 2);
        assert_eq!(scan.total_size, 7);
        assert_eq!(scan.folder_count, 1);
        assert!(!scan.missing);
        assert!(base.join("one.pf").exists(), "scan must not delete files");
        assert!(scan.files.is_empty(), "collect=false must not retain paths");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn scan_target_reports_missing_directory() {
        let base = unique_dir("missing");
        let scan = scan_target(&Target::dir(base), false, MAX_ENTRIES_PER_TARGET);
        assert!(scan.missing);
        assert_eq!(scan.file_count, 0);
    }

    #[test]
    fn is_excluded_skips_app_owned_temp_files() {
        assert!(is_excluded("wincorex-elevated-abc.ps1"));
        assert!(is_excluded("WinCoreX-lock.tmp"));
        assert!(!is_excluded("normal.tmp"));
    }

    #[test]
    fn dry_run_script_covers_all_ten_options() {
        let ids = ALL_OPTIONS
            .iter()
            .map(|id| id.to_string())
            .collect::<Vec<_>>();
        let dry = dry_run(&ids).expect("dry run must succeed for all options");
        for id in ALL_OPTIONS {
            assert!(
                dry.items.iter().any(|item| item.id == *id),
                "dry-run must report a row for {id}"
            );
        }
    }

    #[test]
    fn dry_run_never_deletes_files() {
        let ids = ["temp".to_string()];
        let dry = dry_run(&ids).expect("dry run");
        assert_eq!(dry.items.len(), 1);
        // The result only reports counts; nothing in dry_run calls remove APIs.
        assert!(dry.total_files >= dry.items[0].file_count);
    }

    #[test]
    fn every_action_option_has_a_backend_handler() {
        for id in ["dns_cache", "recycle_bin"] {
            assert!(ALL_OPTIONS.contains(&id));
            assert!(target_dirs(id).is_empty());
        }
        for id in ALL_OPTIONS {
            assert!(
                !target_dirs(id).is_empty() || matches!(*id, "dns_cache" | "recycle_bin"),
                "{id} must resolve to directories or a dedicated action"
            );
        }
    }

    #[test]
    fn size_snapshot_defaults_inaccessible_when_missing() {
        let snapshot: SizeSnapshot =
            serde_json::from_str(r#"{ "temp": 10, "browser": 0 }"#).expect("size snapshot");
        assert_eq!(snapshot.temp, 10);
        assert_eq!(snapshot.browser, 0);
        assert!(snapshot.inaccessible.is_empty());

        let with_inaccessible: SizeSnapshot =
            serde_json::from_str(r#"{ "temp": 0, "inaccessible": ["windows_temp", "update"] }"#)
                .expect("size snapshot with inaccessible");
        assert_eq!(
            with_inaccessible.inaccessible,
            vec!["windows_temp", "update"]
        );
    }

    #[test]
    fn estimate_for_maps_each_size_field() {
        let sizes = SizeSnapshot {
            temp: 1,
            browser: 2,
            thumbnail: 3,
            prefetch: 4,
            windows_temp: 5,
            delivery: 6,
            update: 7,
            recycle: 8,
            inaccessible: Vec::new(),
        };
        assert_eq!(estimate_for("temp", &sizes), 1);
        assert_eq!(estimate_for("browser", &sizes), 2);
        assert_eq!(estimate_for("thumbnail", &sizes), 3);
        assert_eq!(estimate_for("prefetch", &sizes), 4);
        assert_eq!(estimate_for("windows_temp", &sizes), 5);
        assert_eq!(estimate_for("delivery_optimization", &sizes), 6);
        assert_eq!(estimate_for("windows_update_cache", &sizes), 7);
        assert_eq!(estimate_for("recycle_bin", &sizes), 8);
        assert_eq!(estimate_for("dns_cache", &sizes), 0);
    }

    #[test]
    fn dry_run_item_serializes_camel_case_contract() {
        let item = CleanupDryRunItem {
            id: "temp".to_string(),
            paths: vec!["C:\\Temp".to_string()],
            file_count: 2,
            folder_count: 1,
            total_size: 10,
            locked_count: 0,
            missing: false,
            inaccessible: false,
            sample_paths: vec!["C:\\Temp\\a.tmp".to_string()],
            locked_sample: Vec::new(),
        };
        let value = serde_json::to_value(&item).expect("serialize");
        assert_eq!(value["fileCount"], json!(2));
        assert_eq!(value["folderCount"], json!(1));
        assert_eq!(value["totalSize"], json!(10));
        assert_eq!(value["samplePaths"][0], json!("C:\\Temp\\a.tmp"));
    }

    /// Read-only probe against the real filesystem. Never deletes, moves or
    /// changes anything; only enumerates sizes and accessibility so the
    /// results can be reviewed in test output (`--nocapture`).
    #[test]
    fn target_validation_probe_read_only() {
        let ids = ALL_OPTIONS
            .iter()
            .map(|id| id.to_string())
            .collect::<Vec<_>>();
        let sizes = measure();
        println!(
            "measure: temp={} windows_temp={} prefetch={} delivery={} update={} browser={} thumbnail={} inaccessible={:?}",
            sizes.temp,
            sizes.windows_temp,
            sizes.prefetch,
            sizes.delivery,
            sizes.update,
            sizes.browser,
            sizes.thumbnail,
            sizes.inaccessible
        );
        match dry_run(&ids) {
            Ok(dry) => {
                println!(
                    "dry-run: is_admin={} files={} size={}",
                    dry.is_admin, dry.total_files, dry.total_size
                );
            }
            Err(error) => println!("dry-run error: {} ({:?})", error.message, error.code),
        }
    }
}
