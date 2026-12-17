use crate::error::{ApiError, ApiResult};
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use uuid::Uuid;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_EXPAND_SZ, REG_SZ};
use winreg::{RegKey, RegValue};

const STARTUP_RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const STARTUP_BACKUP_KEY: &str = "Software\\WinCoreX\\StartupBackup\\Run";

fn registry_item_missing(error: &std::io::Error) -> bool {
    matches!(error.raw_os_error(), Some(2) | Some(3))
}

fn same_registry_value(left: &RegValue, right: &RegValue) -> bool {
    left.vtype == right.vtype && left.bytes == right.bytes
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupEntry {
    pub name: String,
    pub command: String,
    pub enabled: bool,
    pub manageable: bool,
    pub reason: String,
}

fn startup_value_text(value: &RegValue) -> Option<String> {
    if value.vtype != REG_SZ && value.vtype != REG_EXPAND_SZ {
        return None;
    }
    let words = value
        .bytes
        .chunks_exact(2)
        .map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]))
        .take_while(|word| *word != 0);
    Some(String::from_utf16_lossy(&words.collect::<Vec<_>>()))
}

fn startup_protection_reason(name: &str, command: &str) -> Option<&'static str> {
    let name = name.to_ascii_lowercase();
    let command = command.to_ascii_lowercase().replace('/', "\\");
    if name == "wincore x" || name == "wincore x lite" {
        return Some("WinCore X Lite başlangıcı Ayarlar bölümünden yönetilir.");
    }
    if [
        "windows",
        "defender",
        "securityhealth",
        "winlogon",
        "userinit",
        "ctfmon",
    ]
    .iter()
    .any(|protected| name.contains(protected))
        || [
            "%windir%",
            "%systemroot%",
            "\\windows\\",
            "windows defender",
            "\\windowsapps\\",
        ]
        .iter()
        .any(|protected| command.contains(protected))
    {
        return Some("Windows sistem bileşenleri güvenlik için bu ekrandan değiştirilemez.");
    }
    None
}

fn startup_entry(name: String, value: RegValue, enabled: bool) -> StartupEntry {
    let command = startup_value_text(&value);
    let reason = if command.is_none() {
        "Bu kayıt türü desteklenmiyor; salt okunur gösterilir.".to_string()
    } else if let Some(reason) =
        startup_protection_reason(&name, command.as_deref().unwrap_or_default())
    {
        reason.to_string()
    } else {
        String::new()
    };
    StartupEntry {
        name,
        command: command.unwrap_or_else(|| "Desteklenmeyen kayıt türü".to_string()),
        enabled,
        manageable: reason.is_empty(),
        reason,
    }
}

pub fn startup_entries() -> ApiResult<Vec<StartupEntry>> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let mut entries = Vec::new();
    match hkcu.open_subkey_with_flags(STARTUP_RUN_KEY, KEY_READ) {
        Ok(run) => {
            for item in run.enum_values() {
                let (name, value) = item.map_err(|error| ApiError::io(error.to_string()))?;
                entries.push(startup_entry(name, value, true));
            }
        }
        Err(error) if registry_item_missing(&error) => {}
        Err(error) => return Err(ApiError::io(error.to_string())),
    }
    match hkcu.open_subkey_with_flags(STARTUP_BACKUP_KEY, KEY_READ) {
        Ok(backup) => {
            for item in backup.enum_values() {
                let (name, value) = item.map_err(|error| ApiError::io(error.to_string()))?;
                if !entries.iter().any(|entry: &StartupEntry| {
                    entry.name.eq_ignore_ascii_case(&name) && entry.enabled
                }) {
                    entries.push(startup_entry(name, value, false));
                }
            }
        }
        Err(error) if registry_item_missing(&error) => {}
        Err(error) => return Err(ApiError::io(error.to_string())),
    }
    entries.sort_by(|left, right| left.name.to_lowercase().cmp(&right.name.to_lowercase()));
    Ok(entries)
}

