use crate::error::{ApiError, ApiResult};
use crate::powershell::{is_admin, quote_ps, run_script};
use crate::storage::{HistoryEntry, RollbackAction, Storage};
use crate::system::extract_json;
use crate::types::ToolResult;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;
use tauri::{AppHandle, Manager};

const GOODBYEDPI_VERSION_FALLBACK: &str = "0.2.2";
const GOODBYEDPI_SOURCE: &str = "https://github.com/ValdikSS/GoodbyeDPI/releases/tag/0.2.2";
const GOODBYEDPI_LICENSE: &str = "Apache-2.0; WinDivert LGPL-3.0/GPL-2.0";
const ZAPRET2_VERSION_FALLBACK: &str = "1.0.8";
const ZAPRET2_SOURCE: &str = "https://github.com/bol-van/zapret-win-bundle";
const ZAPRET2_LICENSE: &str = "MIT; WinDivert LGPL-3.0/GPL-2.0; Cygwin LGPL-3.0";

const GOODBYEDPI_SERVICE: &str = "GoodbyeDPI";
const ZAPRET2_SERVICE: &str = "WinCoreXZapret";

const DEFAULT_HOSTS: &[&str] = &[
    "roblox.com",
    "rbxcdn.com",
    "rbxinfra.net",
    "rbxtrk.com",
    "discord.gg",
    "discord.com",
    "discord.store",
    "discord.media",
    "discordapp.com",
    "discordapp.net",
    "discord.net",
    "pastebin.com",
    "protonvpn.com",
    "imvu.com",
    "cloudflare-dns.com",
    "sync.opera.com",
    "cloudflare-ech.com",
];

/// Tauri derives `resource_dir()` from a canonicalized `current_exe()`, so on
/// Windows it comes back as a verbatim path (`\\?\C:\Program Files\...`).
/// Zapret2's Lua loader rejects that prefix (`bad file '\\?\...'`) and PowerShell
/// native commands round-trip it inconsistently, so every path handed to an
/// engine, a service definition or a script is normalized first.
fn plain_path(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    if let Some(rest) = text.strip_prefix(r"\\?\") {
        return PathBuf::from(rest);
    }
    path.to_path_buf()
}

fn plain_text(path: &Path) -> String {
    plain_path(path).to_string_lossy().to_string()
}

/// First-run hostlist seed. GoodbyeDPI's hostlist mode needs at least one
/// effective domain, so the list is created populated instead of forcing the
/// user to hand-edit a file under AppData before Start works.
fn default_host_domains() -> Vec<String> {
    let mut hosts: Vec<String> = DEFAULT_HOSTS.iter().map(|host| (*host).to_string()).collect();
    hosts.sort();
    hosts.dedup();
    hosts
}

/// Fail-closed engine layout check shared by start, restart and driver install.
/// A missing `zapret-lib.lua` used to surface as an opaque Lua error from
/// `winws2.exe`; here it stops before anything is spawned.
fn verify_engine_layout(engine: &Engine) -> ApiResult<()> {
    if !engine.dir.is_dir() {
        return Err(ApiError::new(
            "engine_dir_missing",
            format!(
                "{} motor çalışma dizini erişilebilir değil: {}",
                engine.kind.label(),
                plain_text(&engine.dir)
            ),
        ));
    }
    if !engine.exe.is_file() {
        return Err(ApiError::new(
            "engine_missing",
            format!(
                "{} motor yürütülebilir dosyası bulunamadı: {}",
                engine.kind.label(),
                plain_text(&engine.exe)
            ),
        ));
    }
    if engine.kind == EngineKind::Zapret2 {
        for lua in ["zapret-lib.lua", "zapret-antidpi.lua", "zapret-auto.lua"] {
            let path = engine.dir.join("lua").join(lua);
            if !path.is_file() {
                return Err(ApiError::new(
                    "zapret_lua_missing",
                    format!(
                        "Zapret2 Lua başlatma dosyası eksik: {}. Kurulum veya portable paket bütünlüğünü doğrulayın (xecdi/zapret/lua).",
                        plain_text(&path)
                    ),
                ));
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EngineKind {
    Zapret2,
    GoodbyeDpi,
}

impl EngineKind {
    fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "zapret2" | "zapret" | "zapret-2" | "winws2" => Some(Self::Zapret2),
            "goodbyedpi" | "goodbye-dpi" | "goodbye" | "gdp" => Some(Self::GoodbyeDpi),
            _ => None,
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Zapret2 => "zapret2",
            Self::GoodbyeDpi => "goodbyedpi",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Zapret2 => "Zapret2",
            Self::GoodbyeDpi => "GoodbyeDPI",
        }
    }

    fn process_name(self) -> &'static str {
        match self {
            Self::Zapret2 => "winws2.exe",
            Self::GoodbyeDpi => "goodbyedpi.exe",
        }
    }

    fn service_name(self) -> &'static str {
        match self {
            Self::Zapret2 => ZAPRET2_SERVICE,
            Self::GoodbyeDpi => GOODBYEDPI_SERVICE,
        }
    }

    fn driver_service(self) -> &'static str {
        match self {
            Self::Zapret2 => "WinDivert",
            Self::GoodbyeDpi => "WinDivert1.4",
        }
    }
}

