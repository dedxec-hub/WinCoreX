use crate::error::{ApiError, ApiResult};
use crate::powershell::{quote_ps, run_script};
use crate::system::extract_json;
use crate::types::ToolResult;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;
use winreg::enums::{RegType, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};
use winreg::{RegKey, RegValue};

#[derive(Debug, Clone, Serialize)]
pub struct StartupItem {
    pub name: String,
    pub command: String,
    pub location: String,
    pub enabled: bool,
    pub scope: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct WindowsService {
    pub name: String,
    pub display_name: String,
    pub status: String,
    pub startup_type: String,
    pub description: String,
}

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN32_KEY: &str = "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run";
const APPROVED_RUN: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";
const APPROVED_RUN32: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run32";
const APPROVED_FOLDER: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\StartupFolder";

fn approved_state(hive: winreg::HKEY, name: &str, key_path: &str) -> bool {
    let Ok(root) = RegKey::predef(hive).open_subkey_with_flags(key_path, KEY_READ) else {
        return true;
    };
    let Ok(value) = root.get_raw_value(name) else {
        return true;
    };
    if value.bytes.is_empty() {
        return true;
    }
    value.bytes[0] % 2 == 0
}

fn collect_run(
    hive: winreg::HKEY,
    run_key: &str,
    approved_key: &str,
    location: &str,
    scope: &str,
) -> Vec<StartupItem> {
    let Ok(key) = RegKey::predef(hive).open_subkey_with_flags(run_key, KEY_READ) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for entry in key.enum_values().flatten() {
        let (name, _) = entry;
        if name.is_empty() {
            continue;
        }
        let command = key
            .get_value::<String, _>(&name)
            .unwrap_or_else(|_| String::new());
        items.push(StartupItem {
            enabled: approved_state(hive, &name, approved_key),
            name,
            command,
            location: location.to_string(),
            scope: scope.to_string(),
        });
    }
    items
}

fn collect_folder(
    root: PathBuf,
    hive: winreg::HKEY,
    location: &str,
    scope: &str,
) -> Vec<StartupItem> {
    let Ok(entries) = fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = match path.file_name().and_then(|value| value.to_str()) {
            Some(value) if !value.is_empty() => value.to_string(),
            _ => continue,
        };
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("")
            .to_lowercase();
        if !matches!(
            extension.as_str(),
            "lnk" | "url" | "exe" | "bat" | "cmd" | "vbs" | "ps1"
        ) {
            continue;
        }
        items.push(StartupItem {
            enabled: approved_state(hive, &name, APPROVED_FOLDER),
            name,
            command: path.to_string_lossy().to_string(),
            location: location.to_string(),
            scope: scope.to_string(),
        });
    }
    items
}

pub fn items() -> ApiResult<Vec<StartupItem>> {
    let mut result = Vec::new();
    result.extend(collect_run(
        HKEY_CURRENT_USER,
        RUN_KEY,
        APPROVED_RUN,
        "HKCU\\Run",
        "user",
    ));
    result.extend(collect_run(
        HKEY_LOCAL_MACHINE,
        RUN_KEY,
        APPROVED_RUN,
        "HKLM\\Run",
        "machine",
    ));
    result.extend(collect_run(
        HKEY_LOCAL_MACHINE,
        RUN32_KEY,
        APPROVED_RUN32,
        "HKLM\\Run32",
        "machine",
    ));
    if let Ok(appdata) = std::env::var("APPDATA") {
        result.extend(collect_folder(
            Path::new(&appdata).join("Microsoft\\Windows\\Start Menu\\Programs\\Startup"),
            HKEY_CURRENT_USER,
            "Startup (user)",
            "user",
        ));
    }
    let program_data =
        std::env::var("PROGRAMDATA").unwrap_or_else(|_| "C:\\ProgramData".to_string());
    result.extend(collect_folder(
        Path::new(&program_data).join("Microsoft\\Windows\\Start Menu\\Programs\\Startup"),
        HKEY_LOCAL_MACHINE,
        "Startup (all users)",
        "machine",
    ));
    result.sort_by(|left, right| {
        left.location
            .cmp(&right.location)
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
    });
    Ok(result)
}