pub fn set_startup_entry_enabled(name: &str, enabled: bool) -> ApiResult<()> {
    if name.trim().is_empty() || name.len() > 256 || name.chars().any(char::is_control) {
        return Err(ApiError::validation("Başlangıç uygulaması adı geçersiz."));
    }
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if enabled {
        let backup = hkcu
            .open_subkey_with_flags(STARTUP_BACKUP_KEY, KEY_READ | KEY_WRITE)
            .map_err(|error| ApiError::io(error.to_string()))?;
        let value = backup
            .get_raw_value(name)
            .map_err(|error| ApiError::io(error.to_string()))?;
        startup_value_text(&value).ok_or_else(|| {
            ApiError::validation("Desteklenmeyen başlangıç kaydı güvenli biçimde geri açılamaz.")
        })?;
        let (run, _) = hkcu
            .create_subkey_with_flags(STARTUP_RUN_KEY, KEY_READ | KEY_WRITE)
            .map_err(|error| ApiError::io(error.to_string()))?;
        match run.get_raw_value(name) {
            Ok(current) if same_registry_value(&current, &value) => {
                backup
                    .delete_value(name)
                    .map_err(|error| ApiError::io(error.to_string()))?;
                return Ok(());
            }
            Ok(_) => {
                return Err(ApiError::validation(
                    "Aynı adlı başlangıç kaydı zaten var; üzerine yazılmadı.",
                ));
            }
            Err(error) if registry_item_missing(&error) => {}
            Err(error) => return Err(ApiError::io(error.to_string())),
        }
        run.set_raw_value(name, &value)
            .map_err(|error| ApiError::io(error.to_string()))?;
        backup
            .delete_value(name)
            .map_err(|error| ApiError::io(error.to_string()))?;
    } else {
        let run = hkcu
            .open_subkey_with_flags(STARTUP_RUN_KEY, KEY_READ | KEY_WRITE)
            .map_err(|error| ApiError::io(error.to_string()))?;
        let value = run
            .get_raw_value(name)
            .map_err(|error| ApiError::io(error.to_string()))?;
        let command = startup_value_text(&value).ok_or_else(|| {
            ApiError::validation(
                "Desteklenmeyen başlangıç kaydı güvenlik nedeniyle değiştirilemez.",
            )
        })?;
        if let Some(reason) = startup_protection_reason(name, &command) {
            return Err(ApiError::validation(reason));
        }
        let (backup, _) = hkcu
            .create_subkey(STARTUP_BACKUP_KEY)
            .map_err(|error| ApiError::io(error.to_string()))?;
        match backup.get_raw_value(name) {
            Ok(previous) if same_registry_value(&previous, &value) => {
                backup
                    .delete_value(name)
                    .map_err(|error| ApiError::io(error.to_string()))?;
            }
            Ok(_) => {
                return Err(ApiError::validation(
                    "Bu öğenin farklı bir geri alma kaydı var; kayıt değiştirilmedi.",
                ));
            }
            Err(error) if registry_item_missing(&error) => {}
            Err(error) => return Err(ApiError::io(error.to_string())),
        }
        backup
            .set_raw_value(name, &value)
            .map_err(|error| ApiError::io(error.to_string()))?;
        if let Err(error) = run.delete_value(name) {
            let _ = backup.delete_value(name);
            return Err(ApiError::io(error.to_string()));
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppPreferences {
    pub theme: String,
    pub language: String,
    /// Interface profile: `personal`, `game`, `advanced` or empty until the
    /// first-launch selection is completed. It never changes Windows settings.
    pub profile: String,
    pub autostart: bool,
    pub minimize_to_tray: bool,
    pub close_to_tray: bool,
    pub always_on_top: bool,
    pub update_endpoint: String,
    /// Check for application updates in the background after launch. Manual
    /// checks remain available from Settings even when this is disabled.
    #[serde(default = "default_true")]
    pub auto_update_check: bool,
    /// ISO-8601 timestamp of the last update check, or empty if never checked.
    pub last_update_check: String,
    /// Last check outcome: `up_to_date`, `available`, `error` or empty.
    pub last_update_result: String,
    /// Version reported by the last successful check, or empty.
    pub last_update_version: String,
}

fn default_true() -> bool {
    true
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            language: "tr".to_string(),
            profile: String::new(),
            autostart: false,
            minimize_to_tray: false,
            close_to_tray: false,
            always_on_top: false,
            update_endpoint: String::new(),
            auto_update_check: true,
            last_update_check: String::new(),
            last_update_result: String::new(),
            last_update_version: String::new(),
        }
    }
}

pub fn is_valid_profile(profile: &str) -> bool {
    matches!(profile, "personal" | "game" | "advanced")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: String,
    pub timestamp: String,
    pub operation: String,
    pub category: String,
    pub description: String,
    pub risk: String,
    pub undoable: bool,
    pub undone: bool,
    pub details: Vec<String>,
}

impl HistoryEntry {
    pub fn new(
        operation: impl Into<String>,
        category: impl Into<String>,
        description: impl Into<String>,
        risk: impl Into<String>,
    ) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            timestamp: now(),
            operation: operation.into(),
            category: category.into(),
            description: description.into(),
            risk: risk.into(),
            undoable: false,
            undone: false,
            details: Vec::new(),
        }
    }

    pub fn details(mut self, details: Vec<String>) -> Self {
        self.details = details;
        self
    }

    pub fn undoable(mut self, value: bool) -> Self {
        self.undoable = value;
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsAdapterBackup {
    pub name: String,
    pub dhcp: bool,
    pub servers: Vec<String>,
}

/// One file moved from its original location into the cleanup quarantine.
/// `original` is the absolute source path; `backup` is the file's path inside
/// the operation backup root.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanupFile {
    pub original: String,
    pub backup: String,
}