#[derive(Debug, Clone)]
struct Engine {
    kind: EngineKind,
    dir: PathBuf,
    exe: PathBuf,
    version: String,
    source: String,
    license: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DpiConfig {
    pub engine: String,
    pub strategy_id: String,
    pub filter: String,
    pub custom_args: Vec<String>,
    /// Legacy GoodbyeDPI-only field kept for backwards-compatible config files.
    pub use_blacklist: bool,
}

impl Default for DpiConfig {
    fn default() -> Self {
        Self {
            engine: EngineKind::Zapret2.id().to_string(),
            strategy_id: "iss".to_string(),
            filter: "hostlist".to_string(),
            custom_args: Vec::new(),
            use_blacklist: false,
        }
    }
}

impl DpiConfig {
    fn kind(&self) -> EngineKind {
        EngineKind::parse(&self.engine).unwrap_or(EngineKind::Zapret2)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct DpiStrategy {
    pub id: String,
    pub args: Vec<String>,
    pub recommended: bool,
    pub builtin: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DpiConflict {
    pub id: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DpiEngineStatus {
    pub id: String,
    pub label: String,
    pub available: bool,
    pub version: String,
    pub source: String,
    pub license: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DpiStatus {
    pub engine_available: bool,
    pub engine_version: String,
    pub engine_dir: String,
    pub engine_source: String,
    pub engine_license: String,
    pub engines: Vec<DpiEngineStatus>,
    pub is_admin: bool,
    pub running: bool,
    pub ready: bool,
    pub mode: String,
    pub active_engine: String,
    pub selected_engine: String,
    pub selected_strategy: String,
    pub selected_filter: String,
    pub service_name: String,
    pub service_installed: bool,
    pub service_owned: bool,
    pub service_running: bool,
    pub service_state: String,
    pub service_start_mode: String,
    pub service_command: String,
    pub process_running: bool,
    pub process_id: Option<u32>,
    pub driver_installed: bool,
    pub driver_state: String,
    pub driver_name: String,
    pub autostart: bool,
    pub active_strategy: String,
    pub active_filter: String,
    pub active_args: String,
    pub conflicts: Vec<DpiConflict>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DpiLists {
    pub hostlist: Vec<String>,
    pub excludelist: Vec<String>,
    pub effective_count: usize,
    pub hostlist_path: String,
    pub excludelist_path: String,
    pub effective_path: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DpiLogs {
    pub lines: Vec<String>,
    pub path: String,
    pub engine_lines: Vec<String>,
    pub engine_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DpiCheck {
    pub id: String,
    pub url: String,
    pub ok: bool,
    pub status: String,
    pub latency_ms: i64,
    #[serde(default)]
    pub detail: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct RawService {
    #[serde(default)]
    name: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    start_mode: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    pid: u32,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct RawDriver {
    #[serde(default)]
    name: String,
    #[serde(default)]
    state: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct RawProcess {
    #[serde(default)]
    name: String,
    #[serde(default)]
    pid: u32,
    #[serde(default)]
    path: String,
    #[serde(default)]
    command: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct RawStatus {
    #[serde(default)]
    services: Vec<RawService>,
    #[serde(default)]
    drivers: Vec<RawDriver>,
    #[serde(default)]
    processes: Vec<RawProcess>,
    #[serde(default)]
    bfe: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct ActiveState {
    #[serde(default)]
    engine: String,
    #[serde(default)]
    strategy_id: String,
    #[serde(default)]
    filter: String,
    #[serde(default)]
    pid: Option<u32>,
    #[serde(default)]
    mode: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct EngineManifest {
    #[serde(default)]
    version: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    license: String,
}

fn data_dir(storage: &Storage) -> ApiResult<PathBuf> {
    let dir = storage.data_dir().join("xecdi");
    fs::create_dir_all(&dir).map_err(|error| ApiError::io(error.to_string()))?;
    Ok(dir)
}

fn config_path(storage: &Storage) -> ApiResult<PathBuf> {
    Ok(data_dir(storage)?.join("config.json"))
}

fn hostlist_path(storage: &Storage) -> ApiResult<PathBuf> {
    Ok(data_dir(storage)?.join("hostlist.txt"))
}

fn excludelist_path(storage: &Storage) -> ApiResult<PathBuf> {
    Ok(data_dir(storage)?.join("excludelist.txt"))
}

fn effective_path(storage: &Storage) -> ApiResult<PathBuf> {
    Ok(data_dir(storage)?.join("effective-blacklist.txt"))
}

fn autohostlist_path(storage: &Storage) -> ApiResult<PathBuf> {
    Ok(data_dir(storage)?.join("autohostlist.txt"))
}

fn log_path(storage: &Storage) -> ApiResult<PathBuf> {
    Ok(data_dir(storage)?.join("xecdi.log"))
}

fn engine_stdout_path(storage: &Storage) -> ApiResult<PathBuf> {
    Ok(data_dir(storage)?.join("engine.stdout.log"))
}

fn engine_stderr_path(storage: &Storage) -> ApiResult<PathBuf> {
    Ok(data_dir(storage)?.join("engine.stderr.log"))
}

fn pid_path(storage: &Storage) -> ApiResult<PathBuf> {
    Ok(data_dir(storage)?.join("process.pid"))
}

fn active_state_path(storage: &Storage) -> ApiResult<PathBuf> {
    Ok(data_dir(storage)?.join("active.json"))
}

fn engine_candidate_dirs(app: &AppHandle) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(resources) = app.path().resource_dir() {
        // resource_dir() is a verbatim `\\?\` path on Windows; normalize it once
        // here so every engine path built from it is engine-safe.
        let resources = plain_path(&resources);
        dirs.push(resources.join("xecdi"));
        dirs.push(resources.join("xecdi").join("zapret"));
        dirs.push(resources.join("resources").join("xecdi"));
        dirs.push(resources.join("resources").join("xecdi").join("zapret"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let parent = plain_path(parent);
            let bases = [
                parent.clone(),
                parent.join("resources"),
                parent.join("..").join("resources"),
            ];
            for base in bases {
                dirs.push(base.join("xecdi"));
                dirs.push(base.join("xecdi").join("zapret"));
            }
        }
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    dirs.push(manifest.join("resources").join("xecdi"));
    dirs.push(manifest.join("resources").join("xecdi").join("zapret"));
    dirs
}

fn read_manifest(dir: &Path, fallback: (&str, &str, &str)) -> (String, String, String) {
    if let Ok(text) = fs::read_to_string(dir.join("engine.json")) {
        if let Ok(value) = serde_json::from_str::<EngineManifest>(&text) {
            let version = if value.version.trim().is_empty() {
                fallback.0.to_string()
            } else {
                value.version
            };
            let source = if value.source.trim().is_empty() {
                fallback.1.to_string()
            } else {
                value.source
            };
            let license = if value.license.trim().is_empty() {
                fallback.2.to_string()
            } else {
                value.license
            };
            return (version, source, license);
        }
    }
    (
        fallback.0.to_string(),
        fallback.1.to_string(),
        fallback.2.to_string(),
    )
}

fn engine_in_dir(kind: EngineKind, dir: &Path) -> Option<Engine> {
    let dir = plain_path(dir);
    let dir = dir.as_path();
    let (exe, required): (PathBuf, Vec<PathBuf>) = match kind {
        EngineKind::GoodbyeDpi => (
            dir.join("goodbyedpi.exe"),
            vec![dir.join("WinDivert.dll"), dir.join("WinDivert64.sys")],
        ),
        EngineKind::Zapret2 => (
            dir.join("winws2.exe"),
            vec![
                dir.join("cygwin1.dll"),
                dir.join("WinDivert.dll"),
                dir.join("WinDivert64.sys"),
                dir.join("lua").join("zapret-lib.lua"),
                dir.join("lua").join("zapret-antidpi.lua"),
            ],
        ),
    };
    if !exe.is_file() || required.iter().any(|path| !path.is_file()) {
        return None;
    }
    let fallback = match kind {
        EngineKind::Zapret2 => (ZAPRET2_VERSION_FALLBACK, ZAPRET2_SOURCE, ZAPRET2_LICENSE),
        EngineKind::GoodbyeDpi => (
            GOODBYEDPI_VERSION_FALLBACK,
            GOODBYEDPI_SOURCE,
            GOODBYEDPI_LICENSE,
        ),
    };
    let (version, source, license) = read_manifest(dir, fallback);
    Some(Engine {
        kind,
        dir: dir.to_path_buf(),
        exe,
        version,
        source,
        license,
    })
}

fn find_engine(app: &AppHandle, kind: EngineKind) -> Option<Engine> {
    engine_candidate_dirs(app)
        .into_iter()
        .find_map(|dir| engine_in_dir(kind, &dir))
}

fn require_engine(app: &AppHandle, kind: EngineKind) -> ApiResult<Engine> {
    find_engine(app, kind).ok_or_else(|| {
        ApiError::new(
            "engine_missing",
            format!(
                "{} motor dosyaları bulunamadı. Kurulum veya portable paket bütünlüğünü doğrulayın.",
                kind.label()
            ),
        )
    })
}

fn normalize_config(mut config: DpiConfig) -> DpiConfig {
    let legacy_strategy = matches!(
        config.strategy_id.as_str(),
        "default" | "compat" | "stable" | "strong" | "fragsni" | "fast"
    );
    let kind = EngineKind::parse(&config.engine)
        .or_else(|| legacy_strategy.then_some(EngineKind::GoodbyeDpi))
        .unwrap_or(EngineKind::Zapret2);
    config.engine = kind.id().to_string();

    config.strategy_id = match config.strategy_id.trim().to_ascii_lowercase().as_str() {
        "iss" | "isp" => "iss".to_string(),
        "discord" | "discord_roblox" | "discord-roblox" | "roblox" => "discord".to_string(),
        "automatic" | "auto" | "otomatik" => "automatic".to_string(),
        "custom" | "manual" | "ozel" | "özel" => "custom".to_string(),
        _ if legacy_strategy => "iss".to_string(),
        _ => "iss".to_string(),
    };

    config.filter = match config.filter.trim().to_ascii_lowercase().as_str() {
        "hostlist" | "auto_hostlist" | "auto" | "otomatik" | "list" => "hostlist".to_string(),
        "all" | "tumu" | "tümü" | "every" => "all".to_string(),
        "" => {
            if config.use_blacklist {
                "hostlist".to_string()
            } else {
                "hostlist".to_string()
            }
        }
        _ => "hostlist".to_string(),
    };

    config.use_blacklist = config.filter == "hostlist";
    config
}

pub fn load_config(storage: &Storage) -> DpiConfig {
    let Ok(path) = config_path(storage) else {
        return DpiConfig::default();
    };
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<DpiConfig>(&text).ok())
        .map(normalize_config)
        .unwrap_or_default()
}

fn save_config_file(storage: &Storage, config: &DpiConfig) -> ApiResult<()> {
    let path = config_path(storage)?;
    let text =
        serde_json::to_string_pretty(config).map_err(|error| ApiError::io(error.to_string()))?;
    fs::write(path, text).map_err(|error| ApiError::io(error.to_string()))
}

fn strategy_args(kind: EngineKind, strategy_id: &str) -> Vec<String> {
    match (kind, strategy_id) {
        (EngineKind::Zapret2, "iss") => vec![
            "--payload=tls_client_hello".to_string(),
            "--lua-desync=multidisorder:pos=2:seqovl=1".to_string(),
        ],
        (EngineKind::Zapret2, "discord") => vec![
            "--payload=tls_client_hello".to_string(),
            "--lua-desync=fake:blob=fake_default_tls:ip_ttl=5:repeats=1".to_string(),
            "--lua-desync=multidisorder:pos=2:seqovl=1".to_string(),
        ],
        (EngineKind::Zapret2, "automatic") => vec![
            "--payload=tls_client_hello".to_string(),
            "--lua-desync=multisplit:blob=fake_default_tls:ip_ttl=5:pos=2:nodrop:repeats=1"
                .to_string(),
        ],
        (EngineKind::GoodbyeDpi, "iss")
        | (EngineKind::GoodbyeDpi, "discord")
        | (EngineKind::GoodbyeDpi, "automatic") => vec!["-9".to_string()],
        _ => Vec::new(),
    }
}

pub fn builtin_strategies() -> Vec<DpiStrategy> {
    [
        ("iss", true),
        ("discord", true),
        ("automatic", true),
        ("custom", false),
    ]
    .into_iter()
    .map(|(id, recommended)| DpiStrategy {
        id: id.to_string(),
        args: strategy_args(EngineKind::Zapret2, id),
        recommended,
        builtin: id != "custom",
    })
    .collect()
}

pub fn strategies(storage: &Storage) -> Vec<DpiStrategy> {
    let config = load_config(storage);
    let kind = config.kind();
    builtin_strategies()
        .into_iter()
        .map(|mut strategy| {
            if strategy.id == "custom" {
                strategy.args = config.custom_args.clone();
            } else {
                strategy.args = strategy_args(kind, &strategy.id);
            }
            strategy
        })
        .collect()
}

fn validate_custom_args(args: &[String]) -> ApiResult<()> {
    if args.len() > 64 {
        return Err(ApiError::validation(
            "Özel strateji en fazla 64 argüman içerebilir.",
        ));
    }
    for arg in args {
        let trimmed = arg.trim();
        if trimmed.is_empty() || trimmed.len() > 320 {
            return Err(ApiError::validation(
                "Özel strateji argümanları boş olamaz ve 320 karakteri aşamaz.",
            ));
        }
        if trimmed == "--blacklist" || trimmed == "-b" {
            return Err(ApiError::validation(
                "--blacklist argümanını doğrudan eklemeyin; Filtre seçeneğini kullanın.",
            ));
        }
        if !trimmed.chars().all(|ch| {
            ch.is_ascii_alphanumeric()
                || matches!(
                    ch,
                    '-' | '_' | '.' | ':' | '/' | '\\' | '=' | ',' | '+' | '@' | '*'
                )
        }) {
            return Err(ApiError::validation(format!(
                "Geçersiz veya güvenli olmayan argüman: {trimmed}"
            )));
        }
    }
    Ok(())
}

fn normalize_domain(line: &str) -> Option<String> {
    let mut value = line.trim().to_lowercase();
    if value.is_empty() || value.starts_with('#') {
        return None;
    }
    if let Some(rest) = value
        .strip_prefix("https://")
        .or_else(|| value.strip_prefix("http://"))
    {
        value = rest.to_string();
    }
    value = value
        .split('/')
        .next()
        .unwrap_or_default()
        .split(':')
        .next()
        .unwrap_or_default()
        .trim_start_matches("*.")
        .trim_start_matches('.')
        .trim_end_matches('.')
        .to_string();
    if value.len() < 2 || value.len() > 253 {
        return None;
    }
    if !value
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '.')
    {
        return None;
    }
    if value.starts_with('-') || value.ends_with('-') || value.contains("..") {
        return None;
    }
    Some(value)
}

fn normalize_list(lines: &[String]) -> ApiResult<Vec<String>> {
    let mut valid = Vec::new();
    let mut invalid = Vec::new();
    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(domain) = normalize_domain(trimmed) {
            valid.push(domain);
        } else {
            invalid.push(trimmed.to_string());
        }
    }
    if !invalid.is_empty() {
        return Err(ApiError::validation(format!(
            "Geçersiz alan adı satırları var: {}",
            invalid.into_iter().take(8).collect::<Vec<_>>().join(", ")
        )));
    }
    valid.sort();
    valid.dedup();
    Ok(valid)
}

fn read_list(path: &Path) -> ApiResult<Vec<String>> {
    let text = fs::read_to_string(path)
        .map_err(|error| ApiError::io(format!("{}: {error}", path.display())))?;
    let mut values = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some(domain) = normalize_domain(line) else {
            return Err(ApiError::validation(format!(
                "{} dosyasında {}. satır geçerli bir alan adı değil.",
                path.display(),
                index + 1
            )));
        };
        values.push(domain);
    }
    values.sort();
    values.dedup();
    Ok(values)
}

fn ensure_list_files(storage: &Storage) -> ApiResult<()> {
    let hostlist = hostlist_path(storage)?;
    let excludelist = excludelist_path(storage)?;
    // First run: seed the hostlist with the bundled defaults instead of an empty
    // file. Hostlist mode has nothing to match with zero domains, and asking the
    // user to open %APPDATA%\com.wincorex.app\xecdi\hostlist.txt in Notepad just
    // to press Start is not a workflow.
    if !hostlist.exists() {
        write_list(&hostlist, &default_host_domains())?;
    }
    if !excludelist.exists() {
        write_list(&excludelist, &[])?;
    }
    for path in [hostlist, excludelist] {
        if !path.is_file() {
            return Err(ApiError::io(format!(
                "Liste yolu normal bir dosya değil: {}",
                path.display()
            )));
        }
    }
    Ok(())
}

fn write_list(path: &Path, values: &[String]) -> ApiResult<()> {
    let mut text = values.join("\r\n");
    if !text.is_empty() {
        text.push_str("\r\n");
    }
    fs::write(path, text).map_err(|error| ApiError::io(error.to_string()))
}

/// Zapret2 fills this file itself while it detects blocked hosts. WinCore X only
/// guarantees the file exists so `--hostlist-auto` never points at a missing path.
fn ensure_autohostlist(storage: &Storage) -> ApiResult<PathBuf> {
    let path = autohostlist_path(storage)?;
    if !path.exists() {
        write_list(&path, &[])?;
    }
    Ok(path)
}

fn effective_domains(storage: &Storage, include_defaults: bool) -> ApiResult<Vec<String>> {
    ensure_list_files(storage)?;
    let mut hosts = read_list(&hostlist_path(storage)?)?;
    let excluded = read_list(&excludelist_path(storage)?)?;
    if include_defaults {
        for host in DEFAULT_HOSTS {
            if !hosts.iter().any(|existing| existing == host) {
                hosts.push(host.to_string());
            }
        }
    }
    let mut effective: Vec<String> = hosts
        .into_iter()
        .filter(|host| {
            !excluded
                .iter()
                .any(|exclude| host == exclude || host.ends_with(&format!(".{exclude}")))
        })
        .collect();
    effective.sort();
    effective.dedup();
    Ok(effective)
}

fn write_effective_blacklist(
    storage: &Storage,
    include_defaults: bool,
) -> ApiResult<(PathBuf, usize)> {
    let domains = effective_domains(storage, include_defaults)?;
    if domains.is_empty() {
        return Err(ApiError::new(
            "empty_blacklist",
            "GoodbyeDPI hostlist modu için etkin alan adı yok. Hostlist'e en az bir geçerli alan adı ekleyin veya filtreyi Tümü olarak seçin.",
        ).with_detail(format!(
            "Hostlist: {}; excludelist: {}; etkin alan: 0",
            hostlist_path(storage)?.display(),
            excludelist_path(storage)?.display()
        )));
    }
    let path = effective_path(storage)?;
    write_list(&path, &domains)?;
    Ok((path, domains.len()))
}

fn strategy_for(kind: EngineKind, config: &DpiConfig) -> ApiResult<Vec<String>> {
    if config.strategy_id == "custom" {
        validate_custom_args(&config.custom_args)?;
        if config.custom_args.is_empty() {
            return Err(ApiError::validation(
                "Özel strateji için en az bir motor argümanı girin.",
            ));
        }
        return Ok(config.custom_args.clone());
    }
    let args = strategy_args(kind, &config.strategy_id);
    if args.is_empty() {
        return Err(ApiError::validation("Bilinmeyen XecDPI stratejisi."));
    }
    Ok(args)
}

fn build_args_for(
    storage: &Storage,
    engine: &Engine,
    config: &DpiConfig,
) -> ApiResult<Vec<String>> {
    verify_engine_layout(engine)?;
    let mut strategy = strategy_for(engine.kind, config)?;
    match engine.kind {
        EngineKind::Zapret2 => {
            let lua_dir = engine.dir.join("lua");
            let mut args = vec![
                "--wf-l3=ipv4".to_string(),
                "--wf-tcp-out=0-65535".to_string(),
                "--wf-udp-out=0-65535".to_string(),
            ];
            if config.filter == "hostlist" {
                let exclude = excludelist_path(storage)?;
                if !exclude.exists() {
                    write_list(&exclude, &[])?;
                }
                args.push(format!("--hostlist-exclude={}", plain_text(&exclude)));
            }
            args.append(&mut strategy);
            for lua in ["zapret-lib.lua", "zapret-antidpi.lua", "zapret-auto.lua"] {
                args.push(format!("--lua-init=@{}", plain_text(&lua_dir.join(lua))));
            }
            if config.filter == "hostlist" {
                let auto = ensure_autohostlist(storage)?;
                args.push(format!("--hostlist-auto={}", plain_text(&auto)));
            }
            Ok(args)
        }
        EngineKind::GoodbyeDpi => {
            if config.filter == "hostlist" {
                let include_defaults = config.strategy_id == "discord";
                let (path, _) = write_effective_blacklist(storage, include_defaults)?;
                strategy.push("--blacklist".to_string());
                strategy.push(plain_text(&path));
            }
            Ok(strategy)
        }
    }
}

fn service_bin_path(engine: &Engine, args: &[String]) -> String {
    let mut parts = vec![format!("\"{}\"", plain_text(&engine.exe))];
    for arg in args {
        if arg.contains(' ') {
            parts.push(format!("\"{arg}\""));
        } else {
            parts.push(arg.clone());
        }
    }
    parts.join(" ")
}

fn ps_arg(arg: &str) -> String {
    if arg.contains(' ') {
        quote_ps(&format!("\"{arg}\""))
    } else {
        quote_ps(arg)
    }
}

fn append_log(storage: &Storage, level: &str, message: &str) {
    let Ok(path) = log_path(storage) else {
        return;
    };
    let timestamp = crate::storage::now();
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "[{timestamp}] [{level}] {message}");
    }
}

pub fn log_failure(storage: &Storage, operation: &str, error: &ApiError) {
    let detail = error.detail.as_deref().unwrap_or("");
    append_log(
        storage,
        "ERROR",
        &format!(
            "{operation} başarısız: {} {} {}",
            error.code, error.message, detail
        ),
    );
}

fn tail_lines(path: &Path, limit: usize) -> Vec<String> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let lines: Vec<String> = text
        .lines()
        .map(|line| line.trim_end().to_string())
        .filter(|line| !line.is_empty())
        .collect();
    let start = lines.len().saturating_sub(limit);
    lines[start..].to_vec()
}

fn read_saved_pid(storage: &Storage) -> Option<u32> {
    pid_path(storage)
        .ok()
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|text| text.trim().parse::<u32>().ok())
}

fn read_active_state(storage: &Storage) -> Option<ActiveState> {
    active_state_path(storage)
        .ok()
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|text| serde_json::from_str::<ActiveState>(&text).ok())
}

fn write_active_state(
    storage: &Storage,
    engine: EngineKind,
    config: &DpiConfig,
    pid: Option<u32>,
    mode: &str,
) -> ApiResult<()> {
    let state = ActiveState {
        engine: engine.id().to_string(),
        strategy_id: config.strategy_id.clone(),
        filter: config.filter.clone(),
        pid,
        mode: mode.to_string(),
    };
    let path = active_state_path(storage)?;
    let text =
        serde_json::to_string_pretty(&state).map_err(|error| ApiError::io(error.to_string()))?;
    fs::write(path, text).map_err(|error| ApiError::io(error.to_string()))
}

fn clear_active_state(storage: &Storage) {
    if let Ok(path) = active_state_path(storage) {
        let _ = fs::remove_file(path);
    }
    if let Ok(path) = pid_path(storage) {
        let _ = fs::remove_file(path);
    }
}

fn raw_status() -> ApiResult<RawStatus> {
    let script = r#"
$serviceNames = @('GoodbyeDPI','WinCoreXZapret')
$serviceList = @()
foreach ($name in $serviceNames) {
  $svc = Get-CimInstance Win32_Service -Filter "Name='$name'" -ErrorAction SilentlyContinue
  if ($svc) {
    $serviceList += [pscustomobject]@{
      name=[string]$svc.Name
      installed=$true
      state=[string]$svc.State
      start_mode=[string]$svc.StartMode
      path=[string]$svc.PathName
      pid=[int]$svc.ProcessId
    }
  }
}
$driverNames = @('WinDivert','WinDivert1.4','WinDivert14','monkey')
$driverList = @()
foreach ($name in $driverNames) {
  $drv = Get-Service -Name $name -ErrorAction SilentlyContinue
  if ($drv) {
    $driverList += [pscustomobject]@{
      name=[string]$drv.Name
      installed=$true
      state=[string]$drv.Status
    }
  }
}
$procs = @(Get-CimInstance Win32_Process -Filter "Name='goodbyedpi.exe' OR Name='winws.exe' OR Name='winws2.exe' OR Name='spoofdpi.exe' OR Name='green-tunnel.exe'" -ErrorAction SilentlyContinue)
$procJson = @($procs | ForEach-Object {
  [pscustomobject]@{
    name=[string]$_.Name
    pid=[int]$_.ProcessId
    path=[string]$_.ExecutablePath
    command=[string]$_.CommandLine
  }
})
$bfe = Get-Service -Name 'BFE' -ErrorAction SilentlyContinue
$bfeStatus = if ($bfe) { [string]$bfe.Status } else { 'unknown' }
[pscustomobject]@{
  services=@($serviceList)
  drivers=@($driverList)
  processes=@($procJson)
  bfe=$bfeStatus
} | ConvertTo-Json -Depth 6 -Compress
"#;
    let output = run_script(script, false, 35)?;
    let json = extract_json(&output)?;
    serde_json::from_str::<RawStatus>(&json).map_err(|error| {
        ApiError::new("parse_error", "XecDPI durumu okunamadı.").with_detail(error.to_string())
    })
}

fn service_owned(service: &RawService, engine: Option<&Engine>) -> bool {
    let Some(engine) = engine else {
        return false;
    };
    let exe = plain_text(&engine.exe).to_lowercase();
    !exe.is_empty() && service.path.to_lowercase().contains(&exe)
}

fn active_process_kind(process: &RawProcess) -> Option<EngineKind> {
    if process.name.eq_ignore_ascii_case("goodbyedpi.exe") {
        Some(EngineKind::GoodbyeDpi)
    } else if process.name.eq_ignore_ascii_case("winws2.exe")
        || process.name.eq_ignore_ascii_case("winws.exe")
    {
        Some(EngineKind::Zapret2)
    } else {
        None
    }
}

fn service_kind(service: &RawService) -> Option<EngineKind> {
    if service.name.eq_ignore_ascii_case(GOODBYEDPI_SERVICE) {
        Some(EngineKind::GoodbyeDpi)
    } else if service.name.eq_ignore_ascii_case(ZAPRET2_SERVICE) {
        Some(EngineKind::Zapret2)
    } else {
        None
    }
}

fn engine_status(app: &AppHandle, kind: EngineKind) -> DpiEngineStatus {
    let engine = find_engine(app, kind);
    match engine {
        Some(engine) => DpiEngineStatus {
            id: kind.id().to_string(),
            label: kind.label().to_string(),
            available: true,
            version: engine.version,
            source: engine.source,
            license: engine.license,
        },
        None => DpiEngineStatus {
            id: kind.id().to_string(),
            label: kind.label().to_string(),
            available: false,
            version: match kind {
                EngineKind::Zapret2 => ZAPRET2_VERSION_FALLBACK.to_string(),
                EngineKind::GoodbyeDpi => GOODBYEDPI_VERSION_FALLBACK.to_string(),
            },
            source: match kind {
                EngineKind::Zapret2 => ZAPRET2_SOURCE.to_string(),
                EngineKind::GoodbyeDpi => GOODBYEDPI_SOURCE.to_string(),
            },
            license: match kind {
                EngineKind::Zapret2 => ZAPRET2_LICENSE.to_string(),
                EngineKind::GoodbyeDpi => GOODBYEDPI_LICENSE.to_string(),
            },
        },
    }
}

pub fn status(app: &AppHandle, storage: &Storage) -> ApiResult<DpiStatus> {
    let config = load_config(storage);
    let selected_kind = config.kind();
    let selected_engine = find_engine(app, selected_kind);
    let zapret = find_engine(app, EngineKind::Zapret2);
    let goodbye = find_engine(app, EngineKind::GoodbyeDpi);
    let raw = raw_status()?;
    let saved_pid = read_saved_pid(storage);

    let selected_service = raw.services.iter().find(|service| {
        service
            .name
            .eq_ignore_ascii_case(selected_kind.service_name())
    });
    let selected_service_owned = selected_service
        .map(|service| service_owned(service, selected_engine.as_ref()))
        .unwrap_or(false);
    let selected_service_running = selected_service
        .map(|service| service.state.eq_ignore_ascii_case("running"))
        .unwrap_or(false);

    // Only a process/service that points at *our* bundled engine counts as a
    // running XecDPI instance. Foreign DPI tools are reported as conflicts so
    // the status card never claims work that WinCore X did not start.
    let mut active_kind: Option<EngineKind> = None;
    let mut process_id = None;
    let mut active_args = String::new();
    let mut active_process = false;

    for process in &raw.processes {
        let Some(kind) = active_process_kind(process) else {
            continue;
        };
        let engine = match kind {
            EngineKind::Zapret2 => zapret.as_ref(),
            EngineKind::GoodbyeDpi => goodbye.as_ref(),
        };
        let exe_lower = engine
            .map(|engine| plain_text(&engine.exe).to_lowercase())
            .unwrap_or_default();
        let path_matches = !process.path.is_empty()
            && !exe_lower.is_empty()
            && process.path.to_lowercase() == exe_lower;
        let pid_matches = saved_pid == Some(process.pid);
        if path_matches || pid_matches {
            active_kind = Some(kind);
            process_id = Some(process.pid);
            active_args = process.command.clone();
            active_process = true;
            break;
        }
    }

    let mut active_service = false;
    if active_kind.is_none() {
        for service in &raw.services {
            if !service.state.eq_ignore_ascii_case("running") {
                continue;
            }
            let Some(kind) = service_kind(service) else {
                continue;
            };
            let engine = match kind {
                EngineKind::Zapret2 => zapret.as_ref(),
                EngineKind::GoodbyeDpi => goodbye.as_ref(),
            };
            if service_owned(service, engine) {
                active_kind = Some(kind);
                active_service = true;
                if service.pid > 0 {
                    process_id = Some(service.pid);
                }
                active_args = service.path.clone();
                break;
            }
        }
    }

    if !active_service {
        active_service = process_id
            .map(|pid| {
                raw.services.iter().any(|service| {
                    service.pid > 0
                        && service.pid == pid
                        && service.state.eq_ignore_ascii_case("running")
                })
            })
            .unwrap_or(false);
    }

    let running = active_kind.is_some();
    let mode = if running {
        if active_service {
            "service"
        } else {
            "process"
        }
    } else {
        "stopped"
    }
    .to_string();

    let driver_name = raw
        .drivers
        .iter()
        .find(|driver| driver.state.eq_ignore_ascii_case("running"))
        .or_else(|| raw.drivers.first())
        .map(|driver| driver.name.clone())
        .unwrap_or_default();
    // Existence means the driver service is installed; it may be stopped while
    // no DPI engine is running.
    let driver_installed = !driver_name.is_empty();
    let driver_state = raw
        .drivers
        .iter()
        .map(|driver| format!("{}: {}", driver.name, driver.state))
        .collect::<Vec<_>>()
        .join(", ");
    let service_running = selected_service_running;
    let service_state = selected_service
        .map(|service| service.state.clone())
        .unwrap_or_default();
    let service_start_mode = selected_service
        .map(|service| service.start_mode.clone())
        .unwrap_or_default();
    let service_command = selected_service
        .map(|service| service.path.clone())
        .unwrap_or_default();

    let active = read_active_state(storage);
    let (active_strategy, active_filter) = if running {
        if let Some(state) = active.as_ref().filter(|state| {
            active_kind
                .map(|kind| state.engine.eq_ignore_ascii_case(kind.id()))
                .unwrap_or(false)
        }) {
            (state.strategy_id.clone(), state.filter.clone())
        } else if active_kind == Some(selected_kind) {
            (config.strategy_id.clone(), config.filter.clone())
        } else {
            (String::new(), String::new())
        }
    } else {
        (String::new(), String::new())
    };

    let mut conflicts = Vec::new();
    if selected_engine.is_none() {
        conflicts.push(DpiConflict {
            id: "engine_missing".to_string(),
            detail: String::new(),
        });
    }
    if let Some(service) = selected_service {
        if !selected_service_owned {
            conflicts.push(DpiConflict {
                id: "service_foreign".to_string(),
                detail: service.path.clone(),
            });
        }
    }
    if !raw.bfe.is_empty()
        && !raw.bfe.eq_ignore_ascii_case("unknown")
        && !raw.bfe.eq_ignore_ascii_case("running")
    {
        conflicts.push(DpiConflict {
            id: "bfe_stopped".to_string(),
            detail: raw.bfe.clone(),
        });
    }
    for driver in &raw.drivers {
        if driver.name.eq_ignore_ascii_case("WinDivert14")
            || driver.name.eq_ignore_ascii_case("monkey")
        {
            conflicts.push(DpiConflict {
                id: "windivert_legacy".to_string(),
                detail: format!("{} ({})", driver.name, driver.state),
            });
        }
    }
    for service in &raw.services {
        if !service.state.eq_ignore_ascii_case("running") {
            continue;
        }
        if let Some(kind) = service_kind(service) {
            if kind != selected_kind {
                conflicts.push(DpiConflict {
                    id: "other_engine_service".to_string(),
                    detail: format!("{} (PID {})", service.name, service.pid),
                });
            }
        }
    }
    for process in &raw.processes {
        let Some(kind) = active_process_kind(process) else {
            conflicts.push(DpiConflict {
                id: "other_dpi".to_string(),
                detail: format!("{} (PID {})", process.name, process.pid),
            });
            continue;
        };
        if raw
            .services
            .iter()
            .any(|service| service.pid == process.pid && service.pid > 0)
        {
            continue;
        }
        let engine = match kind {
            EngineKind::Zapret2 => zapret.as_ref(),
            EngineKind::GoodbyeDpi => goodbye.as_ref(),
        };
        let exe_lower = engine
            .map(|engine| plain_text(&engine.exe).to_lowercase())
            .unwrap_or_default();
        if path_mismatch(&process.path, &exe_lower) {
            conflicts.push(DpiConflict {
                id: "foreign_process".to_string(),
                detail: process.path.clone(),
            });
        }
        if kind != selected_kind && active_kind.is_none() {
            conflicts.push(DpiConflict {
                id: "other_dpi".to_string(),
                detail: format!("{} (PID {})", process.name, process.pid),
            });
        }
    }

    let blocking = conflicts.iter().any(|conflict| {
        matches!(
            conflict.id.as_str(),
            "engine_missing"
                | "service_foreign"
                | "bfe_stopped"
                | "other_engine_service"
                | "other_dpi"
                | "foreign_process"
        )
    });
    let ready = !running && selected_engine.is_some() && driver_installed && !blocking;

    let selected_engine_status = engine_status(app, selected_kind);
    Ok(DpiStatus {
        engine_available: selected_engine.is_some(),
        engine_version: selected_engine_status.version,
        engine_dir: selected_engine
            .as_ref()
            .map(|engine| plain_text(&engine.dir))
            .unwrap_or_default(),
        engine_source: selected_engine_status.source,
        engine_license: selected_engine_status.license,
        engines: vec![
            engine_status(app, EngineKind::Zapret2),
            engine_status(app, EngineKind::GoodbyeDpi),
        ],
        is_admin: is_admin(),
        running,
        ready,
        mode,
        active_engine: active_kind
            .map(|kind| kind.id().to_string())
            .unwrap_or_default(),
        selected_engine: selected_kind.id().to_string(),
        selected_strategy: config.strategy_id.clone(),
        selected_filter: config.filter.clone(),
        service_name: selected_kind.service_name().to_string(),
        service_installed: selected_service.is_some(),
        service_owned: selected_service_owned,
        service_running,
        service_state,
        service_start_mode,
        service_command,
        process_running: active_process,
        process_id,
        driver_installed,
        driver_state,
        driver_name,
        autostart: selected_service
            .map(|service| service.start_mode.eq_ignore_ascii_case("auto"))
            .unwrap_or(false),
        active_strategy,
        active_filter,
        active_args,
        conflicts,
    })
}

fn path_mismatch(process_path: &str, exe_lower: &str) -> bool {
    !process_path.is_empty() && !exe_lower.is_empty() && process_path.to_lowercase() != exe_lower
}

pub fn lists(storage: &Storage) -> ApiResult<DpiLists> {
    ensure_list_files(storage)?;
    let hostlist = read_list(&hostlist_path(storage)?)?;
    let excludelist = read_list(&excludelist_path(storage)?)?;
    let effective = effective_domains(storage, false)?;
    Ok(DpiLists {
        hostlist,
        excludelist,
        effective_count: effective.len(),
        hostlist_path: plain_text(&hostlist_path(storage)?),
        excludelist_path: plain_text(&excludelist_path(storage)?),
        effective_path: plain_text(&effective_path(storage)?),
    })
}

pub fn save_lists(
    storage: &Storage,
    hostlist: Vec<String>,
    excludelist: Vec<String>,
) -> ApiResult<DpiLists> {
    let hosts = normalize_list(&hostlist)?;
    let excluded = normalize_list(&excludelist)?;
    write_list(&hostlist_path(storage)?, &hosts)?;
    write_list(&excludelist_path(storage)?, &excluded)?;
    match write_effective_blacklist(storage, false) {
        Ok(_) => {}
        Err(error) if error.code == "empty_blacklist" => {
            let stale_path = effective_path(storage)?;
            if stale_path.exists() {
                fs::remove_file(&stale_path)
                    .map_err(|remove_error| ApiError::io(remove_error.to_string()))?;
            }
        }
        Err(error) => return Err(error),
    }
    let _ = ensure_autohostlist(storage);
    let result = lists(storage)?;
    append_log(
        storage,
        "INFO",
        &format!(
            "Listeler kaydedildi: hostlist={} excludelist={} effective={}",
            hosts.len(),
            excluded.len(),
            result.effective_count
        ),
    );
    let entry = HistoryEntry::new(
        "op.xecdi_lists",
        "xecdi",
        format!(
            "XecDPI lists: hostlist={} excludelist={} effective={}",
            hosts.len(),
            excluded.len(),
            result.effective_count
        ),
        "safe",
    );
    storage.record(entry, None)?;
    Ok(result)
}

/// Seeds the hostlist with the bundled defaults when it has no effective
/// domains, then returns the refreshed lists. Exposed to the UI so the warning
/// card can offer one click instead of a Notepad detour.
pub fn seed_hostlist(storage: &Storage) -> ApiResult<DpiLists> {
    ensure_list_files(storage)?;
    let effective = effective_domains(storage, false)?;
    if effective.is_empty() {
        write_list(&hostlist_path(storage)?, &default_host_domains())?;
        match write_effective_blacklist(storage, false) {
            Ok(_) => {}
            Err(error) if error.code == "empty_blacklist" => {}
            Err(error) => return Err(error),
        }
        let _ = ensure_autohostlist(storage);
        append_log(
            storage,
            "INFO",
            &format!(
                "Varsayılan hostlist alan adları yazıldı: {}",
                DEFAULT_HOSTS.len()
            ),
        );
    }
    lists(storage)
}

pub fn save_config(storage: &Storage, config: DpiConfig) -> ApiResult<DpiConfig> {
    let config = normalize_config(config);
    if config.strategy_id == "custom" {
        validate_custom_args(&config.custom_args)?;
    }
    if config.kind() == EngineKind::Zapret2 {
        let _ = ensure_autohostlist(storage);
    }
    save_config_file(storage, &config)?;
    append_log(
        storage,
        "INFO",
        &format!(
            "Yapılandırma kaydedildi: engine={} strategy={} filter={} custom={}",
            config.engine,
            config.strategy_id,
            config.filter,
            config.custom_args.join(" ")
        ),
    );
    let entry = HistoryEntry::new(
        "op.xecdi_config",
        "xecdi",
        format!(
            "XecDPI config: engine={} strategy={} filter={}",
            config.engine, config.strategy_id, config.filter
        ),
        "safe",
    );
    storage.record(entry, None)?;
    Ok(config)
}

pub fn logs(storage: &Storage) -> ApiResult<DpiLogs> {
    Ok(DpiLogs {
        lines: tail_lines(&log_path(storage)?, 350),
        path: log_path(storage)?.to_string_lossy().to_string(),
        engine_lines: tail_lines(&engine_stderr_path(storage)?, 120)
            .into_iter()
            .chain(tail_lines(&engine_stdout_path(storage)?, 120))
            .collect(),
        engine_path: engine_stderr_path(storage)?.to_string_lossy().to_string(),
    })
}

pub fn clear_logs(storage: &Storage) -> ApiResult<()> {
    for path in [
        log_path(storage)?,
        engine_stdout_path(storage)?,
        engine_stderr_path(storage)?,
    ] {
        if path.exists() {
            fs::write(path, "").map_err(|error| ApiError::io(error.to_string()))?;
        }
    }
    append_log(
        storage,
        "INFO",
        "Günlükler kullanıcı tarafından temizlendi.",
    );
    Ok(())
}

fn history_result(
    storage: &Storage,
    started: Instant,
    operation: &str,
    description: String,
    risk: &str,
    output: String,
    rollback: Option<RollbackAction>,
) -> ApiResult<ToolResult> {
    let entry = HistoryEntry::new(operation, "xecdi", description, risk);
    storage.record(entry, rollback)?;
    Ok(ToolResult::ok(
        "XecDPI",
        output,
        started.elapsed().as_millis() as u64,
    ))
}

fn require_consent(consent: bool) -> ApiResult<()> {
    if consent {
        Ok(())
    } else {
        Err(ApiError::validation(
            "Bu işlem için açık kullanıcı onayı gerekiyor.",
        ))
    }
}

fn ensure_no_foreign_engine(status: &DpiStatus) -> ApiResult<()> {
    if status.conflicts.iter().any(|conflict| {
        matches!(
            conflict.id.as_str(),
            "other_dpi" | "foreign_process" | "other_engine_service"
        )
    }) {
        return Err(ApiError::new(
            "engine_conflict",
            "Başka bir DPI motoru veya servisi çalışıyor. Çakışmayı önlemek için önce diğer motoru kapatın.",
        ));
    }
    Ok(())
}

fn start_service_inner(
    engine: &Engine,
    storage: &Storage,
    args: &[String],
) -> ApiResult<(String, Option<u32>)> {
    let service = engine.kind.service_name();
    let bin_path = service_bin_path(engine, args);
    let driver = engine.kind.driver_service();
    let script = format!(
        r#"
$bin = {bin}
$serviceName = {service}
$existing = Get-Service -Name $serviceName -ErrorAction SilentlyContinue
if ($existing) {{
  $cim = Get-CimInstance Win32_Service -Filter "Name='$serviceName'"
  $changed = Invoke-CimMethod -InputObject $cim -MethodName Change -Arguments @{{ PathName = $bin }}
  if ($changed.ReturnValue -ne 0) {{ throw "$serviceName servis yapılandırması güncellenemedi: $($changed.ReturnValue)" }}
}} else {{
  New-Service -Name $serviceName -BinaryPathName $bin -DisplayName $serviceName -Description 'WinCore X XecDPI - native DPI circumvention service' -StartupType Manual | Out-Null
}}
Start-Service -Name $serviceName
for ($i = 0; $i -lt 30; $i++) {{
  Start-Sleep -Milliseconds 500
  $svc = Get-Service -Name $serviceName -ErrorAction SilentlyContinue
  if ($svc -and $svc.Status -eq 'Running') {{ break }}
}}
$svc = Get-Service -Name $serviceName -ErrorAction Stop
if ($svc.Status -ne 'Running') {{ throw "$serviceName servisi başlatılamadı." }}
for ($i = 0; $i -lt 16; $i++) {{
  $driverService = Get-Service -Name {driver} -ErrorAction SilentlyContinue
  if ($driverService -and $driverService.Status -eq 'Running') {{ break }}
  Start-Sleep -Milliseconds 400
}}
$driverService = Get-Service -Name {driver} -ErrorAction SilentlyContinue
if (-not $driverService -or $driverService.Status -ne 'Running') {{
  Stop-Service -Name $serviceName -Force -ErrorAction SilentlyContinue
  throw "$serviceName çalışıyor ancak {driver} sürücüsü etkinleşmedi. Motor/sürücü günlüklerini ve çakışmaları kontrol edin."
}}
$cim = Get-CimInstance Win32_Service -Filter "Name='$serviceName'"
[pscustomobject]@{{ pid=[int]$cim.ProcessId; mode='service' }} | ConvertTo-Json -Compress
"#,
        bin = quote_ps(&bin_path),
        service = quote_ps(service),
        driver = quote_ps(driver),
    );
    let output = run_script(&script, true, 120)?;
    let pid = extract_json(&output)
        .ok()
        .and_then(|json| serde_json::from_str::<Value>(&json).ok())
        .and_then(|value| value.get("pid").and_then(Value::as_u64))
        .map(|pid| pid as u32);
    append_log(
        storage,
        "INFO",
        &format!("{} servisi başlatıldı: {bin_path}", engine.kind.label()),
    );
    Ok((
        format!("{} servisi çalışıyor.\n{bin_path}", engine.kind.label()),
        pid,
    ))
}

fn stop_service_inner(service: &str) -> ApiResult<String> {
    let script = format!(
        r#"
$serviceName = {service}
$svc = Get-Service -Name $serviceName -ErrorAction SilentlyContinue
if ($svc -and $svc.Status -ne 'Stopped') {{
  & sc.exe stop $serviceName | Out-Null
  for ($i = 0; $i -lt 24; $i++) {{
    Start-Sleep -Milliseconds 500
    $svc = Get-Service -Name $serviceName -ErrorAction SilentlyContinue
    if (-not $svc -or $svc.Status -eq 'Stopped') {{ break }}
  }}
}}
"#,
        service = quote_ps(service),
    );
    run_script(&script, true, 60)?;
    Ok(format!("{service} servisi durduruldu."))
}

fn start_process_inner(
    engine: &Engine,
    storage: &Storage,
    args: &[String],
) -> ApiResult<(String, Option<u32>)> {
    let args_literal = args
        .iter()
        .map(|arg| ps_arg(arg))
        .collect::<Vec<_>>()
        .join(", ");
    let stdout = engine_stdout_path(storage)?;
    let stderr = engine_stderr_path(storage)?;
    let pid_file = pid_path(storage)?;
    let driver = engine.kind.driver_service();
    let script = format!(
        r#"
$argList = @({args})
$p = Start-Process -FilePath {exe} -ArgumentList $argList -WorkingDirectory {dir} -WindowStyle Hidden -PassThru -RedirectStandardOutput {stdout} -RedirectStandardError {stderr}
Start-Sleep -Milliseconds 900
for ($i = 0; $i -lt 24; $i++) {{
  if ($p.HasExited) {{ break }}
  $driverService = Get-Service -Name {driver} -ErrorAction SilentlyContinue
  if ($driverService -and $driverService.Status -eq 'Running') {{ break }}
  Start-Sleep -Milliseconds 400
}}
if ($p.HasExited) {{
  $engineOutput = Get-Content -Raw {stdout} -ErrorAction SilentlyContinue
  $engineError = Get-Content -Raw {stderr} -ErrorAction SilentlyContinue
  throw "{label} başlatılamadı: $engineOutput $engineError"
}}
$driverService = Get-Service -Name {driver} -ErrorAction SilentlyContinue
if (-not $driverService -or $driverService.Status -ne 'Running') {{
  $engineOutput = Get-Content -Raw {stdout} -ErrorAction SilentlyContinue
  $engineError = Get-Content -Raw {stderr} -ErrorAction SilentlyContinue
  Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
  throw "{label}/{driver} filtresi etkinleşmedi: $engineOutput $engineError"
}}
[IO.File]::WriteAllText({pid_file}, "$($p.Id)", [Text.UTF8Encoding]::new($false))
"pid=$($p.Id)"
"#,
        args = args_literal,
        exe = quote_ps(&plain_text(&engine.exe)),
        dir = quote_ps(&plain_text(&engine.dir)),
        stdout = quote_ps(&plain_text(&stdout)),
        stderr = quote_ps(&plain_text(&stderr)),
        pid_file = quote_ps(&plain_text(&pid_file)),
        driver = quote_ps(driver),
        label = engine.kind.label(),
    );
    let output = run_script(&script, true, 90)?;
    let pid = output
        .lines()
        .find_map(|line| line.trim().strip_prefix("pid="))
        .and_then(|value| value.trim().parse::<u32>().ok());
    append_log(
        storage,
        "INFO",
        &format!(
            "{} işlemi başlatıldı: {}",
            engine.kind.label(),
            args.join(" ")
        ),
    );
    Ok((
        format!(
            "{} bağımsız işlem olarak çalışıyor.\n{output}",
            engine.kind.label()
        ),
        pid,
    ))
}

fn stop_process_inner(engine: &Engine, storage: &Storage) -> ApiResult<String> {
    let pid_file = pid_path(storage)?;
    let script = format!(
        r#"
$target = {exe}
$savedPid = 0
if (Test-Path -LiteralPath {pid_file}) {{
  $savedPid = [int](Get-Content -LiteralPath {pid_file} -Raw)
}}
$stopped = @()
$procs = @(Get-CimInstance Win32_Process -Filter "Name='{name}'" -ErrorAction SilentlyContinue)
foreach ($proc in $procs) {{
  $pathMatch = $proc.ExecutablePath -and ([string]$proc.ExecutablePath).ToLowerInvariant() -eq $target.ToLowerInvariant()
  $pidMatch = [int]$proc.ProcessId -eq $savedPid
  if ($pathMatch -or $pidMatch) {{
    Stop-Process -Id $proc.ProcessId -Force -ErrorAction Stop
    $stopped += [int]$proc.ProcessId
  }}
}}
Remove-Item -LiteralPath {pid_file} -Force -ErrorAction SilentlyContinue
"stopped=$($stopped -join ',')"
"#,
        exe = quote_ps(&plain_text(&engine.exe)),
        pid_file = quote_ps(&plain_text(&pid_file)),
        name = engine.kind.process_name(),
    );
    let output = run_script(&script, true, 60)?;
    append_log(
        storage,
        "INFO",
        &format!("{} işlemi durduruldu.", engine.kind.label()),
    );
    Ok(format!(
        "{} işlemi durduruldu. {output}",
        engine.kind.label()
    ))
}

fn cleanup_conflicts(app: &AppHandle, target: EngineKind) -> ApiResult<String> {
    let other_kind = match target {
        EngineKind::Zapret2 => EngineKind::GoodbyeDpi,
        EngineKind::GoodbyeDpi => EngineKind::Zapret2,
    };
    let other_exe = find_engine(app, other_kind)
        .map(|engine| plain_text(&engine.exe))
        .unwrap_or_default();
    let non_target_driver = match target {
        EngineKind::Zapret2 => "WinDivert1.4",
        EngineKind::GoodbyeDpi => "WinDivert",
    };
    let script = format!(
        r#"
$names = @('goodbyedpi.exe','winws.exe','winws2.exe','spoofdpi.exe','green-tunnel.exe')
foreach ($name in $names) {{
  $procs = @(Get-CimInstance Win32_Process -Filter "Name='$name'" -ErrorAction SilentlyContinue)
  foreach ($proc in $procs) {{
    Stop-Process -Id $proc.ProcessId -Force -ErrorAction SilentlyContinue
  }}
}}
$otherName = {other_service}
$otherExe = {other_exe}
$other = Get-CimInstance Win32_Service -Filter "Name='$otherName'" -ErrorAction SilentlyContinue
if ($other -and $otherExe -and ([string]$other.PathName).ToLowerInvariant().Contains($otherExe.ToLowerInvariant())) {{
  if ($other.State -ne 'Stopped') {{
    & sc.exe stop $otherName | Out-Null
    Start-Sleep -Milliseconds 800
  }}
  & sc.exe delete $otherName | Out-Null
}}
$drivers = @('WinDivert14','monkey',{non_target_driver})
foreach ($name in $drivers) {{
  $driver = Get-Service -Name $name -ErrorAction SilentlyContinue
  if ($driver) {{
    if ($driver.Status -ne 'Stopped') {{
      & sc.exe stop $name | Out-Null
      Start-Sleep -Milliseconds 600
    }}
    & sc.exe delete $name | Out-Null
  }}
}}
"cleaned"
"#,
        other_service = quote_ps(other_kind.service_name()),
        other_exe = quote_ps(&other_exe),
        non_target_driver = quote_ps(non_target_driver),
    );
    run_script(&script, true, 90)
}

fn stop_active_inner(app: &AppHandle, storage: &Storage, current: &DpiStatus) -> ApiResult<String> {
    let Some(kind) = EngineKind::parse(&current.active_engine) else {
        return Ok("Çalışan XecDPI motoru yok.".to_string());
    };
    if current.mode == "service" {
        stop_service_inner(kind.service_name())
    } else {
        let engine = require_engine(app, kind)?;
        stop_process_inner(&engine, storage)
    }
}

fn start_with_config(
    app: &AppHandle,
    storage: &Storage,
    config: &DpiConfig,
) -> ApiResult<ToolResult> {
    let started = Instant::now();
    let kind = config.kind();
    let engine = require_engine(app, kind)?;
    let current = status(app, storage)?;
    if current.service_installed && !current.service_owned {
        return Err(ApiError::new(
            "service_conflict",
            format!(
                "{} servisi başka bir kuruluma ait. WinCore X bu servisi değiştirmez.",
                kind.label()
            ),
        )
        .with_detail(current.service_command));
    }
    if current.running {
        if current.active_engine == kind.id() {
            return Ok(ToolResult::ok(
                "XecDPI",
                format!("{} zaten çalışıyor.", kind.label()),
                started.elapsed().as_millis() as u64,
            ));
        }
        let _ = stop_active_inner(app, storage, &current)?;
        clear_active_state(storage);
    }
    cleanup_conflicts(app, kind)?;

    let args = build_args_for(storage, &engine, config)?;
    let service_mode = current.service_installed
        && current.service_owned
        && current
            .service_name
            .eq_ignore_ascii_case(kind.service_name());
    let (output, pid) = if service_mode {
        start_service_inner(&engine, storage, &args)?
    } else {
        start_process_inner(&engine, storage, &args)?
    };
    write_active_state(
        storage,
        kind,
        config,
        pid,
        if service_mode { "service" } else { "process" },
    )?;
    append_log(
        storage,
        "INFO",
        &format!(
            "{} başlatıldı: strategy={} filter={} args={}",
            kind.label(),
            config.strategy_id,
            config.filter,
            args.join(" ")
        ),
    );
    let rollback = service_mode.then_some(RollbackAction::DpiService {
        remove: false,
        start: false,
        bin_path: Some(current.service_command.clone()),
        display_name: Some(kind.service_name().to_string()),
    });
    history_result(
        storage,
        started,
        "op.xecdi_start",
        format!(
            "XecDPI started: {} ({})",
            kind.id(),
            if service_mode { "service" } else { "process" }
        ),
        "attention",
        output,
        rollback,
    )
}

pub fn start(app: &AppHandle, storage: &Storage, consent: bool) -> ApiResult<ToolResult> {
    require_consent(consent)?;
    let config = load_config(storage);
    start_with_config(app, storage, &config)
}

pub fn stop(app: &AppHandle, storage: &Storage, consent: bool) -> ApiResult<ToolResult> {
    require_consent(consent)?;
    let started = Instant::now();
    let current = status(app, storage)?;
    if !current.running {
        return Ok(ToolResult::ok(
            "XecDPI",
            "XecDPI zaten durdurulmuş.",
            started.elapsed().as_millis() as u64,
        ));
    }
    let kind = EngineKind::parse(&current.active_engine)
        .ok_or_else(|| ApiError::new("engine_unknown", "Çalışan motor kimliği belirlenemedi."))?;
    if current.mode == "service" && !current.service_owned {
        return Err(ApiError::new(
            "service_conflict",
            "Başka bir kuruluma ait XecDPI servisi WinCore X tarafından durdurulmaz.",
        ));
    }
    let output = stop_active_inner(app, storage, &current)?;
    clear_active_state(storage);
    append_log(storage, "INFO", &format!("{} durduruldu.", kind.label()));
    let rollback = (current.mode == "service").then_some(RollbackAction::DpiService {
        remove: false,
        start: true,
        bin_path: None,
        display_name: Some(kind.service_name().to_string()),
    });
    history_result(
        storage,
        started,
        "op.xecdi_stop",
        format!("XecDPI stopped: {} ({})", kind.id(), current.mode),
        "attention",
        output,
        rollback,
    )
}

pub fn restart(app: &AppHandle, storage: &Storage, consent: bool) -> ApiResult<ToolResult> {
    require_consent(consent)?;
    let started = Instant::now();
    let config = load_config(storage);
    let kind = config.kind();
    let current = status(app, storage)?;
    if current.service_installed && !current.service_owned {
        return Err(ApiError::new(
            "service_conflict",
            format!(
                "{} servisi başka bir kuruluma ait. WinCore X bu servisi değiştirmez.",
                kind.label()
            ),
        ));
    }
    if current.running {
        let _ = stop_active_inner(app, storage, &current)?;
        clear_active_state(storage);
    }
    cleanup_conflicts(app, kind)?;
    let engine = require_engine(app, kind)?;
    let args = build_args_for(storage, &engine, &config)?;
    let service_mode = current.service_installed && current.service_owned;
    let (output, pid) = if service_mode {
        start_service_inner(&engine, storage, &args)?
    } else {
        start_process_inner(&engine, storage, &args)?
    };
    write_active_state(
        storage,
        kind,
        &config,
        pid,
        if service_mode { "service" } else { "process" },
    )?;
    append_log(
        storage,
        "INFO",
        &format!("{} yeniden başlatıldı.", kind.label()),
    );
    history_result(
        storage,
        started,
        "op.xecdi_restart",
        format!("XecDPI restarted: {}", kind.id()),
        "attention",
        output,
        None,
    )
}

pub fn set_engine(
    app: &AppHandle,
    storage: &Storage,
    engine: &str,
    consent: bool,
) -> ApiResult<DpiStatus> {
    let kind = EngineKind::parse(engine)
        .ok_or_else(|| ApiError::validation("Bilinmeyen XecDPI motoru."))?;
    require_engine(app, kind)?;
    require_consent(consent)?;
    let started = Instant::now();
    let mut config = load_config(storage);
    let changed = config.kind() != kind;
    config.engine = kind.id().to_string();
    save_config_file(storage, &config)?;
    if changed {
        append_log(
            storage,
            "INFO",
            &format!("Motor seçimi değiştirildi: {}", kind.label()),
        );
        if status(app, storage)?.running {
            let _ = restart(app, storage, true)?;
        } else {
            let entry = HistoryEntry::new(
                "op.xecdi_engine",
                "xecdi",
                format!("XecDPI engine selected: {}", kind.id()),
                "safe",
            );
            storage.record(entry, None)?;
            let _ = started;
        }
    }
    status(app, storage)
}

pub fn install_service(app: &AppHandle, storage: &Storage, consent: bool) -> ApiResult<ToolResult> {
    require_consent(consent)?;
    let started = Instant::now();
    let config = load_config(storage);
    let kind = config.kind();
    let engine = require_engine(app, kind)?;
    let current = status(app, storage)?;
    if current.service_installed && !current.service_owned {
        return Err(ApiError::new(
            "service_conflict",
            format!(
                "{} servisi zaten başka bir motor yoluyla kurulu. Önce mevcut kurulumu kaldırın.",
                kind.label()
            ),
        )
        .with_detail(current.service_command));
    }
    let args = build_args_for(storage, &engine, &config)?;
    let bin_path = service_bin_path(&engine, &args);
    let service = kind.service_name();
    let existed = current.service_installed;
    let was_running = current.service_running;
    let previous_bin = current.service_command.clone();
    let script = format!(
        r#"
$bin = {bin}
$serviceName = {service}
$existing = Get-Service -Name $serviceName -ErrorAction SilentlyContinue
if ($existing) {{
  $cim = Get-CimInstance Win32_Service -Filter "Name='$serviceName'"
  $changed = Invoke-CimMethod -InputObject $cim -MethodName Change -Arguments @{{ PathName = $bin }}
  if ($changed.ReturnValue -ne 0) {{ throw "$serviceName servis yapılandırması güncellenemedi: $($changed.ReturnValue)" }}
}} else {{
  New-Service -Name $serviceName -BinaryPathName $bin -DisplayName $serviceName -Description 'WinCore X XecDPI - native DPI circumvention service' -StartupType Manual | Out-Null
}}
"#,
        bin = quote_ps(&bin_path),
        service = quote_ps(service),
    );
    run_script(&script, true, 90)?;
    append_log(
        storage,
        "INFO",
        &format!("Servis kuruldu/güncellendi: {bin_path}"),
    );
    history_result(
        storage,
        started,
        "op.xecdi_service_install",
        format!("XecDPI service installed: {service} {bin_path}"),
        "attention",
        format!(
            "{} servisi kuruldu. Başlat düğmesiyle çalıştırabilirsiniz.",
            kind.label()
        ),
        Some(if existed {
            RollbackAction::DpiService {
                remove: false,
                start: was_running,
                bin_path: Some(previous_bin),
                display_name: Some(service.to_string()),
            }
        } else {
            RollbackAction::DpiService {
                remove: true,
                start: false,
                bin_path: None,
                display_name: Some(service.to_string()),
            }
        }),
    )
}

pub fn remove_service(app: &AppHandle, storage: &Storage, consent: bool) -> ApiResult<ToolResult> {
    require_consent(consent)?;
    let started = Instant::now();
    let current = status(app, storage)?;
    if !current.service_installed {
        return Err(ApiError::new(
            "service_missing",
            "XecDPI servisi kurulu değil.",
        ));
    }
    if !current.service_owned {
        return Err(ApiError::new(
            "service_conflict",
            "Başka bir kuruluma ait XecDPI servisi WinCore X tarafından kaldırılmaz.",
        )
        .with_detail(current.service_command));
    }
    let previous_bin = current.service_command.clone();
    let service = current.service_name.clone();
    let script = format!(
        r#"
$serviceName = {service}
$svc = Get-Service -Name $serviceName -ErrorAction SilentlyContinue
if ($svc) {{
  if ($svc.Status -ne 'Stopped') {{
    & sc.exe stop $serviceName | Out-Null
    Start-Sleep -Seconds 2
  }}
  & sc.exe delete $serviceName | Out-Null
  if ($LASTEXITCODE -ne 0) {{ throw "$serviceName servisi kaldırılamadı." }}
}}
"#,
        service = quote_ps(&service),
    );
    run_script(&script, true, 90)?;
    clear_active_state(storage);
    append_log(storage, "INFO", "XecDPI servisi kaldırıldı.");
    history_result(
        storage,
        started,
        "op.xecdi_service_remove",
        format!("XecDPI service removed: {service}"),
        "attention",
        "XecDPI servisi kaldırıldı. Sürücü bir sonraki başlatmada otomatik yüklenebilir."
            .to_string(),
        Some(RollbackAction::DpiService {
            remove: false,
            start: current.service_running,
            bin_path: Some(previous_bin),
            display_name: Some(service),
        }),
    )
}

pub fn set_startup(
    app: &AppHandle,
    storage: &Storage,
    enabled: bool,
    consent: bool,
) -> ApiResult<ToolResult> {
    require_consent(consent)?;
    let started = Instant::now();
    let current = status(app, storage)?;
    if !current.service_installed || !current.service_owned {
        return Err(ApiError::new(
            "service_required",
            "Windows ile başlatma seçeneği için önce XecDPI servisini kurun.",
        ));
    }
    let service = current.service_name.clone();
    let startup_type = if enabled { "Automatic" } else { "Manual" };
    let expected_mode = if enabled { "Auto" } else { "Manual" };
    let script = format!(
        "Set-Service -Name {service} -StartupType {startup_type}\n$svc = Get-CimInstance Win32_Service -Filter \"Name='$service'\"\nif ($svc.StartMode -ne '{expected_mode}') {{ throw 'Servis başlangıç türü doğrulanamadı.' }}",
        service = quote_ps(&service),
    );
    run_script(&script, true, 60)?;
    let _ = app;
    append_log(
        storage,
        "INFO",
        &format!(
            "Windows başlangıcı: {}",
            if enabled { "auto" } else { "manual" }
        ),
    );
    history_result(
        storage,
        started,
        "op.xecdi_startup",
        format!(
            "XecDPI startup: {}",
            if enabled { "auto" } else { "demand" }
        ),
        "attention",
        format!(
            "Windows başlangıcında otomatik çalıştırma {}.",
            if enabled {
                "etkinleştirildi"
            } else {
                "kapatıldı"
            }
        ),
        None,
    )
}

fn driver_install_script(kind: EngineKind, exe: &Path, working_dir: &Path) -> String {
    match kind {
        EngineKind::GoodbyeDpi => format!(
            r#"
if (!(Test-Path -LiteralPath {exe})) {{
  throw "GoodbyeDPI yürütülebilir dosyası bulunamadı: {exe}"
}}
if (!(Test-Path -LiteralPath {dir})) {{
  throw "GoodbyeDPI çalışma dizini erişilebilir değil: {dir}"
}}

$out = [IO.Path]::GetTempFileName()
$err = [IO.Path]::GetTempFileName()
try {{
  $p = Start-Process -FilePath {exe} -WorkingDirectory {dir} -WindowStyle Hidden -PassThru -RedirectStandardOutput $out -RedirectStandardError $err -ErrorAction Stop
}} catch {{
  Remove-Item $out,$err -Force -ErrorAction SilentlyContinue
  throw "GoodbyeDPI işlemi başlatılamadı: $($_.Exception.Message)"
}}

if ($p.HasExited) {{
  $text = (Get-Content -Raw $out -ErrorAction SilentlyContinue) + "`n" + (Get-Content -Raw $err -ErrorAction SilentlyContinue)
  Remove-Item $out,$err -Force -ErrorAction SilentlyContinue
  throw "GoodbyeDPI işlemi başlatıldıktan sonra anında kapandı: $text"
}}

# Ayrım: işlem başlatıldı ≠ WinDivert1.4 sürücüsü hazır. Sürücünün
# gerçekten etkinleşmesini bekle; işlem başarıyla başlayıp sürücü
# etkinleşmezse bu, sürücü kurulumu veya çakışma sorunu olduğuna işaret eder.
$driverReady = $false
for ($i = 0; $i -lt 25; $i++) {{
  $drv = Get-Service -Name 'WinDivert1.4' -ErrorAction SilentlyContinue
  if ($drv -and $drv.Status -eq 'Running') {{ $driverReady = $true; break }}
  Start-Sleep -Milliseconds 400
}}

$text = (Get-Content -Raw $out -ErrorAction SilentlyContinue) + "`n" + (Get-Content -Raw $err -ErrorAction SilentlyContinue)

if (-not $driverReady) {{
  if (-not $p.HasExited) {{ Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }}
  Remove-Item $out,$err -Force -ErrorAction SilentlyContinue
  throw "WinDivert1.4 sürücüsü hazır olamadı: işlem başlatıldı ancak sürücü etkinleşmedi. Çakışma veya yönetici izni eksikliği olabilir. Detay: $text"
}}

if (-not $p.HasExited) {{ Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }}
Remove-Item $out,$err -Force -ErrorAction SilentlyContinue
$text
"#,
            exe = quote_ps(&plain_text(exe)),
            dir = quote_ps(&plain_text(working_dir)),
        ),
        EngineKind::Zapret2 => format!(
            r#"
if (!(Test-Path -LiteralPath {exe})) {{
  throw "Zapret2 yürütülebilir dosyası bulunamadı: {exe}"
}}
if (!(Test-Path -LiteralPath {dir})) {{
  throw "Zapret2 çalışma dizini erişilebilir değil: {dir}"
}}
$luaCheck = [IO.Path]::Combine({dir}, 'lua')
if (!(Test-Path -LiteralPath $luaCheck)) {{
  throw "Zapret2 lua dizini bulunamadı: $luaCheck"
}}
foreach ($luaFile in @('zapret-lib.lua', 'zapret-antidpi.lua')) {{
  $lp = [IO.Path]::Combine($luaCheck, $luaFile)
  if (!(Test-Path -LiteralPath $lp)) {{
    throw "Zapret2 Lua dosyası bulunamadı: $lp"
  }}
}}

$out = [IO.Path]::GetTempFileName()
$err = [IO.Path]::GetTempFileName()
$dir = {dir}
if ($dir.StartsWith('\\?\UNC\')) {{
  $dir = '\\' + $dir.Substring(8)
}} elseif ($dir.StartsWith('\\?\')) {{
  $dir = $dir.Substring(4)
}}
$lua = [IO.Path]::Combine($dir, 'lua')
$argList = @(
  '--wf-tcp-out=80',
  ('--lua-init=@' + [IO.Path]::Combine($lua, 'zapret-lib.lua')),
  ('--lua-init=@' + [IO.Path]::Combine($lua, 'zapret-antidpi.lua')),
  '--payload=tls_client_hello',
  '--lua-desync=multidisorder:pos=2'
)
$argList = @($argList | ForEach-Object {{ if ($_.Contains(' ')) {{ '"' + $_ + '"' }} else {{ $_ }} }})

try {{
  $p = Start-Process -FilePath {exe} -ArgumentList $argList -WorkingDirectory $dir -WindowStyle Hidden -PassThru -RedirectStandardOutput $out -RedirectStandardError $err -ErrorAction Stop
}} catch {{
  Remove-Item $out,$err -Force -ErrorAction SilentlyContinue
  throw "Zapret2 işlemi başlatılamadı: $($_.Exception.Message)"
}}

if ($p.HasExited) {{
  $text = (Get-Content -Raw $out -ErrorAction SilentlyContinue) + "`n" + (Get-Content -Raw $err -ErrorAction SilentlyContinue)
  Remove-Item $out,$err -Force -ErrorAction SilentlyContinue
  throw "Zapret2 işlemi başlatıldıktan sonra anında kapandı: $text"
}}

# Gereksiz 900 ms sabit bekleme kaldırıldı: WinDivert durumunu
# işlem başlatıldıktan hemen sonra kontrol etmeye başla.
$driverReady = $false
for ($i = 0; $i -lt 25; $i++) {{
  if ($p.HasExited) {{ break }}
  $probe = Get-Service -Name 'WinDivert' -ErrorAction SilentlyContinue
  if ($probe -and $probe.Status -eq 'Running') {{ $driverReady = $true; break }}
  Start-Sleep -Milliseconds 400
}}

$text = (Get-Content -Raw $out -ErrorAction SilentlyContinue) + "`n" + (Get-Content -Raw $err -ErrorAction SilentlyContinue)

if (-not $driverReady) {{
  if (-not $p.HasExited) {{ Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }}
  Remove-Item $out,$err -Force -ErrorAction SilentlyContinue
  throw "WinDivert sürücüsü hazır olamadı: işlem başlatıldı ancak sürücü etkinleşmedi. Çakışma, yönetici izni eksikliği veya eksik Lua dosyası olabilir. Detay: $text"
}}

if (-not $p.HasExited) {{ Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }}
Remove-Item $out,$err -Force -ErrorAction SilentlyContinue
$text
"#,
            exe = quote_ps(&plain_text(&exe)),
            dir = quote_ps(&plain_text(&working_dir)),
        ),
    }
}

fn driver_remove_script() -> &'static str {
    r#"
foreach ($name in @('WinDivert','WinDivert1.4','WinDivert14','monkey')) {
  $drv = Get-Service -Name $name -ErrorAction SilentlyContinue
  if ($drv) {
    if ($drv.Status -ne 'Stopped') {
      & sc.exe stop $name | Out-Null
      Start-Sleep -Milliseconds 600
    }
    & sc.exe delete $name | Out-Null
  }
}
"#
}

pub fn install_driver(app: &AppHandle, storage: &Storage, consent: bool) -> ApiResult<ToolResult> {
    require_consent(consent)?;
    let started = Instant::now();
    let config = load_config(storage);
    let kind = config.kind();
    let engine = require_engine(app, kind)?;

    // Pre-flight: motor dosyalarının varlığını ve erişilebilirliğini Rust tarafında doğrula.
    // Bu, PowerShell'e gitmeden önce erken hata bildirimi sağlar ve kullanıcıya
    // eksik dosya / çalışma dizini sorunlarını açıkça iletir.
    verify_engine_layout(&engine)?;

    let current = status(app, storage)?;
    if current.service_installed && !current.service_owned {
        return Err(ApiError::new(
            "service_conflict",
            "Başka bir XecDPI kurulumu varken paylaşılan WinDivert sürücüsü değiştirilmez.",
        ));
    }
    if current.running {
        return Err(ApiError::new(
            "engine_running",
            "Sürücüyü yeniden kurmadan önce XecDPI'yi durdurun.",
        ));
    }
    let output = run_script(
        &driver_install_script(kind, &engine.exe, &engine.dir),
        true,
        90,
    )?;
    append_log(
        storage,
        "INFO",
        &format!("{} sürücüsü yüklendi/doğrulandı.", kind.label()),
    );
    history_result(
        storage,
        started,
        "op.xecdi_driver_install",
        format!("XecDPI {} driver installed", kind.id()),
        "attention",
        format!(
            "{} için WinDivert sürücüsü yüklendi.\n{output}",
            kind.label()
        ),
        Some(RollbackAction::DpiDriver {
            remove: true,
            exe_path: None,
        }),
    )
}

pub fn remove_driver(app: &AppHandle, storage: &Storage, consent: bool) -> ApiResult<ToolResult> {
    require_consent(consent)?;
    let started = Instant::now();
    let config = load_config(storage);
    let kind = config.kind();
    let engine = require_engine(app, kind)?;
    let current = status(app, storage)?;
    if current.service_installed && !current.service_owned {
        return Err(ApiError::new(
            "service_conflict",
            "Başka bir XecDPI kurulumu varken paylaşılan WinDivert sürücüsü kaldırılmaz.",
        ));
    }
    if current.running {
        return Err(ApiError::new(
            "engine_running",
            "WinDivert sürücüsünü kaldırmadan önce XecDPI'yi durdurun.",
        ));
    }
    run_script(driver_remove_script(), true, 60)?;
    append_log(storage, "WARN", "WinDivert sürücüleri kaldırıldı.");
    history_result(
        storage,
        started,
        "op.xecdi_driver_remove",
        format!("XecDPI {} driver removed", kind.id()),
        "attention",
        "WinDivert sürücüsü kaldırıldı. Sonraki XecDPI başlatmasında otomatik yeniden yüklenir."
            .to_string(),
        Some(RollbackAction::DpiDriver {
            remove: false,
            exe_path: Some(plain_text(&engine.exe)),
        }),
    )
}

pub fn cleanup(app: &AppHandle, storage: &Storage, consent: bool) -> ApiResult<ToolResult> {
    require_consent(consent)?;
    let started = Instant::now();
    let current = status(app, storage)?;
    if current.running {
        let kind = EngineKind::parse(&current.active_engine).ok_or_else(|| {
            ApiError::new("engine_unknown", "Çalışan motor kimliği belirlenemedi.")
        })?;
        if current.mode == "service" && !current.service_owned {
            return Err(ApiError::new(
                "service_conflict",
                "Başka bir kuruluma ait XecDPI servisi WinCore X tarafından temizlenmez.",
            ));
        }
        stop_active_inner(app, storage, &current)?;
        let _ = kind;
    }
    let zapret_exe = find_engine(app, EngineKind::Zapret2)
        .map(|engine| plain_text(&engine.exe))
        .unwrap_or_default();
    let goodbye_exe = find_engine(app, EngineKind::GoodbyeDpi)
        .map(|engine| plain_text(&engine.exe))
        .unwrap_or_default();
    let script = format!(
        r#"
$names = @('goodbyedpi.exe','winws.exe','winws2.exe','spoofdpi.exe','green-tunnel.exe')
foreach ($name in $names) {{
  $procs = @(Get-CimInstance Win32_Process -Filter "Name='$name'" -ErrorAction SilentlyContinue)
  foreach ($proc in $procs) {{
    Stop-Process -Id $proc.ProcessId -Force -ErrorAction SilentlyContinue
  }}
}}
$owned = @(
  @{{ Name='GoodbyeDPI'; Exe={goodbye_exe} }},
  @{{ Name='WinCoreXZapret'; Exe={zapret_exe} }}
)
foreach ($item in $owned) {{
  $svc = Get-CimInstance Win32_Service -Filter "Name='$($item.Name)'" -ErrorAction SilentlyContinue
  if ($svc -and $item.Exe -and ([string]$svc.PathName).ToLowerInvariant().Contains($item.Exe.ToLowerInvariant())) {{
    if ($svc.State -ne 'Stopped') {{
      & sc.exe stop $item.Name | Out-Null
      Start-Sleep -Milliseconds 800
    }}
    & sc.exe delete $item.Name | Out-Null
  }}
}}
foreach ($name in @('WinDivert','WinDivert1.4','WinDivert14','monkey')) {{
  $drv = Get-Service -Name $name -ErrorAction SilentlyContinue
  if ($drv) {{
    if ($drv.Status -ne 'Stopped') {{
      & sc.exe stop $name | Out-Null
      Start-Sleep -Milliseconds 600
    }}
    & sc.exe delete $name | Out-Null
  }}
}}
"cleaned"
"#,
        goodbye_exe = quote_ps(&goodbye_exe),
        zapret_exe = quote_ps(&zapret_exe),
    );
    let output = run_script(&script, true, 120)?;
    clear_active_state(storage);
    append_log(
        storage,
        "WARN",
        "XecDPI servis ve kalıntı temizliği çalıştırıldı.",
    );
    history_result(
        storage,
        started,
        "op.xecdi_cleanup",
        "XecDPI service and residue cleanup".to_string(),
        "attention",
        format!("Servisler, DPI işlemleri ve WinDivert kalıntıları temizlendi.\n{output}"),
        None,
    )
}

fn target_url(target: &str) -> ApiResult<(&'static str, &'static str)> {
    match target {
        "general" => Ok(("general", "https://www.google.com/generate_204")),
        "discord" => Ok(("discord", "https://discord.com/api/v10/gateway")),
        "roblox" => Ok(("roblox", "https://www.roblox.com/")),
        _ => Err(ApiError::validation("Bilinmeyen bağlantı test hedefi.")),
    }
}

pub fn check_connectivity(storage: &Storage) -> ApiResult<Vec<DpiCheck>> {
    let script = r#"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$targets = @(
  @{ id='general'; url='https://www.google.com/generate_204' },
  @{ id='discord'; url='https://discord.com/api/v10/gateway' },
  @{ id='roblox'; url='https://www.roblox.com/' }
)
$results = @()
foreach ($target in $targets) {
  $watch = [Diagnostics.Stopwatch]::StartNew()
  $ok = $false
  $status = 'unreachable'
  $detail = ''
  try {
    $response = Invoke-WebRequest -Uri $target.url -UseBasicParsing -TimeoutSec 10 -MaximumRedirection 3
    $code = [int]$response.StatusCode
    $ok = $code -ge 200 -and $code -lt 500
    $status = "HTTP $code"
  } catch {
    $response = $_.Exception.Response
    if ($response) {
      $code = [int]$response.StatusCode
      $ok = $code -gt 0 -and $code -lt 500
      $status = "HTTP $code"
    }
    $detail = $_.Exception.Message
  }
  $watch.Stop()
  $results += [pscustomobject]@{
    id=[string]$target.id
    url=[string]$target.url
    ok=[bool]$ok
    status=[string]$status
    latency_ms=[int64]$watch.ElapsedMilliseconds
    detail=[string]$detail
  }
}
@($results) | ConvertTo-Json -Compress
"#;
    let output = run_script(script, false, 60)?;
    let json = extract_json(&output)?;
    let results = serde_json::from_str::<Vec<DpiCheck>>(&json).map_err(|error| {
        ApiError::new("parse_error", "Bağlantı testi sonucu okunamadı.")
            .with_detail(error.to_string())
    })?;
    append_log(
        storage,
        "INFO",
        &format!(
            "Bağlantı testleri: {}",
            results
                .iter()
                .map(|item| format!("{}={}({})", item.id, item.status, item.latency_ms))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    );
    let entry = HistoryEntry::new(
        "op.xecdi_connectivity",
        "xecdi",
        "XecDPI connectivity checks".to_string(),
        "safe",
    );
    storage.record(entry, None)?;
    Ok(results)
}

pub fn blockcheck(
    app: &AppHandle,
    storage: &Storage,
    target: &str,
    consent: bool,
) -> ApiResult<Vec<DpiCheck>> {
    require_consent(consent)?;
    let current = status(app, storage)?;
    ensure_no_foreign_engine(&current)?;
    if current.running {
        return Err(ApiError::new(
            "engine_running",
            "Blockcheck sırasında yalnızca bir motor çalışabilir. Önce XecDPI'yi durdurun.",
        ));
    }
    let config = load_config(storage);
    let kind = config.kind();
    let engine = require_engine(app, kind)?;
    let (_, url) = target_url(target)?;
    let candidates = ["iss", "discord", "automatic"]
        .into_iter()
        .map(|id| {
            let mut test_config = config.clone();
            test_config.strategy_id = id.to_string();
            let args = build_args_for(storage, &engine, &test_config)?;
            Ok((id, args))
        })
        .collect::<ApiResult<Vec<_>>>()?;
    let candidate_lines = candidates
        .iter()
        .map(|(id, args)| {
            let args = args
                .iter()
                .map(|arg| ps_arg(arg))
                .collect::<Vec<_>>()
                .join(", ");
            format!("@{{ id={}; args=@({args}) }}", quote_ps(id))
        })
        .collect::<Vec<_>>()
        .join(",\n  ");
    let driver = kind.driver_service();
    let script = format!(
        r#"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$candidates = @(
  {candidates}
)
$results = @()
foreach ($candidate in $candidates) {{
  $proc = $null
  $watch = [Diagnostics.Stopwatch]::StartNew()
  $ok = $false
  $status = 'unreachable'
  $detail = ''
  $outLog = [IO.Path]::GetTempFileName()
  $errLog = [IO.Path]::GetTempFileName()
  try {{
    $proc = Start-Process -FilePath {exe} -ArgumentList $candidate.args -WorkingDirectory {dir} -WindowStyle Hidden -PassThru -RedirectStandardOutput $outLog -RedirectStandardError $errLog
    Start-Sleep -Seconds 3
    if ($proc.HasExited) {{ throw "{label} çıkış kodu: $($proc.ExitCode)" }}
    $driver = Get-Service -Name {driver} -ErrorAction SilentlyContinue
    if (-not $driver -or $driver.Status -ne 'Running') {{
      $engineOutput = Get-Content -Raw $outLog -ErrorAction SilentlyContinue
      $engineError = Get-Content -Raw $errLog -ErrorAction SilentlyContinue
      throw "Motor/{driver} filtresi etkinleşmedi: $engineOutput $engineError"
    }}
    try {{
      $response = Invoke-WebRequest -Uri {url} -UseBasicParsing -TimeoutSec 8 -MaximumRedirection 3
      $code = [int]$response.StatusCode
      $ok = $code -ge 200 -and $code -lt 500
      $status = "HTTP $code"
    }} catch {{
      $response = $_.Exception.Response
      if ($response) {{
        $code = [int]$response.StatusCode
        $ok = $code -gt 0 -and $code -lt 500
        $status = "HTTP $code"
      }}
      $detail = $_.Exception.Message
    }}
  }} catch {{
    $detail = $_.Exception.Message
  }} finally {{
    if ($proc -and -not $proc.HasExited) {{
      Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
      $proc.WaitForExit(3000) | Out-Null
    }}
    Remove-Item $outLog,$errLog -Force -ErrorAction SilentlyContinue
  }}
  $watch.Stop()
  $results += [pscustomobject]@{{
    id=[string]$candidate.id
    url={url}
    ok=[bool]$ok
    status=[string]$status
    latency_ms=[int64]$watch.ElapsedMilliseconds
    detail=[string]$detail
  }}
  Start-Sleep -Milliseconds 900
}}
@($results) | ConvertTo-Json -Compress
"#,
        candidates = candidate_lines,
        exe = quote_ps(&plain_text(&engine.exe)),
        dir = quote_ps(&plain_text(&engine.dir)),
        driver = quote_ps(driver),
        label = kind.label(),
        url = quote_ps(url),
    );
    let output = run_script(&script, true, 240)?;
    let json = extract_json(&output)?;
    let results = serde_json::from_str::<Vec<DpiCheck>>(&json).map_err(|error| {
        ApiError::new("parse_error", "Blockcheck sonucu okunamadı.").with_detail(error.to_string())
    })?;
    append_log(
        storage,
        "INFO",
        &format!(
            "Blockcheck tamamlandı: {}",
            results
                .iter()
                .map(|item| format!("{}={}", item.id, item.status))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    );
    let entry = HistoryEntry::new(
        "op.xecdi_blockcheck",
        "xecdi",
        format!("XecDPI blockcheck: {} {target}", kind.id()),
        "attention",
    );
    storage.record(entry, None)?;
    Ok(results)
}

pub fn restore_service(
    remove: bool,
    start: bool,
    bin_path: Option<&str>,
    display_name: Option<&str>,
) -> ApiResult<String> {
    let service = display_name
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(GOODBYEDPI_SERVICE);
    let script = if remove {
        format!(
            r#"
$serviceName = {service}
$svc = Get-Service -Name $serviceName -ErrorAction SilentlyContinue
if ($svc) {{
  if ($svc.Status -ne 'Stopped') {{ & sc.exe stop $serviceName | Out-Null; Start-Sleep -Seconds 1 }}
  & sc.exe delete $serviceName | Out-Null
}}
"#,
            service = quote_ps(service),
        )
    } else {
        let create = if let Some(bin) = bin_path.filter(|value| !value.trim().is_empty()) {
            format!(
                r#"
$bin = {bin}
$serviceName = {service}
$svc = Get-Service -Name $serviceName -ErrorAction SilentlyContinue
if ($svc -and $svc.Status -ne 'Stopped') {{
  Stop-Service -Name $serviceName -Force -ErrorAction SilentlyContinue
  Start-Sleep -Milliseconds 800
}}
if (-not $svc) {{
  New-Service -Name $serviceName -BinaryPathName $bin -DisplayName $serviceName -StartupType Manual | Out-Null
}} else {{
  $cim = Get-CimInstance Win32_Service -Filter "Name='$serviceName'"
  $changed = Invoke-CimMethod -InputObject $cim -MethodName Change -Arguments @{{ PathName = $bin }}
  if ($changed.ReturnValue -ne 0) {{ throw "$serviceName servis yapılandırması geri yüklenemedi: $($changed.ReturnValue)" }}
}}
"#,
                bin = quote_ps(bin),
                service = quote_ps(service),
            )
        } else {
            String::new()
        };
        let action = if start {
            format!(
                "& sc.exe start {service} | Out-Null\n",
                service = quote_ps(service)
            )
        } else {
            format!(
                "$svc = Get-Service -Name {service} -ErrorAction SilentlyContinue\nif ($svc -and $svc.Status -ne 'Stopped') {{ & sc.exe stop {service} | Out-Null }}\n",
                service = quote_ps(service),
            )
        };
        format!("{create}{action}")
    };
    run_script(&script, true, 90)
}

pub fn restore_driver(remove: bool, exe_path: Option<&str>) -> ApiResult<String> {
    if remove {
        run_script(driver_remove_script(), true, 60)
    } else {
        let exe = exe_path.ok_or_else(|| {
            ApiError::new(
                "invalid_backup",
                "Sürücüyü geri yüklemek için motor yolu bulunamadı.",
            )
        })?;
        let path = PathBuf::from(exe);
        if !path.is_file() {
            return Err(ApiError::new(
                "invalid_backup",
                "XecDPI motoru bulunamadı; sürücü geri yüklenemedi.",
            ));
        }
        let kind = if path
            .file_name()
            .and_then(|name| name.to_str())
            .map(|name| name.eq_ignore_ascii_case("winws2.exe"))
            .unwrap_or(false)
        {
            EngineKind::Zapret2
        } else {
            EngineKind::GoodbyeDpi
        };
        let working = path.parent().unwrap_or_else(|| Path::new("."));
        run_script(&driver_install_script(kind, &path, working), true, 90)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_storage() -> Storage {
        let path = std::env::temp_dir().join(format!("wincorex-dpi-test-{}", uuid::Uuid::new_v4()));
        Storage::test_instance(path).unwrap()
    }

    fn goodbye_engine(dir: PathBuf) -> Engine {
        Engine {
            kind: EngineKind::GoodbyeDpi,
            exe: dir.join("goodbyedpi.exe"),
            dir,
            version: "test".to_string(),
            source: String::new(),
            license: String::new(),
        }
    }

    /// Engine directory with the files `verify_engine_layout` requires, so tests
    /// that build real arguments are not rejected by the pre-flight check.
    fn goodbye_engine_with_layout() -> Engine {
        let dir = std::env::temp_dir().join(format!(
            "wincorex-dpi-engine-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("goodbyedpi.exe"), b"stub").unwrap();
        goodbye_engine(dir)
    }

    /// Zapret2 engine directory including `lua/zapret-*.lua`.
    fn zapret_engine_with_layout(prefix: &str) -> Engine {
        let dir = std::env::temp_dir().join(format!(
            "wincorex-dpi-zapret-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(dir.join("lua")).unwrap();
        fs::write(dir.join("winws2.exe"), b"stub").unwrap();
        for lua in ["zapret-lib.lua", "zapret-antidpi.lua", "zapret-auto.lua"] {
            fs::write(dir.join("lua").join(lua), b"-- stub").unwrap();
        }
        let dir = PathBuf::from(format!("{prefix}{}", dir.display()));
        Engine {
            kind: EngineKind::Zapret2,
            exe: dir.join("winws2.exe"),
            dir,
            version: "test".to_string(),
            source: String::new(),
            license: String::new(),
        }
    }

    #[test]
    fn dpi_lists_seed_default_hosts_on_first_run() {
        let storage = test_storage();
        let paths = lists(&storage).unwrap();
        assert!(Path::new(&paths.hostlist_path).is_file());
        assert!(Path::new(&paths.excludelist_path).is_file());
        let hosts = read_list(Path::new(&paths.hostlist_path)).unwrap();
        assert!(hosts.contains(&"discord.com".to_string()));
        assert!(hosts.contains(&"roblox.com".to_string()));
        assert!(hosts.contains(&"rbxcdn.com".to_string()));
        assert_eq!(paths.effective_count, hosts.len());
        assert!(read_list(Path::new(&paths.excludelist_path))
            .unwrap()
            .is_empty());
    }

    #[test]
    fn seed_hostlist_restores_defaults_after_the_list_is_emptied() {
        let storage = test_storage();
        save_lists(&storage, Vec::new(), Vec::new()).unwrap();
        assert_eq!(lists(&storage).unwrap().effective_count, 0);

        let seeded = seed_hostlist(&storage).unwrap();
        assert_eq!(seeded.effective_count, DEFAULT_HOSTS.len());
        assert!(seeded.hostlist.contains(&"discord.gg".to_string()));
        // The effective blacklist GoodbyeDPI consumes is written too.
        assert!(Path::new(&seeded.effective_path).is_file());
    }

    #[test]
    fn plain_path_strips_verbatim_prefixes() {
        assert_eq!(
            plain_text(Path::new(r"\\?\C:\Program Files\WinCore X\xecdi\zapret")),
            r"C:\Program Files\WinCore X\xecdi\zapret"
        );
        assert_eq!(
            plain_text(Path::new(r"\\?\UNC\server\share\xecdi")),
            r"\\server\share\xecdi"
        );
        // A plain path is returned untouched.
        assert_eq!(
            plain_text(Path::new(r"C:\Users\Test\xecdi")),
            r"C:\Users\Test\xecdi"
        );
    }

    #[test]
    fn zapret_arguments_never_carry_the_verbatim_prefix() {
        let storage = test_storage();
        let engine = zapret_engine_with_layout(r"\\?\");
        let config = DpiConfig {
            engine: "zapret2".to_string(),
            strategy_id: "iss".to_string(),
            filter: "hostlist".to_string(),
            custom_args: Vec::new(),
            use_blacklist: true,
        };
        let args = build_args_for(&storage, &engine, &config).unwrap();
        assert!(args
            .iter()
            .any(|arg| arg.starts_with("--lua-init=@") && arg.ends_with("zapret-lib.lua")));
        assert!(
            !args.iter().any(|arg| arg.contains(r"\\?\")),
            "verbatim prefix leaked into engine arguments: {args:?}"
        );
    }

    #[test]
    fn zapret_preflight_reports_a_missing_lua_library() {
        let dir = std::env::temp_dir().join(format!(
            "wincorex-dpi-zapret-broken-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(dir.join("lua")).unwrap();
        fs::write(dir.join("winws2.exe"), b"stub").unwrap();
        fs::write(dir.join("lua").join("zapret-antidpi.lua"), b"-- stub").unwrap();
        let engine = Engine {
            kind: EngineKind::Zapret2,
            exe: dir.join("winws2.exe"),
            dir,
            version: "test".to_string(),
            source: String::new(),
            license: String::new(),
        };
        let error = verify_engine_layout(&engine).unwrap_err();
        assert_eq!(error.code, "zapret_lua_missing");
        assert!(error.message.contains("zapret-lib.lua"));
        assert!(error.message.contains("xecdi/zapret/lua"));
    }

    #[test]
    fn goodbye_hostlist_mode_rejects_an_empty_effective_list_with_path_detail() {
        let storage = test_storage();
        let lists = lists(&storage).unwrap();
        // Seeding is a UI action; an explicitly emptied list still fails closed.
        write_list(&hostlist_path(&storage).unwrap(), &[]).unwrap();
        let config = DpiConfig {
            engine: "goodbyedpi".to_string(),
            strategy_id: "automatic".to_string(),
            filter: "hostlist".to_string(),
            custom_args: Vec::new(),
            use_blacklist: true,
        };
        let error = build_args_for(&storage, &goodbye_engine_with_layout(), &config).unwrap_err();
        assert_eq!(error.code, "empty_blacklist");
        assert!(error.message.contains("en az bir geçerli alan adı"));
        assert!(error.detail.unwrap().contains(&lists.hostlist_path));
    }

    #[test]
    fn goodbye_hostlist_mode_builds_arguments_for_a_valid_list() {
        let storage = test_storage();
        save_lists(
            &storage,
            vec!["example.com".to_string(), "sub.example.org".to_string()],
            Vec::new(),
        )
        .unwrap();
        let config = DpiConfig {
            engine: "goodbyedpi".to_string(),
            strategy_id: "automatic".to_string(),
            filter: "hostlist".to_string(),
            custom_args: Vec::new(),
            use_blacklist: true,
        };
        let args =
            build_args_for(&storage, &goodbye_engine_with_layout(), &config).unwrap();
        let blacklist_index = args.iter().position(|arg| arg == "--blacklist").unwrap();
        let effective = PathBuf::from(&args[blacklist_index + 1]);
        assert!(effective.is_file());
        assert_eq!(
            read_list(&effective).unwrap(),
            vec!["example.com", "sub.example.org"]
        );
    }

    #[test]
    fn saving_an_empty_list_removes_a_stale_effective_blacklist() {
        let storage = test_storage();
        save_lists(&storage, vec!["example.com".to_string()], Vec::new()).unwrap();
        let effective = effective_path(&storage).unwrap();
        assert!(effective.is_file());
        save_lists(&storage, Vec::new(), Vec::new()).unwrap();
        assert!(!effective.exists());
    }

    #[test]
    fn goodbye_all_filter_does_not_require_a_hostlist() {
        let storage = test_storage();
        let config = DpiConfig {
            engine: "goodbyedpi".to_string(),
            strategy_id: "automatic".to_string(),
            filter: "all".to_string(),
            custom_args: Vec::new(),
            use_blacklist: false,
        };
        let args =
            build_args_for(&storage, &goodbye_engine_with_layout(), &config).unwrap();
        assert!(!args.iter().any(|arg| arg == "--blacklist"));
    }

    #[test]
    fn invalid_hostlist_file_is_reported_with_path_and_line() {
        let storage = test_storage();
        let path = hostlist_path(&storage).unwrap();
        fs::write(&path, "valid.example\nbad domain\n").unwrap();
        let error = lists(&storage).unwrap_err();
        assert_eq!(error.code, "invalid_input");
        assert!(error.message.contains(&path.display().to_string()));
        assert!(error.message.contains("2. satır"));
    }

    #[test]
    fn domains_are_normalized_for_dpi_lists() {
        assert_eq!(
            normalize_domain(" HTTPS://*.Discord.com:443/gateway "),
            Some("discord.com".to_string())
        );
        assert_eq!(
            normalize_domain("www.roblox.com"),
            Some("www.roblox.com".to_string())
        );
        assert_eq!(normalize_domain("bad domain.example"), None);
        assert_eq!(normalize_domain("https://"), None);
    }

    #[test]
    fn custom_arguments_reject_shell_and_list_injection() {
        assert!(validate_custom_args(&["--lua-desync=multidisorder:pos=2".to_string()]).is_ok());
        assert!(validate_custom_args(&["-9;whoami".to_string()]).is_err());
        assert!(validate_custom_args(&["--blacklist".to_string()]).is_err());
        assert!(validate_custom_args(&["\"-9".to_string()]).is_err());
    }

    #[test]
    fn config_normalization_migrates_legacy_goodbyedpi_settings() {
        let config = normalize_config(DpiConfig {
            engine: String::new(),
            strategy_id: "default".to_string(),
            filter: String::new(),
            custom_args: Vec::new(),
            use_blacklist: true,
        });
        assert_eq!(config.engine, "goodbyedpi");
        assert_eq!(config.strategy_id, "iss");
        assert_eq!(config.filter, "hostlist");
        assert!(config.use_blacklist);
    }

    #[test]
    fn engine_ids_round_trip_and_default_is_zapret2() {
        assert_eq!(EngineKind::parse("Zapret2"), Some(EngineKind::Zapret2));
        assert_eq!(EngineKind::parse("winws2"), Some(EngineKind::Zapret2));
        assert_eq!(
            EngineKind::parse("GoodbyeDPI"),
            Some(EngineKind::GoodbyeDpi)
        );
        assert_eq!(EngineKind::parse("unknown"), None);
        assert_eq!(DpiConfig::default().engine, "zapret2");
        assert_eq!(DpiConfig::default().strategy_id, "iss");
    }

    #[test]
    fn strategy_for_uses_engine_specific_arguments() {
        let zapret = DpiConfig {
            engine: "zapret2".to_string(),
            strategy_id: "discord".to_string(),
            filter: "hostlist".to_string(),
            custom_args: Vec::new(),
            use_blacklist: true,
        };
        assert!(strategy_for(EngineKind::Zapret2, &zapret)
            .unwrap()
            .iter()
            .any(|arg| arg.contains("fake")));
        let goodbye = DpiConfig {
            engine: "goodbyedpi".to_string(),
            ..zapret
        };
        assert_eq!(
            strategy_for(EngineKind::GoodbyeDpi, &goodbye).unwrap(),
            vec!["-9".to_string()]
        );
    }

    #[test]
    fn strategy_presets_are_real_engine_arguments() {
        let zapret = strategy_args(EngineKind::Zapret2, "iss");
        assert!(zapret.contains(&"--payload=tls_client_hello".to_string()));
        assert!(zapret.iter().any(|arg| arg.contains("lua-desync")));
        let goodbye = strategy_args(EngineKind::GoodbyeDpi, "iss");
        assert_eq!(goodbye, vec!["-9"]);
    }

    #[test]
    fn service_binary_path_quotes_engine_and_list_paths() {
        let engine = Engine {
            kind: EngineKind::GoodbyeDpi,
            dir: PathBuf::from(r"C:\Program Files\WinCore X\xecdi"),
            exe: PathBuf::from(r"C:\Program Files\WinCore X\xecdi\goodbyedpi.exe"),
            version: "0.2.2".to_string(),
            source: String::new(),
            license: String::new(),
        };
        let path = service_bin_path(
            &engine,
            &[
                "-9".to_string(),
                "--blacklist".to_string(),
                r"C:\Users\Test User\effective.txt".to_string(),
            ],
        );
        assert!(path.starts_with("\"C:\\Program Files\\WinCore X\\xecdi\\goodbyedpi.exe\" -9"));
        assert!(path.contains("--blacklist \"C:\\Users\\Test User\\effective.txt\""));
    }

    #[test]
    fn zapret_driver_script_normalizes_verbatim_paths_before_lua_init() {
        let script = driver_install_script(
            EngineKind::Zapret2,
            Path::new(r"\\?\C:\WinCore X\xecdi\zapret\winws2.exe"),
            Path::new(r"\\?\C:\WinCore X\xecdi\zapret"),
        );
        assert!(script.contains(r"if ($dir.StartsWith('\\?\UNC\'))"));
        assert!(script.contains(r"} elseif ($dir.StartsWith('\\?\'))"));
        assert!(script.contains(r"$lua = [IO.Path]::Combine($dir, 'lua')"));
        assert!(script.contains(r"('--lua-init=@' + [IO.Path]::Combine($lua, 'zapret-lib.lua'))"));
        assert!(
            script.contains(r"('--lua-init=@' + [IO.Path]::Combine($lua, 'zapret-antidpi.lua'))")
        );
        assert!(!script.contains("Join-Path $lua"));
    }

    #[test]
    fn zapret_driver_script_conditional_quotes_args_containing_spaces() {
        let script = driver_install_script(
            EngineKind::Zapret2,
            Path::new(r"C:\Program Files\WinCore X\src-tauri\resources\xecdi\zapret\winws2.exe"),
            Path::new(r"C:\Program Files\WinCore X\src-tauri\resources\xecdi\zapret"),
        );
        // PowerShell `Start-Process -ArgumentList` does not quote array elements;
        // arguments containing spaces need inner `"` or Cygwin splits them at the space.
        assert!(script.contains(
            "$argList | ForEach-Object { if ($_.Contains(' ')) { '\"' + $_ + '\"' } else { $_ } }"
        ));
        // Lua file names are joined at runtime; paths are never truncated or hardcoded.
        assert!(script.contains("[IO.Path]::Combine($lua, 'zapret-lib.lua')"));
        assert!(script.contains("[IO.Path]::Combine($lua, 'zapret-antidpi.lua')"));
        assert!(!script.contains("Join-Path $lua"));
    }

    #[test]
    fn zapret_driver_script_special_directory_names_keep_lua_init_paths_intact() {
        let dirs = [
            // space in directory name
            r"C:\Users\DedXecs\Desktop\WinCore X\src-tauri\resources\xecdi\zapret",
            // Program Files
            r"C:\Program Files\WinCore X\src-tauri\resources\xecdi\zapret",
            // Turkish characters in directory name
            r"C:\Users\DedXecs\Desktop\Türkçe Karakter\src-tauri\resources\xecdi\zapret",
            // no spaces
            r"C:\Users\DedXecs\Desktop\WinCoreX\src-tauri\resources\xecdi\zapret",
        ];
        for dir in dirs {
            let exe = format!(r"{dir}\winws2.exe");
            let script =
                driver_install_script(EngineKind::Zapret2, Path::new(&exe), Path::new(dir));
            assert!(
                script.contains(&format!("$dir = '{dir}'")),
                "dir literal missing for {dir}"
            );
            assert!(
                script.contains("$lua = [IO.Path]::Combine($dir, 'lua')"),
                "lua dir not built with Combine for {dir}"
            );
            assert!(
                script.contains("('--lua-init=@' + [IO.Path]::Combine($lua, 'zapret-lib.lua'))"),
                "lua-init lib not built with Combine for {dir}"
            );
            assert!(
                script
                    .contains("('--lua-init=@' + [IO.Path]::Combine($lua, 'zapret-antidpi.lua'))"),
                "lua-init antidpi not built with Combine for {dir}"
            );
            assert!(
                script.contains("$_.Contains(' ')"),
                "space check missing for {dir}"
            );
            assert!(!script.contains("Join-Path"), "Join-Path used for {dir}");
        }
    }

    #[test]
    fn goodbye_driver_script_verifies_exe_and_dir_before_start() {
        let script = driver_install_script(
            EngineKind::GoodbyeDpi,
            Path::new(r"C:\Program Files\WinCore X\xecdi\goodbyedpi.exe"),
            Path::new(r"C:\Program Files\WinCore X\xecdi"),
        );
        assert!(
            script.contains("if (!(Test-Path -LiteralPath 'C:\\Program Files\\WinCore X\\xecdi\\goodbyedpi.exe'))"),
            "GoodbyeDPI script should verify exe exists before starting"
        );
        assert!(
            script.contains("if (!(Test-Path -LiteralPath 'C:\\Program Files\\WinCore X\\xecdi'))"),
            "GoodbyeDPI script should verify working dir exists before starting"
        );
    }

    #[test]
    fn goodbye_driver_script_removes_wait_flag_to_avoid_hang() {
        let script = driver_install_script(
            EngineKind::GoodbyeDpi,
            Path::new(r"C:\Program Files\WinCore X\xecdi\goodbyedpi.exe"),
            Path::new(r"C:\Program Files\WinCore X\xecdi"),
        );
        assert!(
            !script.contains("-Wait"),
            "GoodbyeDPI script should not use -Wait (would hang on foreground process)"
        );
        assert!(
            script.contains("-PassThru"),
            "GoodbyeDPI script should use -PassThru for process object access"
        );
    }

    #[test]
    fn goodbye_driver_script_has_try_catch_on_start_process() {
        let script = driver_install_script(
            EngineKind::GoodbyeDpi,
            Path::new(r"C:\Program Files\WinCore X\xecdi\goodbyedpi.exe"),
            Path::new(r"C:\Program Files\WinCore X\xecdi"),
        );
        assert!(
            script.contains("try {"),
            "GoodbyeDPI script should wrap Start-Process in try/catch"
        );
        assert!(
            script.contains("-ErrorAction Stop"),
            "GoodbyeDPI script should use -ErrorAction Stop on Start-Process"
        );
    }

    #[test]
    fn goodbye_driver_script_distinguishes_process_start_from_driver_readiness() {
        let script = driver_install_script(
            EngineKind::GoodbyeDpi,
            Path::new(r"C:\Program Files\WinCore X\xecdi\goodbyedpi.exe"),
            Path::new(r"C:\Program Files\WinCore X\xecdi"),
        );
        assert!(
            script.contains("if ($p.HasExited)"),
            "GoodbyeDPI script should check if process exited immediately after start"
        );
        assert!(
            script.contains("anında kapandı"),
            "GoodbyeDPI script should report immediate process exit as failure"
        );
        assert!(
            script.contains("driverReady"),
            "GoodbyeDPI script should track driver readiness separately from process start"
        );
        assert!(
            script.contains("WinDivert1.4"),
            "GoodbyeDPI script should check WinDivert1.4 service specifically"
        );
        assert!(
            script.contains("hazır olamadı"),
            "GoodbyeDPI script should report driver-not-ready as distinct error"
        );
    }

    #[test]
    fn goodbye_driver_script_stops_process_when_driver_not_ready() {
        let script = driver_install_script(
            EngineKind::GoodbyeDpi,
            Path::new(r"C:\Program Files\WinCore X\xecdi\goodbyedpi.exe"),
            Path::new(r"C:\Program Files\WinCore X\xecdi"),
        );
        assert!(
            script.contains("Stop-Process -Id $p.Id -Force"),
            "GoodbyeDPI script should stop process when driver not ready"
        );
        assert!(
            script.contains("Remove-Item $out,$err -Force"),
            "GoodbyeDPI script should clean up temp files on failure"
        );
    }

    #[test]
    fn zapret_driver_script_verifies_lua_files_before_start() {
        let script = driver_install_script(
            EngineKind::Zapret2,
            Path::new(r"C:\Program Files\WinCore X\xecdi\zapret\winws2.exe"),
            Path::new(r"C:\Program Files\WinCore X\xecdi\zapret"),
        );
        assert!(
            script.contains("Test-Path -LiteralPath $lp"),
            "Zapret2 script should verify each Lua file exists"
        );
        assert!(
            script.contains("zapret-lib.lua"),
            "Zapret2 script should check zapret-lib.lua existence"
        );
        assert!(
            script.contains("zapret-antidpi.lua"),
            "Zapret2 script should check zapret-antidpi.lua existence"
        );
        assert!(
            script.contains("Test-Path -LiteralPath $luaCheck"),
            "Zapret2 script should check lua directory existence"
        );
    }

    #[test]
    fn zapret_driver_script_removes_unnecessary_initial_sleep() {
        let script = driver_install_script(
            EngineKind::Zapret2,
            Path::new(r"C:\Program Files\WinCore X\xecdi\zapret\winws2.exe"),
            Path::new(r"C:\Program Files\WinCore X\xecdi\zapret"),
        );
        assert!(
            !script.contains("Start-Sleep -Milliseconds 900"),
            "Zapret2 script should not have unnecessary 900 ms initial sleep"
        );
    }

    #[test]
    fn zapret_driver_script_distinguishes_process_start_from_driver_readiness() {
        let script = driver_install_script(
            EngineKind::Zapret2,
            Path::new(r"C:\Program Files\WinCore X\xecdi\zapret\winws2.exe"),
            Path::new(r"C:\Program Files\WinCore X\xecdi\zapret"),
        );
        assert!(
            script.contains("if ($p.HasExited)"),
            "Zapret2 script should check if process exited immediately after start"
        );
        assert!(
            script.contains("anında kapandı"),
            "Zapret2 script should report immediate process exit as failure"
        );
        assert!(
            script.contains("driverReady"),
            "Zapret2 script should track driver readiness separately from process start"
        );
        assert!(
            script.contains("WinDivert"),
            "Zapret2 script should check WinDivert service specifically"
        );
        assert!(
            script.contains("hazır olamadı"),
            "Zapret2 script should report driver-not-ready as distinct error"
        );
    }

    #[test]
    fn zapret_driver_script_has_try_catch_on_start_process() {
        let script = driver_install_script(
            EngineKind::Zapret2,
            Path::new(r"C:\Program Files\WinCore X\xecdi\zapret\winws2.exe"),
            Path::new(r"C:\Program Files\WinCore X\xecdi\zapret"),
        );
        assert!(
            script.contains("try {"),
            "Zapret2 script should wrap Start-Process in try/catch"
        );
        assert!(
            script.contains("-ErrorAction Stop"),
            "Zapret2 script should use -ErrorAction Stop on Start-Process"
        );
    }

    #[test]
    fn zapret_driver_script_stops_process_when_driver_not_ready() {
        let script = driver_install_script(
            EngineKind::Zapret2,
            Path::new(r"C:\Program Files\WinCore X\xecdi\zapret\winws2.exe"),
            Path::new(r"C:\Program Files\WinCore X\xecdi\zapret"),
        );
        assert!(
            script.contains("Stop-Process -Id $p.Id -Force"),
            "Zapret2 script should stop process when driver not ready"
        );
        assert!(
            script.contains("Remove-Item $out,$err -Force"),
            "Zapret2 script should clean up temp files on failure"
        );
    }
}