fn valid_name(name: &str) -> bool {
    let trimmed = name.trim();
    !trimmed.is_empty()
        && trimmed.chars().count() <= 260
        && !trimmed.chars().any(|value| value.is_control())
}

fn approved_path_for(location: &str) -> ApiResult<&'static str> {
    match location {
        "HKCU\\Run" => Ok(APPROVED_RUN),
        "HKLM\\Run" => Ok(APPROVED_RUN),
        "HKLM\\Run32" => Ok(APPROVED_RUN32),
        "Startup (user)" | "Startup (all users)" => Ok(APPROVED_FOLDER),
        _ => Err(ApiError::validation("Bilinmeyen başlangıç konumu.")),
    }
}

fn set_hkcu_approved(name: &str, location: &str, enabled: bool) -> ApiResult<()> {
    let path = approved_path_for(location)?;
    let root = RegKey::predef(HKEY_CURRENT_USER);
    let key = root
        .create_subkey_with_flags(path, KEY_READ | KEY_WRITE)
        .map(|(key, _)| key)
        .map_err(|error| ApiError::io(error.to_string()))?;
    if enabled {
        let _ = key.delete_value(name);
    } else {
        let bytes = vec![3u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        key.set_raw_value(
            name,
            &RegValue {
                bytes,
                vtype: RegType::REG_BINARY,
            },
        )
        .map_err(|error| ApiError::io(error.to_string()))?;
    }
    Ok(())
}

pub fn set_item(name: &str, location: &str, enabled: bool) -> ApiResult<ToolResult> {
    if !valid_name(name) {
        return Err(ApiError::validation("Geçersiz başlangıç öğesi adı."));
    }
    let approved = approved_path_for(location)?;
    let started = Instant::now();
    let user_scope = location == "HKCU\\Run" || location == "Startup (user)";
    if user_scope {
        set_hkcu_approved(name, location, enabled)?;
    } else {
        let script = if enabled {
            format!(
                "$path = 'Registry::HKEY_LOCAL_MACHINE\\{approved}'\nif (Test-Path -LiteralPath $path) {{ Remove-ItemProperty -LiteralPath $path -Name {name} -ErrorAction SilentlyContinue }}\n",
                approved = approved,
                name = quote_ps(name)
            )
        } else {
            format!(
                "$path = 'Registry::HKEY_LOCAL_MACHINE\\{approved}'\nNew-Item -Path $path -Force | Out-Null\n$bytes = [byte[]]@(3,0,0,0,0,0,0,0,0,0,0,0)\nNew-ItemProperty -LiteralPath $path -Name {name} -Value $bytes -PropertyType Binary -Force | Out-Null\n",
                approved = approved,
                name = quote_ps(name)
            )
        };
        run_script(&script, true, 120)?;
    }
    Ok(ToolResult::ok(
        "op.startup",
        format!("{name} -> {}", if enabled { "enabled" } else { "disabled" }),
        started.elapsed().as_millis() as u64,
    ))
}

pub fn services() -> ApiResult<Vec<WindowsService>> {
    let script = r#"
$items = @(Get-CimInstance Win32_Service -ErrorAction Stop | ForEach-Object {
  $delayed = $false
  if ($_.StartMode -eq 'Auto') {
    try {
      $key = "HKLM:\SYSTEM\CurrentControlSet\Services\$($_.Name)"
      $value = (Get-ItemProperty -LiteralPath $key -Name DelayedAutoStart -ErrorAction SilentlyContinue).DelayedAutoStart
      if ($value -eq 1) { $delayed = $true }
    } catch {}
  }
  $startup = 'Manual'
  if ($_.StartMode -eq 'Auto') { $startup = 'Automatic' }
  elseif ($_.StartMode -eq 'Disabled') { $startup = 'Disabled' }
  if ($delayed) { $startup = 'AutomaticDelayedStart' }
  [pscustomobject]@{
    name = $_.Name
    display_name = $_.DisplayName
    status = $_.State
    startup_type = $startup
    description = [string]$_.Description
  }
})
if ($items.Count -eq 0) { '[]' } else { $items | ConvertTo-Json -Depth 3 -Compress }
"#;
    let output = run_script(script, false, 180)?;
    let json = extract_json(&output)?;
    let value: Value = serde_json::from_str(&json).map_err(|error| {
        ApiError::new("parse_error", "Windows servisleri okunamadı.").with_detail(error.to_string())
    })?;
    let items: Vec<&Value> = match &value {
        Value::Array(values) => values.iter().collect(),
        Value::Object(_) => vec![&value],
        _ => Vec::new(),
    };
    Ok(items
        .into_iter()
        .filter_map(|item| {
            let name = item.get("name")?.as_str()?.trim();
            if name.is_empty() {
                return None;
            }
            Some(WindowsService {
                name: name.to_string(),
                display_name: item
                    .get("display_name")
                    .and_then(|value| value.as_str())
                    .unwrap_or(name)
                    .to_string(),
                status: item
                    .get("status")
                    .and_then(|value| value.as_str())
                    .unwrap_or("Unknown")
                    .to_string(),
                startup_type: item
                    .get("startup_type")
                    .and_then(|value| value.as_str())
                    .unwrap_or("Manual")
                    .to_string(),
                description: item
                    .get("description")
                    .and_then(|value| value.as_str())
                    .unwrap_or("")
                    .to_string(),
            })
        })
        .collect())
}

fn valid_service_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 256
        && name
            .chars()
            .all(|value| value.is_ascii_alphanumeric() || matches!(value, '_' | '.' | '-'))
}