/// Exact snapshot of a single registry value (including the absence of its key
/// or value) used to restore personalization settings precisely.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistryValueBackup {
    pub hive: String,
    pub key: String,
    pub name: String,
    pub key_existed: bool,
    pub value_existed: bool,
    pub vtype: u32,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RollbackAction {
    RegistryFiles {
        files: Vec<String>,
        admin: bool,
        reboot: bool,
    },
    Dns {
        adapters: Vec<DnsAdapterBackup>,
    },
    FirewallConfig {
        file: String,
    },
    Defender {
        realtime: bool,
        cloud: u32,
        samples: u32,
    },
    DpiService {
        #[serde(default)]
        remove: bool,
        #[serde(default)]
        start: bool,
        #[serde(default)]
        bin_path: Option<String>,
        #[serde(default)]
        display_name: Option<String>,
    },
    DpiDriver {
        #[serde(default)]
        remove: bool,
        #[serde(default)]
        exe_path: Option<String>,
    },
    /// Cleanup files quarantined under a backup root inside the app data
    /// directory. Restoring moves every quarantined file back to its original
    /// absolute path.
    CleanupFiles {
        root: String,
        #[serde(default)]
        count: usize,
    },
    /// Registry values captured before a personalization change. Restoring
    /// recreates exact value types/data and removes values or keys that did not
    /// previously exist.
    RegistryValues {
        entries: Vec<RegistryValueBackup>,
    },
}

impl RollbackAction {
    pub fn requires_admin(&self) -> bool {
        match self {
            RollbackAction::RegistryFiles { admin, .. } => *admin,
            RollbackAction::Dns { .. } => true,
            RollbackAction::FirewallConfig { .. } => true,
            RollbackAction::Defender { .. } => true,
            RollbackAction::DpiService { .. } => true,
            RollbackAction::DpiDriver { .. } => true,
            // Quarantined files may originate from protected system folders
            // such as C:\Windows\Temp, so restoring is always treated as an
            // elevated operation.
            RollbackAction::CleanupFiles { .. } => true,
            RollbackAction::RegistryValues { entries } => entries.iter().any(|entry| {
                entry.hive.eq_ignore_ascii_case("HKLM")
                    || entry.hive.eq_ignore_ascii_case("HKEY_LOCAL_MACHINE")
            }),
        }
    }
}

/// Default quarantine retention window: cleanup backups older than this many
/// days are pruned at startup.
pub const DEFAULT_RETENTION_DAYS: u32 = 7;

/// Result of one automatic retention sweep over the cleanup quarantine.
#[derive(Debug, Default, Clone, Serialize)]
pub struct PruneSummary {
    /// Backup directories removed in this sweep.
    pub pruned: usize,
    /// Backup directories kept (within the window, or with unreliable metadata).
    pub kept: usize,
    /// True when a rollback was in progress and the sweep was skipped entirely.
    pub busy: bool,
    /// Non-fatal problems encountered (the app keeps running regardless).
    pub errors: Vec<String>,
}

/// Returns `true` when a cleanup backup recorded at `timestamp` (RFC 3339) is
/// older than `retention_days` relative to `now`. Missing or unparseable
/// timestamps never expire: an unreliable date is preserved, not deleted.
pub fn is_expired(timestamp: &str, now: DateTime<Utc>, retention_days: u32) -> bool {
    let Ok(recorded) = DateTime::parse_from_rfc3339(timestamp.trim()) else {
        return false;
    };
    let recorded = recorded.with_timezone(&Utc);
    let cutoff = now - Duration::days(retention_days as i64);
    recorded < cutoff
}

pub struct Storage {
    data_dir: PathBuf,
    backups_dir: PathBuf,
    portable: bool,
    preferences: Mutex<AppPreferences>,
    history: Mutex<Vec<HistoryEntry>>,
    rollbacks: Mutex<HashMap<String, RollbackAction>>,
    /// Serialises rollback execution so the same operation cannot be applied
    /// twice and `rollback_one` cannot race with `rollback_all`.
    rollback_lock: Mutex<()>,
}

impl Storage {
    pub fn new(app: &tauri::AppHandle) -> ApiResult<Self> {
        use tauri::Manager;

        let exe = std::env::current_exe().map_err(|error| ApiError::io(error.to_string()))?;
        let exe_dir = exe
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let portable = exe_dir.join("portable.marker").is_file()
            || exe_dir.join("WinCoreX.portable").is_file();
        let data_dir = if portable {
            exe_dir.join("WinCoreX-Data")
        } else {
            app.path()
                .app_data_dir()
                .unwrap_or_else(|_| exe_dir.join("WinCoreX-Data"))
        };
        let data_dir = if fs::create_dir_all(&data_dir).is_ok() {
            data_dir
        } else {
            let fallback = std::env::temp_dir().join("WinCoreX-Data");
            fs::create_dir_all(&fallback).map_err(|error| ApiError::io(error.to_string()))?;
            fallback
        };
        Self::from_dir(data_dir, portable)
    }

