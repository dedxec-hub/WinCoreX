use crate::error::{ApiError, ApiResult};
use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use uuid::Uuid;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
use winreg::RegKey;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppPreferences {
    pub theme: String,
    pub language: String,
    pub autostart: bool,
    pub minimize_to_tray: bool,
    pub close_to_tray: bool,
    pub always_on_top: bool,
    pub update_endpoint: String,
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            language: "tr".to_string(),
            autostart: false,
            minimize_to_tray: false,
            close_to_tray: false,
            always_on_top: false,
            update_endpoint: String::new(),
        }
    }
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
}

impl RollbackAction {
    pub fn requires_admin(&self) -> bool {
        match self {
            RollbackAction::RegistryFiles { admin, .. } => *admin,
            RollbackAction::Dns { .. } => true,
            RollbackAction::FirewallConfig { .. } => true,
            RollbackAction::Defender { .. } => true,
        }
    }
}

pub struct Storage {
    data_dir: PathBuf,
    backups_dir: PathBuf,
    portable: bool,
    preferences: Mutex<AppPreferences>,
    history: Mutex<Vec<HistoryEntry>>,
    rollbacks: Mutex<HashMap<String, RollbackAction>>,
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
        })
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
        {
            let mut guard = self
                .preferences
                .lock()
                .map_err(|_| ApiError::new("state_error", "Tercihler kilitlenemedi."))?;
            *guard = normalized.clone();
        }
        write_json(&self.data_dir.join("preferences.json"), &normalized)?;
        if let Err(error) = self.apply_autostart(normalized.autostart) {
            eprintln!(
                "WinCore X autostart could not be updated: {}",
                error.message
            );
        }
        Ok(normalized)
    }

    pub fn apply_autostart(&self, enabled: bool) -> ApiResult<()> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu
            .create_subkey_with_flags(
                "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
                KEY_READ | KEY_WRITE,
            )
            .map_err(|error| ApiError::io(error.to_string()))?;
        if enabled {
            let exe = std::env::current_exe().map_err(|error| ApiError::io(error.to_string()))?;
            let value = format!("\"{}\" --autostart", exe.display());
            key.set_value("WinCore X", &value)
                .map_err(|error| ApiError::io(error.to_string()))?;
        } else {
            let _ = key.delete_value("WinCore X");
        }
        Ok(())
    }

    pub fn history(&self) -> Vec<HistoryEntry> {
        self.history
            .lock()
            .map(|value| value.clone())
            .unwrap_or_default()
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
        if let Some(entry) = guard.iter_mut().find(|item| item.id == id) {
            entry.undone = true;
        }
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
    preferences.update_endpoint = preferences.update_endpoint.trim().to_string();
    if !preferences.update_endpoint.is_empty() {
        validate_https(&preferences.update_endpoint)?;
    }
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
