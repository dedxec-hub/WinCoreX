use crate::error::{ApiError, ApiResult};
use crate::powershell::{quote_ps, run_script};
use crate::storage::{RollbackAction, Storage};
use crate::types::ToolResult;
use std::time::Instant;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
use winreg::RegKey;

const VISUAL_KEYS: [&str; 3] = [
    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VisualEffects",
    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced",
    "Control Panel\\Desktop",
];

const GAME_KEYS: [&str; 3] = [
    "Software\\Microsoft\\GameBar",
    "System\\GameConfigStore",
    "Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR",
];

fn export_keys(storage: &Storage, id: &str, keys: &[&str], tag: &str) -> ApiResult<Vec<String>> {
    let mut files = Vec::new();
    let mut script = String::new();
    for (index, key) in keys.iter().enumerate() {
        let path = storage.backup_file(id, &format!("{tag}{index}.reg"));
        files.push(path.to_string_lossy().to_string());
        script.push_str(&format!(
            "& reg.exe export {} {} /y | Out-Null\nif ($LASTEXITCODE -ne 0) {{ throw 'Registry backup failed.' }}\n",
            quote_ps(key),
            quote_ps(&path.to_string_lossy())
        ));
    }
    run_script(&script, false, 90)?;
    Ok(files)
}

fn hkcu_key(path: &str) -> ApiResult<RegKey> {
    RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey_with_flags(path, KEY_READ | KEY_WRITE)
        .map(|(key, _)| key)
        .map_err(|error| ApiError::io(error.to_string()))
}

fn set_dword(path: &str, name: &str, value: u32) -> ApiResult<()> {
    hkcu_key(path)?
        .set_value(name, &value)
        .map_err(|error| ApiError::io(error.to_string()))
}

fn set_string(path: &str, name: &str, value: &str) -> ApiResult<()> {
    hkcu_key(path)?
        .set_value(name, &value)
        .map_err(|error| ApiError::io(error.to_string()))
}

fn broadcast_visual_effects(enabled: bool) -> ApiResult<()> {
    use windows_sys::Win32::UI::WindowsAndMessaging::SystemParametersInfoW;
    const SPI_SETUIEFFECTS: u32 = 0x103F;
    const SPIF_UPDATEINIFILE: u32 = 0x0001;
    const SPIF_SENDCHANGE: u32 = 0x0002;
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_SETUIEFFECTS as u32,
            if enabled { 1 } else { 0 },
            std::ptr::null_mut(),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    };
    if ok == 0 {
        return Err(ApiError::new(
            "settings_error",
            "Görsel efekt değişikliği Windows tarafından uygulanamadı.",
        ));
    }
    Ok(())
}

pub fn visual_mode() -> ApiResult<String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(key) = hkcu.open_subkey_with_flags(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VisualEffects",
        KEY_READ,
    ) else {
        return Ok("default".to_string());
    };
    let value: u32 = key.get_value("VisualFXSetting").unwrap_or(0);
    Ok(match value {
        1 => "quality".to_string(),
        2 => "performance".to_string(),
        3 => "custom".to_string(),
        _ => "default".to_string(),
    })
}

pub fn apply_visual(
    storage: &Storage,
    mode: &str,
    backup: bool,
    history_id: &str,
) -> ApiResult<(ToolResult, Option<RollbackAction>)> {
    if !matches!(mode, "default" | "performance" | "quality") {
        return Err(ApiError::validation("Desteklenmeyen görsel efekt profili."));
    }
    let files = if backup {
        Some(export_keys(storage, history_id, &VISUAL_KEYS, "visual")?)
    } else {
        None
    };
    let started = Instant::now();
    let value = match mode {
        "performance" => 2u32,
        "quality" => 1u32,
        _ => 0u32,
    };
    set_dword(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VisualEffects",
        "VisualFXSetting",
        value,
    )?;
    let advanced = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced";
    let desktop = "Control Panel\\Desktop";
    if mode == "performance" {
        set_dword(advanced, "TaskbarAnimations", 0)?;
        set_dword(advanced, "ListviewAlphaSelect", 0)?;
        set_dword(advanced, "ListviewShadow", 0)?;
        set_string(desktop, "DragFullWindows", "0")?;
        set_string(desktop, "MenuShowDelay", "0")?;
        broadcast_visual_effects(false)?;
    } else {
        set_dword(advanced, "TaskbarAnimations", 1)?;
        set_dword(advanced, "ListviewAlphaSelect", 1)?;
        set_dword(advanced, "ListviewShadow", 1)?;
        set_string(desktop, "DragFullWindows", "1")?;
        set_string(desktop, "MenuShowDelay", "400")?;
        broadcast_visual_effects(true)?;
    }
    let output = match mode {
        "performance" => "Görsel efektler performans için ayarlandı.".to_string(),
        "quality" => "Görsel efektler en iyi görünüm için ayarlandı.".to_string(),
        _ => "Windows varsayılan görsel efektleri geri yüklendi.".to_string(),
    };
    Ok((
        ToolResult::ok(
            "op.visual_effects",
            output,
            started.elapsed().as_millis() as u64,
        ),
        files.map(|files| RollbackAction::RegistryFiles {
            files,
            admin: false,
            reboot: false,
        }),
    ))
}

pub fn game_mode() -> ApiResult<bool> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let value = hkcu
        .open_subkey_with_flags("Software\\Microsoft\\GameBar", KEY_READ)
        .ok()
        .and_then(|key| key.get_value::<u32, _>("AutoGameModeEnabled").ok())
        .unwrap_or(1);
    Ok(value != 0)
}

pub fn apply_game_mode(
    storage: &Storage,
    enabled: bool,
    backup: bool,
    history_id: &str,
) -> ApiResult<(ToolResult, Option<RollbackAction>)> {
    let files = if backup {
        Some(export_keys(storage, history_id, &GAME_KEYS, "game")?)
    } else {
        None
    };
    let started = Instant::now();
    // Game mode is about prioritising the game. Background capture is the
    // opposite of that, so enabling the profile always turns Game DVR capture
    // off while disabling the profile restores the Windows defaults.
    let game = if enabled { 1 } else { 0 };
    let capture = if enabled { 0 } else { 1 };
    set_dword("Software\\Microsoft\\GameBar", "AutoGameModeEnabled", game)?;
    set_dword("Software\\Microsoft\\GameBar", "AllowAutoGameMode", game)?;
    set_dword("System\\GameConfigStore", "GameDVR_Enabled", capture)?;
    set_dword(
        "Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR",
        "AppCaptureEnabled",
        capture,
    )?;
    set_dword(
        "Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR",
        "HistoricalCaptureEnabled",
        0,
    )?;
    let output = if enabled {
        "Oyun modu etkinleştirildi; oyun çubuğu arka plan kaydı kapatıldı.".to_string()
    } else {
        "Oyun modu kapatıldı; Windows varsayılan oyun ayarları geri yüklendi.".to_string()
    };
    Ok((
        ToolResult::ok("op.game_mode", output, started.elapsed().as_millis() as u64),
        files.map(|files| RollbackAction::RegistryFiles {
            files,
            admin: false,
            reboot: false,
        }),
    ))
}