    fn from_dir(data_dir: PathBuf, portable: bool) -> ApiResult<Self> {
        let backups_dir = data_dir.join("backups");
        fs::create_dir_all(&backups_dir).map_err(|error| ApiError::io(error.to_string()))?;

        let preferences = read_json(&data_dir.join("preferences.json")).unwrap_or_default();
        let mut history: Vec<HistoryEntry> =
            read_json(&data_dir.join("history.json")).unwrap_or_default();
        history.sort_by(|left, right| right.timestamp.cmp(&left.timestamp));
        history.truncate(300);
        let rollbacks: HashMap<String, RollbackAction> =
            read_json(&data_dir.join("rollbacks.json")).unwrap_or_default();

        Ok(Self {
            data_dir,
            backups_dir,
            portable,
            preferences: Mutex::new(normalize_preferences(preferences)?),
            history: Mutex::new(history),
            rollbacks: Mutex::new(rollbacks),
            rollback_lock: Mutex::new(()),
        })
    }

    #[cfg(test)]
    pub fn test_instance(data_dir: PathBuf) -> ApiResult<Self> {
        Self::from_dir(data_dir, false)
    }

    pub fn is_portable(&self) -> bool {
        self.portable
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn backups_dir(&self) -> &Path {
        &self.backups_dir
    }

    pub fn backup_file(&self, id: &str, extension: &str) -> PathBuf {
        self.backups_dir.join(format!("{id}.{extension}"))
    }

    pub fn preferences(&self) -> AppPreferences {
        self.preferences
            .lock()
            .map(|value| value.clone())
            .unwrap_or_default()
    }

    pub fn save_preferences(&self, preferences: AppPreferences) -> ApiResult<AppPreferences> {
        let normalized = normalize_preferences(preferences)?;
        let mut guard = self
            .preferences
            .lock()
            .map_err(|_| ApiError::new("state_error", "Tercihler kilitlenemedi."))?;
        let previous = guard.clone();
        write_json(&self.data_dir.join("preferences.json"), &normalized)?;
        if let Err(error) = self.apply_autostart(normalized.autostart) {
            if let Err(restore_error) =
                write_json(&self.data_dir.join("preferences.json"), &previous)
            {
                return Err(ApiError::new(
                    "state_error",
                    "Otomatik başlatma güncellenemedi ve önceki tercihler geri yazılamadı.",
                )
                .with_detail(format!("{}; {}", error.message, restore_error.message)));
            }
            return Err(error);
        }
        *guard = normalized.clone();
        Ok(normalized)
    }

    pub fn apply_autostart(&self, enabled: bool) -> ApiResult<()> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if enabled {
            let exe = std::env::current_exe().map_err(|error| ApiError::io(error.to_string()))?;
            let value = format!("\"{}\" --autostart", exe.display());
            let (key, _) = hkcu
                .create_subkey_with_flags(STARTUP_RUN_KEY, KEY_READ | KEY_WRITE)
                .map_err(|error| ApiError::io(error.to_string()))?;
            key.set_value("WinCore X", &value)
                .map_err(|error| ApiError::io(error.to_string()))?;
        } else {
            match hkcu.open_subkey_with_flags(STARTUP_RUN_KEY, KEY_READ | KEY_WRITE) {
                Ok(key) => {
                    if let Err(error) = key.delete_value("WinCore X") {
                        if !registry_item_missing(&error) {
                            return Err(ApiError::io(error.to_string()));
                        }
                    }
                }
                Err(error) if registry_item_missing(&error) => {}
                Err(error) => return Err(ApiError::io(error.to_string())),
            }
        }
        Ok(())
    }

    pub fn history(&self) -> Vec<HistoryEntry> {
        self.history
            .lock()
            .map(|value| value.clone())
            .unwrap_or_default()
    }

