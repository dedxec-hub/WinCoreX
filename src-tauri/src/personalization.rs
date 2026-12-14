use crate::error::{ApiError, ApiResult};
use crate::storage::{RegistryValueBackup, RollbackAction};
use crate::system;
use crate::types::ToolResult;
use serde::Serialize;
use std::io::ErrorKind;
use std::time::Instant;
use winreg::enums::{RegType, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE};
use winreg::{RegKey, RegValue};

const EXPLORER_ADVANCED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced";
const PERSONALIZE: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";
const CLASSIC_MENU_KEY: &str =
    "Software\\Classes\\CLSID\\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\\InprocServer32";
const MOUSE_KEY: &str = "Control Panel\\Mouse";
const STICKY_KEYS_KEY: &str = "Control Panel\\Accessibility\\StickyKeys";
const START_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Start";
const SEARCH_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Search";
const STUCK_RECTS3_KEY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StuckRects3";
const HIBERBOOT_KEY: &str = "SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Power";
const POWER_KEY: &str = "SYSTEM\\CurrentControlSet\\Control\\Power";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hive {
    Hkcu,
    Hklm,
}

impl Hive {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Hive::Hkcu => "HKCU",
            Hive::Hklm => "HKLM",
        }
    }

    fn predef(self) -> winreg::HKEY {
        match self {
            Hive::Hkcu => HKEY_CURRENT_USER,
            Hive::Hklm => HKEY_LOCAL_MACHINE,
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum SettingMode {
    /// Boolean stored as a DWORD; `on`/`off` are the raw values representing
    /// the enabled and disabled states.
    Dword { on: u32, off: u32 },
    /// The setting is the existence of a dedicated registry key (classic
    /// Windows 10 context menu on Windows 11).
    KeyPresent,
    /// A numeric flag stored as a string; only `bit` is toggled so the other
    /// accessibility flags are preserved.
    FlagsBit {
        bit: u32,
        default_text: &'static str,
    },
    /// Enhance Pointer Precision is stored across three REG_SZ values.
    PointerPrecision,
    /// A DWORD where any non-zero value means "shown" (e.g. the taskbar search
    /// box, whose display form may be 1/2/3). `show` is the value written when
    /// the setting is enabled.
    DwordShow { show: u32 },
    /// A flag stored inside a REG_BINARY blob; only the bit at `offset` is
    /// toggled so the rest of the blob is preserved exactly.
    BinaryFlag { offset: usize, bit: u8 },
}

struct SettingDef {
    id: &'static str,
    hive: Hive,
    key: &'static str,
    name: &'static str,
    min_build: u32,
    requires_restart: bool,
    /// Reported state when the underlying value is absent (Windows default).
    default_on: bool,
    mode: SettingMode,
}

const SETTINGS: &[SettingDef] = &[
    SettingDef {
        id: "show_file_extensions",
        hive: Hive::Hkcu,
        key: EXPLORER_ADVANCED,
        name: "HideFileExt",
        min_build: 0,
        requires_restart: false,
        default_on: false,
        mode: SettingMode::Dword { on: 0, off: 1 },
    },
    SettingDef {
        id: "show_hidden_files",
        hive: Hive::Hkcu,
        key: EXPLORER_ADVANCED,
        name: "Hidden",
        min_build: 0,
        requires_restart: false,
        default_on: false,
        mode: SettingMode::Dword { on: 1, off: 2 },
    },
    SettingDef {
        id: "dark_mode_system",
        hive: Hive::Hkcu,
        key: PERSONALIZE,
        name: "SystemUsesLightTheme",
        min_build: 17763,
        requires_restart: false,
        default_on: false,
        mode: SettingMode::Dword { on: 0, off: 1 },
    },
    SettingDef {
        id: "dark_mode_apps",
        hive: Hive::Hkcu,
        key: PERSONALIZE,
        name: "AppsUseLightTheme",
        min_build: 17763,
        requires_restart: false,
        default_on: false,
        mode: SettingMode::Dword { on: 0, off: 1 },
    },
    SettingDef {
        id: "classic_context_menu",
        hive: Hive::Hkcu,
        key: CLASSIC_MENU_KEY,
        name: "",
        min_build: 22000,
        requires_restart: true,
        default_on: false,
        mode: SettingMode::KeyPresent,
    },
    SettingDef {
        id: "enhance_pointer_precision",
        hive: Hive::Hkcu,
        key: MOUSE_KEY,
        name: "",
        min_build: 0,
        requires_restart: false,
        default_on: true,
        mode: SettingMode::PointerPrecision,
    },
    SettingDef {
        id: "sticky_keys_shortcut",
        hive: Hive::Hkcu,
        key: STICKY_KEYS_KEY,
        name: "Flags",
        min_build: 0,
        requires_restart: false,
        default_on: true,
        mode: SettingMode::FlagsBit {
            bit: 0x4,
            default_text: "510",
        },
    },
    // --- Start Menu (Windows 11 only) ---
    SettingDef {
        id: "start_show_recent_apps",
        hive: Hive::Hkcu,
        key: START_KEY,
        name: "ShowRecentList",
        min_build: 22000,
        requires_restart: false,
        default_on: true,
        mode: SettingMode::Dword { on: 1, off: 0 },
    },
    SettingDef {
        id: "start_show_most_used",
        hive: Hive::Hkcu,
        key: START_KEY,
        name: "ShowFrequentList",
        min_build: 22000,
        requires_restart: false,
        default_on: true,
        mode: SettingMode::Dword { on: 1, off: 0 },
    },
    SettingDef {
        id: "start_show_recent_items",
        hive: Hive::Hkcu,
        key: EXPLORER_ADVANCED,
        name: "Start_TrackDocs",
        min_build: 22000,
        requires_restart: false,
        default_on: true,
        mode: SettingMode::Dword { on: 1, off: 0 },
    },
    SettingDef {
        id: "start_show_suggestions",
        hive: Hive::Hkcu,
        key: EXPLORER_ADVANCED,
        name: "Start_IrisRecommendations",
        min_build: 22000,
        requires_restart: false,
        default_on: true,
        mode: SettingMode::Dword { on: 1, off: 0 },
    },
    // --- Taskbar ---
    SettingDef {
        id: "taskbar_alignment",
        hive: Hive::Hkcu,
        key: EXPLORER_ADVANCED,
        name: "TaskbarAl",
        min_build: 22000,
        requires_restart: false,
        default_on: true,
        mode: SettingMode::Dword { on: 1, off: 0 },
    },
    SettingDef {
        id: "taskbar_autohide",
        hive: Hive::Hkcu,
        key: STUCK_RECTS3_KEY,
        name: "Settings",
        min_build: 0,
        requires_restart: true,
        default_on: false,
        mode: SettingMode::BinaryFlag {
            offset: 8,
            bit: 0x01,
        },
    },
    SettingDef {
        id: "taskbar_search",
        hive: Hive::Hkcu,
        key: SEARCH_KEY,
        name: "SearchboxTaskbarMode",
        min_build: 0,
        requires_restart: false,
        default_on: true,
        mode: SettingMode::DwordShow { show: 1 },
    },
    SettingDef {
        id: "taskbar_widgets",
        hive: Hive::Hkcu,
        key: EXPLORER_ADVANCED,
        name: "TaskbarDa",
        min_build: 22000,
        requires_restart: false,
        default_on: true,
        mode: SettingMode::Dword { on: 1, off: 0 },
    },
    // --- File Explorer (Windows 11 22H2+) ---
    SettingDef {
        id: "explorer_open_this_pc",
        hive: Hive::Hkcu,
        key: EXPLORER_ADVANCED,
        name: "LaunchTo",
        min_build: 22621,
        requires_restart: false,
        default_on: false,
        mode: SettingMode::Dword { on: 1, off: 2 },
    },
    SettingDef {
        id: "explorer_compact_view",
        hive: Hive::Hkcu,
        key: EXPLORER_ADVANCED,
        name: "UseCompactMode",
        min_build: 22621,
        requires_restart: false,
        default_on: false,
        mode: SettingMode::Dword { on: 1, off: 0 },
    },
    // --- Fast Startup (HKLM, requires administrator) ---
    SettingDef {
        id: "fast_startup",
        hive: Hive::Hklm,
        key: HIBERBOOT_KEY,
        name: "HiberbootEnabled",
        min_build: 0,
        requires_restart: false,
        default_on: false,
        mode: SettingMode::Dword { on: 1, off: 0 },
    },
];

#[derive(Debug, Clone, Serialize)]
pub struct PersonalizationSetting {
    pub id: String,
    pub enabled: bool,
    /// False when the value is absent and the reported state is the documented
    /// Windows default.
    pub explicit: bool,
    pub supported: bool,
    pub reason: String,
    pub requires_restart: bool,
    pub requires_admin: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PersonalizationState {
    pub settings: Vec<PersonalizationSetting>,
    pub windows_build: u32,
    pub is_admin: bool,
}

#[derive(Debug)]
pub(crate) enum RegistryWrite {
    Value {
        hive: Hive,
        key: String,
        name: String,
        value: RegValue,
    },
    DeleteKey {
        hive: Hive,
        key: String,
    },
}

fn find_setting(id: &str) -> Option<&'static SettingDef> {
    SETTINGS.iter().find(|def| def.id == id)
}

fn supported_for(def: &SettingDef, build: u32) -> (bool, String) {
    if def.min_build == 0 {
        return (true, String::new());
    }
    if build == 0 {
        return (
            false,
            "Windows sürümü algılanamadı; bu ayar devre dışı.".to_string(),
        );
    }
    if build < def.min_build {
        return (
            false,
            format!("Bu ayar Windows 11 (build {}+) gerektirir.", def.min_build),
        );
    }
    (true, String::new())
}

/// Reads whether hibernation is available without using `powercfg`. Returns
/// `None` when the state cannot be reliably determined.
fn hibernation_available() -> Option<bool> {
    let root = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = root.open_subkey(POWER_KEY).ok()?;
    if let Ok(percent) = key.get_value::<u32, _>("HiberFileSizePercent") {
        return Some(percent != 0);
    }
    if let Ok(enabled) = key.get_value::<u32, _>("HibernateEnabled") {
        return Some(enabled != 0);
    }
    None
}

/// Fast Startup can only be toggled when the process is elevated and
/// hibernation is available. It never enables hibernation itself.
fn fast_startup_support(admin: bool, hibernation: Option<bool>) -> (bool, String) {
    if !admin {
        return (
            false,
            "Bu ayar için yönetici izni gerekiyor. Uygulamayı yönetici olarak yeniden başlatın."
                .to_string(),
        );
    }
    match hibernation {
        Some(true) => (true, String::new()),
        Some(false) => (
            false,
            "Hazırda bekletme devre dışı; Hızlı Başlatma etkinleştirilemez.".to_string(),
        ),
        None => (false, "Hazırda bekletme durumu algılanamadı.".to_string()),
    }
}

fn default_state(def: &SettingDef) -> (bool, bool) {
    match def.mode {
        SettingMode::Dword { .. }
        | SettingMode::DwordShow { .. }
        | SettingMode::BinaryFlag { .. } => (def.default_on, false),
        SettingMode::KeyPresent => (false, false),
        SettingMode::FlagsBit { bit, default_text } => {
            let value = default_text.trim().parse::<u32>().unwrap_or(0);
            ((value & bit) != 0, false)
        }
        SettingMode::PointerPrecision => (true, false),
    }
}

fn read_setting(def: &SettingDef) -> ApiResult<(bool, bool)> {
    let root = RegKey::predef(def.hive.predef());
    let key = match root.open_subkey_with_flags(def.key, KEY_READ) {
        Ok(key) => key,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(default_state(def)),
        Err(error) => {
            return Err(
                ApiError::new("registry_read_failed", "Kişiselleştirme ayarı okunamadı.")
                    .with_detail(error.to_string()),
            )
        }
    };

    match def.mode {
        SettingMode::Dword { on, .. } => match key.get_value::<u32, _>(def.name) {
            Ok(value) => Ok((value == on, true)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(default_state(def)),
            Err(error) => Err(ApiError::new(
                "registry_read_failed",
                "Kayıt defteri değeri okunamadı.",
            )
            .with_detail(error.to_string())),
        },
        SettingMode::DwordShow { .. } => match key.get_value::<u32, _>(def.name) {
            Ok(value) => Ok((value != 0, true)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(default_state(def)),
            Err(error) => Err(ApiError::new(
                "registry_read_failed",
                "Kayıt defteri değeri okunamadı.",
            )
            .with_detail(error.to_string())),
        },
        SettingMode::BinaryFlag { offset, bit } => match key.get_raw_value(def.name) {
            Ok(value) => {
                let enabled = value
                    .bytes
                    .get(offset)
                    .map(|byte| (*byte & bit) != 0)
                    .unwrap_or(false);
                Ok((enabled, true))
            }
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(default_state(def)),
            Err(error) => Err(ApiError::new(
                "registry_read_failed",
                "Kayıt defteri değeri okunamadı.",
            )
            .with_detail(error.to_string())),
        },
        SettingMode::KeyPresent => Ok((true, true)),
        SettingMode::FlagsBit { bit, .. } => match key.get_value::<String, _>(def.name) {
            Ok(text) => {
                let value = text.trim().parse::<u32>().unwrap_or(0);
                Ok(((value & bit) != 0, true))
            }
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(default_state(def)),
            Err(error) => Err(ApiError::new(
                "registry_read_failed",
                "Kayıt defteri değeri okunamadı.",
            )
            .with_detail(error.to_string())),
        },
        SettingMode::PointerPrecision => match key.get_value::<String, _>("MouseSpeed") {
            Ok(text) => Ok((text.trim() != "0", true)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(default_state(def)),
            Err(error) => Err(ApiError::new(
                "registry_read_failed",
                "Kayıt defteri değeri okunamadı.",
            )
            .with_detail(error.to_string())),
        },
    }
}

fn read_current_string(def: &SettingDef) -> Option<String> {
    RegKey::predef(def.hive.predef())
        .open_subkey_with_flags(def.key, KEY_READ)
        .ok()
        .and_then(|key| key.get_value::<String, _>(def.name).ok())
}

fn dword_value(value: u32) -> RegValue {
    RegValue {
        bytes: value.to_le_bytes().to_vec(),
        vtype: RegType::REG_DWORD,
    }
}

fn string_value(value: &str) -> RegValue {
    let mut bytes = Vec::with_capacity(value.len() * 2 + 2);
    for unit in value.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes.extend_from_slice(&[0, 0]);
    RegValue {
        bytes,
        vtype: RegType::REG_SZ,
    }
}

/// Shared registry write constructors used by `personalization.rs` and
/// `privacy.rs` so both features use the same backup/apply engine.
pub(crate) fn write_dword(hive: Hive, key: &str, name: &str, value: u32) -> RegistryWrite {
    RegistryWrite::Value {
        hive,
        key: key.to_string(),
        name: name.to_string(),
        value: dword_value(value),
    }
}

pub(crate) fn write_string(hive: Hive, key: &str, name: &str, value: &str) -> RegistryWrite {
    RegistryWrite::Value {
        hive,
        key: key.to_string(),
        name: name.to_string(),
        value: string_value(value),
    }
}

fn target_writes(def: &SettingDef, enabled: bool) -> ApiResult<Vec<RegistryWrite>> {
    let key = def.key.to_string();
    match def.mode {
        SettingMode::Dword { on, off } => Ok(vec![RegistryWrite::Value {
            hive: def.hive,
            key,
            name: def.name.to_string(),
            value: dword_value(if enabled { on } else { off }),
        }]),
        SettingMode::DwordShow { show } => Ok(vec![RegistryWrite::Value {
            hive: def.hive,
            key,
            name: def.name.to_string(),
            value: dword_value(if enabled { show } else { 0 }),
        }]),
        SettingMode::BinaryFlag { offset, bit } => {
            let root = RegKey::predef(def.hive.predef());
            let subkey = root
                .open_subkey_with_flags(def.key, KEY_READ)
                .map_err(|error| {
                    ApiError::new("registry_read_failed", "Görev çubuğu ayarı okunamadı.")
                        .with_detail(error.to_string())
                })?;
            let value = subkey.get_raw_value(def.name).map_err(|error| {
                ApiError::new("registry_read_failed", "Görev çubuğu ayarı okunamadı.")
                    .with_detail(error.to_string())
            })?;
            let mut bytes = value.bytes.clone();
            match bytes.get_mut(offset) {
                Some(byte) => {
                    if enabled {
                        *byte |= bit;
                    } else {
                        *byte &= !bit;
                    }
                }
                None => {
                    return Err(ApiError::new(
                        "registry_read_failed",
                        "Görev çubuğu ayarı okunamadı.",
                    ))
                }
            }
            Ok(vec![RegistryWrite::Value {
                hive: def.hive,
                key,
                name: def.name.to_string(),
                value: RegValue {
                    bytes,
                    vtype: value.vtype,
                },
            }])
        }
        SettingMode::KeyPresent => {
            if enabled {
                Ok(vec![RegistryWrite::Value {
                    hive: def.hive,
                    key,
                    name: String::new(),
                    value: string_value(""),
                }])
            } else {
                Ok(vec![RegistryWrite::DeleteKey {
                    hive: def.hive,
                    key,
                }])
            }
        }
        SettingMode::FlagsBit { bit, default_text } => {
            let current = read_current_string(def).unwrap_or_else(|| default_text.to_string());
            let value = current
                .trim()
                .parse::<u32>()
                .unwrap_or_else(|_| default_text.parse().unwrap_or(0));
            let next = if enabled { value | bit } else { value & !bit };
            Ok(vec![RegistryWrite::Value {
                hive: def.hive,
                key,
                name: def.name.to_string(),
                value: string_value(&next.to_string()),
            }])
        }
        SettingMode::PointerPrecision => {
            let (speed, threshold1, threshold2) = if enabled {
                ("1", "6", "10")
            } else {
                ("0", "0", "0")
            };
            Ok(vec![
                RegistryWrite::Value {
                    hive: def.hive,
                    key: MOUSE_KEY.to_string(),
                    name: "MouseSpeed".to_string(),
                    value: string_value(speed),
                },
                RegistryWrite::Value {
                    hive: def.hive,
                    key: MOUSE_KEY.to_string(),
                    name: "MouseThreshold1".to_string(),
                    value: string_value(threshold1),
                },
                RegistryWrite::Value {
                    hive: def.hive,
                    key: MOUSE_KEY.to_string(),
                    name: "MouseThreshold2".to_string(),
                    value: string_value(threshold2),
                },
            ])
        }
    }
}

fn backup_value(hive: Hive, key: &str, name: &str) -> ApiResult<RegistryValueBackup> {
    let root = RegKey::predef(hive.predef());
    match root.open_subkey_with_flags(key, KEY_READ) {
        Ok(subkey) => match subkey.get_raw_value(name) {
            Ok(value) => Ok(RegistryValueBackup {
                hive: hive.label().to_string(),
                key: key.to_string(),
                name: name.to_string(),
                key_existed: true,
                value_existed: true,
                vtype: value.vtype as u32,
                data: value.bytes,
            }),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(RegistryValueBackup {
                hive: hive.label().to_string(),
                key: key.to_string(),
                name: name.to_string(),
                key_existed: true,
                value_existed: false,
                vtype: 0,
                data: Vec::new(),
            }),
            Err(error) => Err(ApiError::new(
                "registry_read_failed",
                "Kayıt defteri değeri yedeklenemedi.",
            )
            .with_detail(error.to_string())),
        },
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(RegistryValueBackup {
            hive: hive.label().to_string(),
            key: key.to_string(),
            name: name.to_string(),
            key_existed: false,
            value_existed: false,
            vtype: 0,
            data: Vec::new(),
        }),
        Err(error) => Err(ApiError::new(
            "registry_read_failed",
            "Kayıt defteri anahtarı yedeklenemedi.",
        )
        .with_detail(error.to_string())),
    }
}

/// Shared read helper. Returns the exact current value (or its absence) for
/// display and backup purposes.
pub(crate) fn read_registry_value(
    hive: Hive,
    key: &str,
    name: &str,
) -> ApiResult<RegistryValueBackup> {
    backup_value(hive, key, name)
}

fn backup_writes(writes: &[RegistryWrite]) -> ApiResult<Vec<RegistryValueBackup>> {
    let mut targets: Vec<(Hive, String, String)> = Vec::new();
    for write in writes {
        match write {
            RegistryWrite::Value {
                hive, key, name, ..
            } => targets.push((*hive, key.clone(), name.clone())),
            RegistryWrite::DeleteKey { hive, key } => {
                targets.push((*hive, key.clone(), String::new()))
            }
        }
    }
    targets.sort_by(|left, right| {
        left.0
            .label()
            .cmp(right.0.label())
            .then(left.1.cmp(&right.1))
            .then(left.2.cmp(&right.2))
    });
    targets.dedup();
    targets
        .into_iter()
        .map(|(hive, key, name)| backup_value(hive, &key, &name))
        .collect()
}

fn apply_writes(writes: &[RegistryWrite]) -> ApiResult<()> {
    for write in writes {
        match write {
            RegistryWrite::Value {
                hive,
                key,
                name,
                value,
            } => {
                let root = RegKey::predef(hive.predef());
                let (subkey, _) = root.create_subkey(key).map_err(|error| {
                    ApiError::new(
                        "registry_write_failed",
                        "Kayıt defteri anahtarı oluşturulamadı.",
                    )
                    .with_detail(error.to_string())
                })?;
                subkey.set_raw_value(name, value).map_err(|error| {
                    ApiError::new("registry_write_failed", "Kayıt defteri değeri yazılamadı.")
                        .with_detail(error.to_string())
                })?;
            }
            RegistryWrite::DeleteKey { hive, key } => {
                let root = RegKey::predef(hive.predef());
                if let Err(error) = root.delete_subkey_all(key) {
                    if error.kind() != ErrorKind::NotFound {
                        return Err(ApiError::new(
                            "registry_write_failed",
                            "Kayıt defteri anahtarı silinemedi.",
                        )
                        .with_detail(error.to_string()));
                    }
                }
            }
        }
    }
    Ok(())
}

/// Captures the exact previous state, then applies writes. If any write fails,
/// the captured state is restored so no partial change is left behind.
pub(crate) fn prepare_and_apply(writes: &[RegistryWrite]) -> ApiResult<Vec<RegistryValueBackup>> {
    let backups = backup_writes(writes)?;
    if let Err(error) = apply_writes(writes) {
        let detail = match restore_registry_values(&backups) {
            Ok(report) => format!("Kısmi değişiklik geri alındı: {report}"),
            Err(revert_error) => format!("Geri alma başarısız: {}", revert_error.message),
        };
        return Err(error.with_detail(detail));
    }
    Ok(backups)
}

fn parse_hive(value: &str) -> ApiResult<Hive> {
    match value.trim().to_ascii_uppercase().as_str() {
        "HKCU" | "HKEY_CURRENT_USER" => Ok(Hive::Hkcu),
        "HKLM" | "HKEY_LOCAL_MACHINE" => Ok(Hive::Hklm),
        _ => Err(ApiError::new(
            "invalid_hive",
            "Geçersiz kayıt defteri kökü.",
        )),
    }
}

fn reg_type_from_u32(value: u32) -> RegType {
    match value {
        0 => RegType::REG_NONE,
        1 => RegType::REG_SZ,
        2 => RegType::REG_EXPAND_SZ,
        3 => RegType::REG_BINARY,
        4 => RegType::REG_DWORD,
        5 => RegType::REG_DWORD_BIG_ENDIAN,
        6 => RegType::REG_LINK,
        7 => RegType::REG_MULTI_SZ,
        8 => RegType::REG_RESOURCE_LIST,
        9 => RegType::REG_FULL_RESOURCE_DESCRIPTOR,
        10 => RegType::REG_RESOURCE_REQUIREMENTS_LIST,
        11 => RegType::REG_QWORD,
        _ => RegType::REG_NONE,
    }
}

/// Restores captured registry values exactly. Values that did not previously
/// exist are removed; keys that did not previously exist are deleted.
pub fn restore_registry_values(entries: &[RegistryValueBackup]) -> ApiResult<String> {
    let mut restored = 0u32;
    let mut skipped = 0u32;

    for entry in entries {
        let hive = parse_hive(&entry.hive)?;
        let root = RegKey::predef(hive.predef());

        if !entry.key_existed {
            match root.delete_subkey_all(&entry.key) {
                Ok(_) => restored += 1,
                Err(error) if error.kind() == ErrorKind::NotFound => skipped += 1,
                Err(error) => {
                    return Err(ApiError::new(
                        "registry_restore_failed",
                        "Kayıt defteri anahtarı kaldırılamadı.",
                    )
                    .with_detail(error.to_string()))
                }
            }
            continue;
        }

        if entry.value_existed {
            let (subkey, _) = root.create_subkey(&entry.key).map_err(|error| {
                ApiError::new(
                    "registry_restore_failed",
                    "Kayıt defteri anahtarı oluşturulamadı.",
                )
                .with_detail(error.to_string())
            })?;
            let value = RegValue {
                bytes: entry.data.clone(),
                vtype: reg_type_from_u32(entry.vtype),
            };
            subkey.set_raw_value(&entry.name, &value).map_err(|error| {
                ApiError::new(
                    "registry_restore_failed",
                    "Kayıt defteri değeri geri yüklenemedi.",
                )
                .with_detail(error.to_string())
            })?;
            restored += 1;
        } else {
            match root.open_subkey_with_flags(&entry.key, KEY_SET_VALUE) {
                Ok(subkey) => match subkey.delete_value(&entry.name) {
                    Ok(_) => restored += 1,
                    Err(error) if error.kind() == ErrorKind::NotFound => skipped += 1,
                    Err(error) => {
                        return Err(ApiError::new(
                            "registry_restore_failed",
                            "Kayıt defteri değeri kaldırılamadı.",
                        )
                        .with_detail(error.to_string()))
                    }
                },
                Err(error) if error.kind() == ErrorKind::NotFound => skipped += 1,
                Err(error) => {
                    return Err(ApiError::new(
                        "registry_restore_failed",
                        "Kayıt defteri anahtarı açılamadı.",
                    )
                    .with_detail(error.to_string()))
                }
            }
        }
    }

    Ok(format!("restored={restored} skipped={skipped}"))
}

pub fn state() -> ApiResult<PersonalizationState> {
    let build = system::windows_build();
    let admin = crate::powershell::is_admin();
    let mut settings = Vec::with_capacity(SETTINGS.len());

    for def in SETTINGS {
        let (build_ok, build_reason) = supported_for(def, build);
        let read = read_setting(def);
        let (enabled, explicit) = match &read {
            Ok((enabled, explicit)) => (*enabled, *explicit),
            Err(_) => (false, false),
        };
        let requires_admin = def.hive == Hive::Hklm;

        let (supported, reason) = if !build_ok {
            (false, build_reason)
        } else if def.id == "fast_startup" {
            fast_startup_support(admin, hibernation_available())
        } else if requires_admin && !admin {
            (
                false,
                "Bu ayar için yönetici izni gerekiyor. Uygulamayı yönetici olarak yeniden başlatın."
                    .to_string(),
            )
        } else {
            match &read {
                Ok(_) => (true, String::new()),
                Err(error) => (false, error.message.clone()),
            }
        };

        settings.push(PersonalizationSetting {
            id: def.id.to_string(),
            enabled,
            explicit,
            supported,
            reason,
            requires_restart: def.requires_restart,
            requires_admin,
        });
    }

    Ok(PersonalizationState {
        settings,
        windows_build: build,
        is_admin: admin,
    })
}

pub fn set(id: &str, enabled: bool) -> ApiResult<(ToolResult, Option<RollbackAction>)> {
    let def = find_setting(id)
        .ok_or_else(|| ApiError::validation("Bilinmeyen kişiselleştirme ayarı."))?;
    let build = system::windows_build();
    let (supported, reason) = supported_for(def, build);
    if !supported {
        return Err(ApiError::unsupported(reason));
    }
    if def.hive == Hive::Hklm && !crate::powershell::is_admin() {
        return Err(ApiError::admin(
            "Bu ayar için yönetici izni gerekiyor. Uygulamayı yönetici olarak yeniden başlatın.",
        ));
    }
    if def.id == "fast_startup" {
        let (ok, reason) = fast_startup_support(true, hibernation_available());
        if !ok {
            return Err(ApiError::unsupported(reason));
        }
    }

    let writes = target_writes(def, enabled)?;
    let started = Instant::now();
    // A backup failure aborts before anything is written; a failed write
    // restores the captured values.
    let backups = prepare_and_apply(&writes)?;

    notify_shell(def);
    Ok((
        ToolResult::ok(
            "op.personalization",
            format!("{} = {enabled}", def.id),
            started.elapsed().as_millis() as u64,
        ),
        Some(RollbackAction::RegistryValues { entries: backups }),
    ))
}

fn notify_shell(def: &SettingDef) {
    match def.id {
        "show_file_extensions" | "show_hidden_files" | "classic_context_menu" => sh_change_notify(),
        "dark_mode_system" | "dark_mode_apps" => broadcast_setting_change("ImmersiveColorSet"),
        _ => {}
    }
}

fn sh_change_notify() {
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};

    unsafe {
        SHChangeNotify(
            SHCNE_ASSOCCHANGED as i32,
            SHCNF_IDLIST,
            std::ptr::null(),
            std::ptr::null(),
        );
    }
}

fn broadcast_setting_change(section: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
    };

    let text: Vec<u16> = section.encode_utf16().chain(std::iter::once(0)).collect();
    let mut result = 0usize;
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            text.as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            1000,
            &mut result,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_key() -> String {
        format!("Software\\WinCoreX-Test-{}", uuid::Uuid::new_v4())
    }

    #[test]
    fn registry_types_round_trip() {
        for value in [0u32, 1, 2, 3, 4, 5, 7, 11] {
            assert_eq!(reg_type_from_u32(value) as u32, value);
        }
    }

    #[test]
    fn invalid_hive_is_rejected() {
        assert!(parse_hive("HKCU").is_ok());
        assert!(parse_hive("HKLM").is_ok());
        assert!(parse_hive("HKCR").is_err());
        assert!(parse_hive("").is_err());
    }

    #[test]
    fn classic_menu_requires_windows_11_build() {
        let menu = find_setting("classic_context_menu").expect("classic menu definition");
        assert!(
            !supported_for(menu, 19045).0,
            "Windows 10 must be unsupported"
        );
        assert!(
            !supported_for(menu, 0).0,
            "unknown build must be unsupported"
        );
        assert!(supported_for(menu, 22000).0);
        assert!(supported_for(menu, 26300).0);

        let extensions = find_setting("show_file_extensions").expect("definition");
        assert!(supported_for(extensions, 19045).0);
        assert!(supported_for(extensions, 0).0);
    }

    #[test]
    fn start_settings_require_windows_11_build() {
        for id in [
            "start_show_recent_apps",
            "start_show_most_used",
            "start_show_recent_items",
            "start_show_suggestions",
        ] {
            let def = find_setting(id).expect("start setting definition");
            assert!(
                !supported_for(def, 19045).0,
                "{id} must be unsupported on Windows 10"
            );
            assert!(
                !supported_for(def, 0).0,
                "{id} must be unsupported on unknown build"
            );
            assert!(
                supported_for(def, 22000).0,
                "{id} must be supported on Windows 11"
            );
        }
    }

    #[test]
    fn taskbar_settings_build_compatibility() {
        let alignment = find_setting("taskbar_alignment").expect("alignment");
        assert!(!supported_for(alignment, 19045).0);
        assert!(supported_for(alignment, 22000).0);

        let widgets = find_setting("taskbar_widgets").expect("widgets");
        assert!(!supported_for(widgets, 19045).0);
        assert!(supported_for(widgets, 22000).0);

        let search = find_setting("taskbar_search").expect("search");
        assert!(supported_for(search, 19045).0);
        assert!(supported_for(search, 0).0);

        let autohide = find_setting("taskbar_autohide").expect("autohide");
        assert!(supported_for(autohide, 19045).0);
        assert!(
            autohide.requires_restart,
            "auto-hide must warn about a restart"
        );
    }

    #[test]
    fn explorer_settings_require_windows_11_22h2() {
        for id in ["explorer_open_this_pc", "explorer_compact_view"] {
            let def = find_setting(id).expect("explorer setting definition");
            assert!(
                !supported_for(def, 22000).0,
                "{id} must be unsupported on Windows 11 21H2"
            );
            assert!(
                !supported_for(def, 0).0,
                "{id} must be unsupported on unknown build"
            );
            assert!(
                supported_for(def, 22621).0,
                "{id} must be supported on Windows 11 22H2+"
            );
        }
    }

    #[test]
    fn fast_startup_support_logic() {
        assert!(fast_startup_support(true, Some(true)).0);
        assert!(!fast_startup_support(false, Some(true)).0);
        assert!(!fast_startup_support(true, Some(false)).0);
        assert!(!fast_startup_support(true, None).0);
        assert!(!fast_startup_support(false, Some(false)).0);
        assert!(
            fast_startup_support(true, Some(false))
                .1
                .contains("hazırda bekletme")
                || fast_startup_support(true, Some(false))
                    .1
                    .contains("Hazırda bekletme")
        );

        let def = find_setting("fast_startup").expect("fast startup definition");
        assert_eq!(def.hive, Hive::Hklm);
        assert!(
            supported_for(def, 19045).0,
            "fast startup works on Windows 10"
        );
        assert!(supported_for(def, 0).0);
    }

    #[test]
    fn unknown_setting_is_rejected() {
        let error = set("does_not_exist", true).expect_err("unknown setting must fail");
        assert_eq!(error.code, "invalid_input");
    }

    #[test]
    fn failed_apply_rolls_back_partial_changes() {
        let key = test_key();
        let valid = RegistryWrite::Value {
            hive: Hive::Hkcu,
            key: key.clone(),
            name: "Added".to_string(),
            value: dword_value(1),
        };
        // A value name longer than the documented 16,383 character limit is
        // rejected by the registry after the first write has already landed.
        let invalid = RegistryWrite::Value {
            hive: Hive::Hkcu,
            key: key.clone(),
            name: "A".repeat(20_000),
            value: dword_value(1),
        };

        let error = prepare_and_apply(&[valid, invalid]).expect_err("second write must fail");
        assert_eq!(error.code, "registry_write_failed");

        let root = RegKey::predef(HKEY_CURRENT_USER);
        assert!(
            root.open_subkey(&key).is_err(),
            "the partial change must be rolled back"
        );
    }

    #[test]
    fn backup_and_restore_restores_exact_value() {
        let key = test_key();
        let root = RegKey::predef(HKEY_CURRENT_USER);
        let (subkey, _) = root.create_subkey(&key).expect("create test key");
        subkey.set_value("Flag", &2u32).expect("set initial");

        let backup = backup_value(Hive::Hkcu, &key, "Flag").expect("backup");
        assert!(backup.key_existed);
        assert!(backup.value_existed);

        let (subkey, _) = root.create_subkey(&key).expect("reopen");
        subkey.set_value("Flag", &9u32).expect("modify");

        restore_registry_values(&[backup]).expect("restore");
        let subkey = root.open_subkey(&key).expect("open after restore");
        let restored: u32 = subkey.get_value("Flag").expect("read restored");
        assert_eq!(restored, 2);

        let _ = root.delete_subkey_all(&key);
    }

    #[test]
    fn backup_and_restore_removes_value_that_did_not_exist() {
        let key = test_key();
        let root = RegKey::predef(HKEY_CURRENT_USER);
        let (subkey, _) = root.create_subkey(&key).expect("create test key");
        subkey.set_value("Keep", &1u32).expect("keep value");

        let backup = backup_value(Hive::Hkcu, &key, "Flag").expect("backup");
        assert!(backup.key_existed);
        assert!(!backup.value_existed);

        let (subkey, _) = root.create_subkey(&key).expect("reopen");
        subkey.set_value("Flag", &7u32).expect("create value");

        restore_registry_values(&[backup]).expect("restore");
        let subkey = root.open_subkey(&key).expect("open after restore");
        assert!(
            subkey.get_value::<u32, _>("Flag").is_err(),
            "value that did not exist must be removed"
        );
        let kept: u32 = subkey.get_value("Keep").expect("other value survives");
        assert_eq!(kept, 1);

        let _ = root.delete_subkey_all(&key);
    }

    #[test]
    fn backup_and_restore_removes_key_that_did_not_exist() {
        let key = test_key();
        let root = RegKey::predef(HKEY_CURRENT_USER);

        let backup = backup_value(Hive::Hkcu, &key, "").expect("backup");
        assert!(!backup.key_existed);

        let (subkey, _) = root.create_subkey(&key).expect("create test key");
        subkey.set_value("", &"").expect("set default value");

        restore_registry_values(&[backup]).expect("restore");
        assert!(
            root.open_subkey(&key).is_err(),
            "key that did not exist must be removed"
        );
    }

    #[test]
    fn translations_cover_personalization_keys() {
        let source = include_str!("../../src/lib/i18n.tsx");
        let keys = [
            "nav.personalization",
            "personalization.title",
            "personalization.subtitle",
            "personalization.group.appearance",
            "personalization.group.appearanceDesc",
            "personalization.group.explorer",
            "personalization.group.explorerDesc",
            "personalization.group.input",
            "personalization.group.inputDesc",
            "personalization.group.visual",
            "personalization.group.visualDesc",
            "personalization.group.start",
            "personalization.group.startDesc",
            "personalization.group.taskbar",
            "personalization.group.taskbarDesc",
            "personalization.setting.show_file_extensions.label",
            "personalization.setting.show_file_extensions.desc",
            "personalization.setting.show_hidden_files.label",
            "personalization.setting.show_hidden_files.desc",
            "personalization.setting.dark_mode_system.label",
            "personalization.setting.dark_mode_system.desc",
            "personalization.setting.dark_mode_apps.label",
            "personalization.setting.dark_mode_apps.desc",
            "personalization.setting.classic_context_menu.label",
            "personalization.setting.classic_context_menu.desc",
            "personalization.setting.enhance_pointer_precision.label",
            "personalization.setting.enhance_pointer_precision.desc",
            "personalization.setting.sticky_keys_shortcut.label",
            "personalization.setting.sticky_keys_shortcut.desc",
            "personalization.setting.start_show_recent_apps.label",
            "personalization.setting.start_show_recent_apps.desc",
            "personalization.setting.start_show_most_used.label",
            "personalization.setting.start_show_most_used.desc",
            "personalization.setting.start_show_recent_items.label",
            "personalization.setting.start_show_recent_items.desc",
            "personalization.setting.start_show_suggestions.label",
            "personalization.setting.start_show_suggestions.desc",
            "personalization.setting.taskbar_alignment.label",
            "personalization.setting.taskbar_alignment.desc",
            "personalization.setting.taskbar_autohide.label",
            "personalization.setting.taskbar_autohide.desc",
            "personalization.setting.taskbar_search.label",
            "personalization.setting.taskbar_search.desc",
            "personalization.setting.taskbar_widgets.label",
            "personalization.setting.taskbar_widgets.desc",
            "personalization.setting.explorer_open_this_pc.label",
            "personalization.setting.explorer_open_this_pc.desc",
            "personalization.setting.explorer_compact_view.label",
            "personalization.setting.explorer_compact_view.desc",
            "personalization.setting.fast_startup.label",
            "personalization.setting.fast_startup.desc",
            "personalization.group.power",
            "personalization.group.powerDesc",
            "personalization.adminRequired",
            "personalization.adminNotice",
            "personalization.relaunch",
            "personalization.relaunchImpact",
            "personalization.on",
            "personalization.off",
            "personalization.default",
            "personalization.unsupported",
            "personalization.restart",
            "personalization.impact",
            "personalization.restartImpact",
            "personalization.applied",
            "personalization.failed",
            "personalization.visual.current",
            "personalization.visual.manage",
            "personalization.visual.note",
            "personalization.unsupportedWindows",
            "personalization.build",
            "personalization.loadFailed",
        ];

        for key in keys {
            let needle = format!("\"{key}\"");
            let start = source
                .find(&needle)
                .unwrap_or_else(|| panic!("missing translation key: {key}"));
            let after = &source[start + needle.len()..];
            let end = after.find("\n  \"").unwrap_or(after.len());
            let body = &after[..end];
            assert!(body.contains("tr:"), "missing tr for {key}");
            assert!(body.contains("en:"), "missing en for {key}");
        }
    }
}