pub fn control_service(name: &str, action: &str) -> ApiResult<ToolResult> {
    if !valid_service_name(name) {
        return Err(ApiError::validation("Geçersiz servis adı."));
    }
    let command = match action {
        "start" => format!("Start-Service -Name {} -ErrorAction Stop", quote_ps(name)),
        "stop" => format!(
            "Stop-Service -Name {} -Force -ErrorAction Stop",
            quote_ps(name)
        ),
        "restart" => format!(
            "Restart-Service -Name {} -Force -ErrorAction Stop",
            quote_ps(name)
        ),
        _ => return Err(ApiError::validation("Geçersiz servis işlemi.")),
    };
    let started = Instant::now();
    let output = run_script(&command, true, 180)?;
    Ok(ToolResult::ok(
        "op.service",
        if output.trim().is_empty() {
            format!("{name}: {action}")
        } else {
            output
        },
        started.elapsed().as_millis() as u64,
    ))
}

pub fn set_service_startup(name: &str, startup_type: &str) -> ApiResult<ToolResult> {
    if !valid_service_name(name) {
        return Err(ApiError::validation("Geçersiz servis adı."));
    }
    let script = match startup_type {
        "Automatic" | "Manual" | "Disabled" => format!(
            "Set-Service -Name {} -StartupType {} -ErrorAction Stop\n",
            quote_ps(name),
            startup_type
        ),
        "AutomaticDelayedStart" => format!(
            "& sc.exe config {} start= delayed-auto | Out-Null\nif ($LASTEXITCODE -ne 0) {{ throw 'Servis başlangıç türü değiştirilemedi.' }}\n",
            quote_ps(name)
        ),
        _ => return Err(ApiError::validation("Geçersiz başlangıç türü.")),
    };
    let started = Instant::now();
    let output = run_script(&script, true, 180)?;
    Ok(ToolResult::ok(
        "op.service_startup",
        if output.trim().is_empty() {
            format!("{name}: {startup_type}")
        } else {
            output
        },
        started.elapsed().as_millis() as u64,
    ))
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct StartupCounts {
    pub total: usize,
    pub enabled: usize,
}

pub fn counts() -> StartupCounts {
    let items = items().unwrap_or_default();
    StartupCounts {
        total: items.len(),
        enabled: items.iter().filter(|item| item.enabled).count(),
    }
}