    /// Acquire the rollback execution lock. Callers must hold this guard for
    /// the whole restore + history update sequence. Internal helpers never take
    /// this lock again, so the ordering (rollback lock -> history/rollbacks
    /// mutexes) is consistent and cannot deadlock.
    pub fn begin_rollback(&self) -> ApiResult<std::sync::MutexGuard<'_, ()>> {
        self.rollback_lock
            .lock()
            .map_err(|_| ApiError::new("state_error", "Geri alma kilidi alınamadı."))
    }

    pub fn entry(&self, id: &str) -> Option<HistoryEntry> {
        self.history
            .lock()
            .ok()
            .and_then(|guard| guard.iter().find(|item| item.id == id).cloned())
    }

    pub fn record(
        &self,
        mut entry: HistoryEntry,
        rollback: Option<RollbackAction>,
    ) -> ApiResult<HistoryEntry> {
        if entry.id.is_empty() {
            entry.id = Uuid::new_v4().to_string();
        }
        if entry.timestamp.is_empty() {
            entry.timestamp = now();
        }
        if let Some(action) = rollback {
            entry.undoable = true;
            let mut guard = self
                .rollbacks
                .lock()
                .map_err(|_| ApiError::new("state_error", "Geri alma verisi kilitlenemedi."))?;
            guard.insert(entry.id.clone(), action);
            write_json(&self.data_dir.join("rollbacks.json"), &*guard)?;
        }
        {
            let mut guard = self
                .history
                .lock()
                .map_err(|_| ApiError::new("state_error", "Geçmiş kilitlenemedi."))?;
            guard.insert(0, entry.clone());
            guard.truncate(300);
            write_json(&self.data_dir.join("history.json"), &*guard)?;
            let ids: std::collections::HashSet<String> =
                guard.iter().map(|item| item.id.clone()).collect();
            drop(guard);
            let mut rollbacks = self
                .rollbacks
                .lock()
                .map_err(|_| ApiError::new("state_error", "Geri alma verisi kilitlenemedi."))?;
            let before = rollbacks.len();
            rollbacks.retain(|id, _| ids.contains(id));
            if rollbacks.len() != before {
                write_json(&self.data_dir.join("rollbacks.json"), &*rollbacks)?;
            }
        }
        Ok(entry)
    }

    pub fn mark_undone(&self, id: &str) -> ApiResult<()> {
        let mut guard = self
            .history
            .lock()
            .map_err(|_| ApiError::new("state_error", "Geçmiş kilitlenemedi."))?;
        let Some(entry) = guard.iter_mut().find(|item| item.id == id) else {
            return Err(ApiError::new(
                "no_history",
                "Geri alınacak işlem geçmişte bulunamadı.",
            ));
        };
        entry.undone = true;
        write_json(&self.data_dir.join("history.json"), &*guard)
    }

    pub fn rollback_for(&self, id: &str) -> Option<RollbackAction> {
        self.rollbacks
            .lock()
            .ok()
            .and_then(|value| value.get(id).cloned())
    }

    pub fn latest_rollback(&self, kind: &str) -> Option<(HistoryEntry, RollbackAction)> {
        let history = self.history();
        let rollbacks = self.rollbacks.lock().ok()?;
        for entry in history {
            if entry.undone {
                continue;
            }
            if let Some(action) = rollbacks.get(&entry.id) {
                let matches = match (kind, action) {
                    ("dns", RollbackAction::Dns { .. }) => true,
                    ("firewall", RollbackAction::FirewallConfig { .. }) => true,
                    ("registry", RollbackAction::RegistryFiles { .. }) => true,
                    ("defender", RollbackAction::Defender { .. }) => true,
                    _ => false,
                };
                if matches {
                    return Some((entry, action.clone()));
                }
            }
        }
        None
    }

    /// Non-blocking variant of [`begin_rollback`]: returns `None` when a
    /// rollback is already in progress so a background task can skip instead of
    /// waiting.
    pub fn try_begin_rollback(&self) -> Option<std::sync::MutexGuard<'_, ()>> {
        self.rollback_lock.try_lock().ok()
    }

    /// Marks a history entry as no longer undoable (its backup was pruned).
    /// Missing entries are not an error.
    pub fn mark_not_undoable(&self, id: &str) -> ApiResult<()> {
        let mut guard = self
            .history
            .lock()
            .map_err(|_| ApiError::new("state_error", "Geçmiş kilitlenemedi."))?;
        if let Some(entry) = guard.iter_mut().find(|item| item.id == id) {
            entry.undoable = false;
        }
        write_json(&self.data_dir.join("history.json"), &*guard)
    }

    /// Removes cleanup quarantine backups older than `retention_days`. Only
    /// directories referenced by a `CleanupFiles` rollback record are ever
    /// touched, and every path is re-validated to live inside the application
    /// backup folder before deletion. Backups with a missing, unparseable or
    /// out-of-scope path are preserved. Never panics; failures are reported in
    /// the returned summary.
    pub fn prune_expired_cleanup_backups(&self, retention_days: u32) -> PruneSummary {
        let mut summary = PruneSummary::default();

        // If a restore is running, do not interfere: skip this sweep entirely.
        let Some(_guard) = self.try_begin_rollback() else {
            summary.busy = true;
            return summary;
        };

        let now = Utc::now();
        let backups_canon = match self.backups_dir.canonicalize() {
            Ok(path) => path,
            Err(error) => {
                summary
                    .errors
                    .push(format!("backup dir unavailable: {error}"));
                return summary;
            }
        };

        let candidates: Vec<(String, String)> = {
            let Ok(rollbacks) = self.rollbacks.lock() else {
                summary
                    .errors
                    .push("rollback state lock failed".to_string());
                return summary;
            };
            rollbacks
                .iter()
                .filter_map(|(id, action)| match action {
                    RollbackAction::CleanupFiles { root, .. } => Some((id.clone(), root.clone())),
                    _ => None,
                })
                .collect()
        };

        for (id, root) in candidates {
            let timestamp = self
                .entry(&id)
                .map(|entry| entry.timestamp)
                .unwrap_or_default();
            // An unreliable or recent date is always preserved.
            if !is_expired(&timestamp, now, retention_days) {
                summary.kept += 1;
                continue;
            }

            let root_path = Path::new(&root);
            if !root_path.is_dir() {
                summary.kept += 1;
                continue;
            }
            let root_canon = match root_path.canonicalize() {
                Ok(path) => path,
                Err(error) => {
                    summary.errors.push(format!("{root}: {error}"));
                    summary.kept += 1;
                    continue;
                }
            };
            if !root_canon.starts_with(&backups_canon) {
                summary.errors.push(format!(
                    "refusing to prune outside the quarantine folder: {root}"
                ));
                summary.kept += 1;
                continue;
            }

            match std::fs::remove_dir_all(&root_canon) {
                Ok(()) => {
                    summary.pruned += 1;
                    if let Ok(mut rollbacks) = self.rollbacks.lock() {
                        rollbacks.remove(&id);
                        let _ = write_json(&self.data_dir.join("rollbacks.json"), &*rollbacks);
                    }
                    let _ = self.mark_not_undoable(&id);
                }
                Err(error) => {
                    summary
                        .errors
                        .push(format!("could not prune {root}: {error}"));
                    summary.kept += 1;
                }
            }
        }

        summary
    }
}

pub fn now() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
}

pub fn validate_https(url: &str) -> ApiResult<()> {
    if url.is_empty() {
        return Ok(());
    }
    let trimmed = url.trim();
    if trimmed.len() > 2048
        || !trimmed.starts_with("https://")
        || trimmed
            .chars()
            .any(|value| value.is_whitespace() || value.is_control())
    {
        return Err(ApiError::validation(
            "Yalnızca geçerli bir HTTPS adresi kullanılabilir.",
        ));
    }
    Ok(())
}

fn normalize_preferences(mut preferences: AppPreferences) -> ApiResult<AppPreferences> {
    if preferences.theme != "dark" && preferences.theme != "light" {
        preferences.theme = "dark".to_string();
    }
    if preferences.language != "tr" && preferences.language != "en" {
        preferences.language = "tr".to_string();
    }
    let profile = preferences.profile.trim().to_lowercase();
    preferences.profile = if is_valid_profile(&profile) {
        profile
    } else {
        // Unknown or missing values intentionally fall back to "not selected"
        // so the first-launch profile screen is shown instead of silently
        // granting access to every module.
        String::new()
    };
    preferences.update_endpoint = preferences.update_endpoint.trim().to_string();
    if !preferences.update_endpoint.is_empty() {
        validate_https(&preferences.update_endpoint)?;
    }
    preferences.last_update_check = preferences.last_update_check.trim().to_string();
    preferences.last_update_version = preferences.last_update_version.trim().to_string();
    preferences.last_update_result = match preferences.last_update_result.trim() {
        "up_to_date" | "available" | "error" => preferences.last_update_result.trim().to_string(),
        _ => String::new(),
    };
    Ok(preferences)
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    let content = fs::read_to_string(path).ok()?;
    serde_json::from_str(&content).ok()
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> ApiResult<()> {
    let text =
        serde_json::to_string_pretty(value).map_err(|error| ApiError::io(error.to_string()))?;
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, text).map_err(|error| ApiError::io(error.to_string()))?;
    if path.exists() {
        fs::remove_file(path).map_err(|error| ApiError::io(error.to_string()))?;
    }
    fs::rename(&temporary, path).map_err(|error| ApiError::io(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_manager_protects_windows_and_self_entries() {
        assert!(startup_protection_reason("Windows Security", "security.exe").is_some());
        assert!(startup_protection_reason("Vendor", "%SystemRoot%\\System32\\tool.exe").is_some());
        assert!(startup_protection_reason("WinCore X", "wincorex.exe").is_some());
        assert!(startup_protection_reason("User Notes", "C:\\Users\\me\\notes.exe").is_none());
    }

    #[test]
    fn startup_manager_decodes_string_registry_values_and_rejects_other_types() {
        let value = RegValue {
            vtype: REG_SZ,
            bytes: "C:\\Apps\\Example.exe\0"
                .encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect(),
        };
        assert_eq!(
            startup_value_text(&value).as_deref(),
            Some("C:\\Apps\\Example.exe")
        );

        let unsupported = RegValue {
            vtype: winreg::enums::REG_DWORD,
            bytes: vec![1, 0, 0, 0],
        };
        assert_eq!(startup_value_text(&unsupported), None);
    }

    fn preferences_with_profile(profile: &str) -> AppPreferences {
        AppPreferences {
            profile: profile.to_string(),
            ..AppPreferences::default()
        }
    }

    #[test]
    fn default_preferences_require_profile_selection() {
        assert_eq!(AppPreferences::default().profile, "");
        assert!(!is_valid_profile(""));
    }

    #[test]
    fn normalize_preferences_accepts_known_profiles() {
        for profile in ["personal", "game", "advanced"] {
            let normalized = normalize_preferences(preferences_with_profile(profile))
                .expect("known profile should normalize");
            assert_eq!(normalized.profile, profile);
        }
    }

    #[test]
    fn normalize_preferences_trims_and_lowercases_profile() {
        let normalized = normalize_preferences(preferences_with_profile("  GAME  "))
            .expect("known profile should normalize");
        assert_eq!(normalized.profile, "game");
    }

    #[test]
    fn normalize_preferences_clears_unknown_profile() {
        let normalized = normalize_preferences(preferences_with_profile("unrestricted"))
            .expect("unknown profile should not fail");
        assert_eq!(
            normalized.profile, "",
            "unknown values must not grant every module"
        );
    }

    #[test]
    fn legacy_preferences_without_profile_deserialize_to_unselected() {
        let legacy = r#"{
            "theme": "dark",
            "language": "tr",
            "autostart": false,
            "minimize_to_tray": false,
            "close_to_tray": false,
            "always_on_top": false,
            "update_endpoint": ""
        }"#;
        let parsed: AppPreferences =
            serde_json::from_str(legacy).expect("legacy preferences should deserialize");
        assert_eq!(parsed.profile, "");
        assert!(
            parsed.auto_update_check,
            "legacy preferences must keep automatic update checks enabled by default"
        );
        assert!(parsed.last_update_check.is_empty());
    }

    #[test]
    fn normalize_preferences_accepts_only_known_update_results() {
        let mut preferences = AppPreferences::default();
        preferences.last_update_result = "  available  ".to_string();
        preferences.last_update_version = " 1.2.3 ".to_string();
        let normalized = normalize_preferences(preferences).expect("valid update state");
        assert_eq!(normalized.last_update_result, "available");
        assert_eq!(normalized.last_update_version, "1.2.3");

        let mut preferences = AppPreferences::default();
        preferences.last_update_result = "something-else".to_string();
        let normalized = normalize_preferences(preferences).expect("unknown state is ignored");
        assert_eq!(normalized.last_update_result, "");
    }

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("wincorex-{tag}-{}", uuid::Uuid::new_v4()))
    }

    #[test]
    fn is_expired_uses_retention_window_and_parses_rfc3339() {
        let now = DateTime::parse_from_rfc3339("2026-12-07T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        // Older than 7 days -> expired.
        assert!(is_expired("2026-11-01T00:00:00Z", now, 7));
        // Within the window -> kept.
        assert!(!is_expired("2026-12-06T00:00:00Z", now, 7));
        // Exactly at the boundary is still within the window (not less than).
        assert!(!is_expired("2026-11-30T12:00:00Z", now, 7));
    }

    #[test]
    fn is_expired_preserves_missing_and_unparseable_timestamps() {
        let now = DateTime::parse_from_rfc3339("2026-12-07T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        assert!(!is_expired("", now, 7), "empty date must be preserved");
        assert!(
            !is_expired("not-a-date", now, 7),
            "unparseable date must be preserved"
        );
        assert!(
            !is_expired("   ", now, 7),
            "whitespace date must be preserved"
        );
    }

    #[test]
    fn prune_expired_cleanup_backups_removes_only_expired() {
        let base = temp_dir("retention");
        let storage = Storage::test_instance(base.clone()).expect("storage");
        let backups = base.join("backups");

        let old_dir = backups.join("old-cleanup");
        let recent_dir = backups.join("recent-cleanup");
        std::fs::create_dir_all(&old_dir).expect("old dir");
        std::fs::create_dir_all(&recent_dir).expect("recent dir");
        std::fs::write(old_dir.join("a.txt"), b"old").expect("old file");
        std::fs::write(recent_dir.join("b.txt"), b"recent").expect("recent file");
        let unrelated = backups.join("keep-me.txt");
        std::fs::write(&unrelated, b"keep").expect("unrelated file");

        let mut old_entry = HistoryEntry::new("op.cleanup", "cleanup", "old", "safe");
        old_entry.timestamp = "2020-01-01T00:00:00Z".to_string();
        let old_id = old_entry.id.clone();
        storage
            .record(
                old_entry,
                Some(RollbackAction::CleanupFiles {
                    root: old_dir.to_string_lossy().to_string(),
                    count: 1,
                }),
            )
            .expect("record old");

        let recent_entry = HistoryEntry::new("op.cleanup", "cleanup", "recent", "safe");
        let recent_id = recent_entry.id.clone();
        storage
            .record(
                recent_entry,
                Some(RollbackAction::CleanupFiles {
                    root: recent_dir.to_string_lossy().to_string(),
                    count: 1,
                }),
            )
            .expect("record recent");

        let summary = storage.prune_expired_cleanup_backups(7);
        assert_eq!(summary.pruned, 1, "only the expired backup is pruned");
        assert_eq!(summary.kept, 1, "the recent backup is kept");
        assert!(summary.errors.is_empty(), "no errors: {:?}", summary.errors);

        assert!(!old_dir.exists(), "expired backup must be removed");
        assert!(recent_dir.exists(), "recent backup must remain");
        assert!(
            unrelated.exists(),
            "non-cleanup files must never be touched"
        );
        assert!(
            storage.rollback_for(&old_id).is_none(),
            "old rollback record removed"
        );
        assert!(
            storage.rollback_for(&recent_id).is_some(),
            "recent rollback record kept"
        );
        assert!(
            !storage.entry(&old_id).expect("old entry").undoable,
            "old entry no longer undoable"
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn prune_expired_preserves_missing_date_and_out_of_scope() {
        let base = temp_dir("retention-meta");
        let backups = base.join("backups");
        std::fs::create_dir_all(&backups).expect("backups dir");

        // Missing timestamp: written directly because `record` fills empty dates.
        let no_date_dir = backups.join("no-date-cleanup");
        std::fs::create_dir_all(&no_date_dir).expect("no-date dir");
        std::fs::write(no_date_dir.join("a.txt"), b"x").expect("file");

        // Out-of-scope root (outside backups): expired but must be preserved.
        let outside_dir = base.join("outside-cleanup");
        std::fs::create_dir_all(&outside_dir).expect("outside dir");
        std::fs::write(outside_dir.join("b.txt"), b"y").expect("file");

        let history = vec![
            HistoryEntry {
                id: "no-date".to_string(),
                timestamp: String::new(),
                operation: "op.cleanup".to_string(),
                category: "cleanup".to_string(),
                description: "no date".to_string(),
                risk: "safe".to_string(),
                undoable: true,
                undone: false,
                details: Vec::new(),
            },
            HistoryEntry {
                id: "outside".to_string(),
                timestamp: "2020-01-01T00:00:00Z".to_string(),
                operation: "op.cleanup".to_string(),
                category: "cleanup".to_string(),
                description: "outside".to_string(),
                risk: "safe".to_string(),
                undoable: true,
                undone: false,
                details: Vec::new(),
            },
        ];
        write_json(&base.join("history.json"), &history).expect("write history");

        let mut rollbacks: HashMap<String, RollbackAction> = HashMap::new();
        rollbacks.insert(
            "no-date".to_string(),
            RollbackAction::CleanupFiles {
                root: no_date_dir.to_string_lossy().to_string(),
                count: 1,
            },
        );
        rollbacks.insert(
            "outside".to_string(),
            RollbackAction::CleanupFiles {
                root: outside_dir.to_string_lossy().to_string(),
                count: 1,
            },
        );
        write_json(&base.join("rollbacks.json"), &rollbacks).expect("write rollbacks");

        let storage = Storage::test_instance(base.clone()).expect("storage");
        let summary = storage.prune_expired_cleanup_backups(7);
        assert_eq!(summary.pruned, 0, "nothing may be pruned here");
        assert!(no_date_dir.exists(), "missing-date backup preserved");
        assert!(outside_dir.exists(), "out-of-scope backup preserved");
        assert!(
            summary.errors.iter().any(|e| e.contains("outside")),
            "out-of-scope attempt must be reported: {:?}",
            summary.errors
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn prune_skips_while_rollback_in_progress() {
        let base = temp_dir("retention-busy");
        let storage = Storage::test_instance(base.clone()).expect("storage");
        let backups = base.join("backups");

        let old_dir = backups.join("old-cleanup");
        std::fs::create_dir_all(&old_dir).expect("old dir");
        std::fs::write(old_dir.join("a.txt"), b"x").expect("file");
        let mut entry = HistoryEntry::new("op.cleanup", "cleanup", "old", "safe");
        entry.timestamp = "2020-01-01T00:00:00Z".to_string();
        storage
            .record(
                entry,
                Some(RollbackAction::CleanupFiles {
                    root: old_dir.to_string_lossy().to_string(),
                    count: 1,
                }),
            )
            .expect("record");

        // Hold the rollback lock to simulate a restore in progress.
        let guard = storage.begin_rollback().expect("acquire rollback lock");
        let summary = storage.prune_expired_cleanup_backups(7);
        assert!(
            summary.busy,
            "sweep must be skipped while a restore is running"
        );
        assert_eq!(summary.pruned, 0);
        assert!(
            old_dir.exists(),
            "no deletion during an in-progress restore"
        );

        drop(guard);
        let summary2 = storage.prune_expired_cleanup_backups(7);
        assert!(!summary2.busy);
        assert_eq!(summary2.pruned, 1);
        assert!(!old_dir.exists());

        let _ = std::fs::remove_dir_all(&base);
    }
}
