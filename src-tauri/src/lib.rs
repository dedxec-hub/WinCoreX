#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cleanup;
mod error;
mod icon;
mod operation;
pub mod powershell;
mod storage;
mod system;
mod types;

use crate::error::{ApiError, ApiResult};
use crate::operation::{OperationGuard, OperationKind, OperationManager, OperationSnapshot};
use crate::storage::{AppPreferences, HistoryEntry, Storage};
use crate::system::{MemoryInfo, SystemMonitor, SystemSnapshot};
use crate::types::{ProcessInfo, UpdaterConfig};
use tauri::menu::{MenuBuilder, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, State, WindowEvent};
use wincorex_lite_dpi::{DpiConfig, Zapret2Motor};

/// Default update feed compiled into the binary. `AppPreferences.update_endpoint`
/// can override it at runtime, but only with an HTTPS URL.
const DEFAULT_UPDATE_ENDPOINT: &str =
    "https://github.com/dedxec-hub/WinCoreX/releases/latest/latest-lite.json";

/// Upper bound on PIDs pulled from `EnumProcesses` in one scan. A healthy
/// desktop sits at 150-350; 8192 leaves headroom for a heavy server session
/// without letting a pathological PID table drive the allocation.
const MAX_PROCESS_IDS: usize = 8192;

/// Maximum length of an executable path returned by `QueryFullProcessImageNameW`.
const MAX_PROCESS_PATH: usize = 1024;

pub struct AppState {
    pub storage: Storage,
    pub monitor: SystemMonitor,
    pub dpi_motor: Zapret2Motor,
    pub operations: OperationManager,
}

impl AppState {
    fn begin(&self, kind: OperationKind) -> ApiResult<OperationGuard<'_>> {
        self.operations.begin(kind)
    }

    fn language(&self) -> String {
        self.storage.preferences().language
    }
}

/// Pencereyi çalışma alanının sağ-alt köşesine, sağ kenardan 10 px içeride konumlandırır.
fn position_window_bottom_right(window: &tauri::WebviewWindow) -> ApiResult<()> {
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten())
        .ok_or_else(|| ApiError::new("state_error", "Ekran çalışma alanı bulunamadı."))?;
    let work_area = monitor.work_area();
    let size = window
        .inner_size()
        .map_err(|error| ApiError::new("state_error", error.to_string()))?;
    let x = work_area.position.x + work_area.size.width.saturating_sub(size.width) as i32 - 10;
    let y = work_area.position.y + work_area.size.height.saturating_sub(size.height) as i32;
    window
        .set_position(tauri::Position::Physical(tauri::PhysicalPosition { x, y }))
        .map_err(|error| ApiError::new("state_error", error.to_string()))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// System telemetry
// ---------------------------------------------------------------------------

#[tauri::command]
fn get_system_snapshot(state: State<AppState>) -> ApiResult<SystemSnapshot> {
    state.monitor.snapshot(state.storage.is_portable())
}

#[tauri::command]
fn get_memory_info() -> ApiResult<MemoryInfo> {
    system::memory_info()
}

#[tauri::command]
fn clean_memory(state: State<AppState>) -> ApiResult<MemoryInfo> {
    let guard = state.begin(OperationKind::MemoryTrim)?;
    match system::clean_memory() {
        Ok((info, _trimmed)) => {
            guard.mark_completed();
            Ok(info)
        }
        Err(error) => {
            guard.mark_failed(error.message.clone());
            Err(error)
        }
    }
}

// ---------------------------------------------------------------------------
// Processes
// ---------------------------------------------------------------------------

#[tauri::command]
fn list_running_processes() -> ApiResult<Vec<ProcessInfo>> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::ProcessStatus::{
        EnumProcesses, GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    let total_ram_bytes = system::memory_info().map(|info| info.total).unwrap_or(0);

    let mut pids = vec![0u32; 2048];
    let mut needed: u32 = 0;
    let mut ok = unsafe {
        EnumProcesses(
            pids.as_mut_ptr(),
            (pids.len() * std::mem::size_of::<u32>()) as u32,
            &mut needed,
        )
    };

    // `needed` >= buffer size means the list was truncated; grow once and retry.
    let needed_entries = needed as usize / std::mem::size_of::<u32>();
    if ok != 0 && needed_entries >= pids.len() {
        let target = needed_entries.saturating_add(256).min(MAX_PROCESS_IDS);
        pids.resize(target, 0);
        ok = unsafe {
            EnumProcesses(
                pids.as_mut_ptr(),
                (pids.len() * std::mem::size_of::<u32>()) as u32,
                &mut needed,
            )
        };
    }

    if ok == 0 {
        return Err(ApiError::new(
            "process_error",
            "Çalışan işlemler listelenemedi.",
        ));
    }

    let count = (needed as usize / std::mem::size_of::<u32>()).min(pids.len());
    let current_pid = std::process::id();
    let mut processes: Vec<ProcessInfo> = Vec::with_capacity(count);

    for &pid in &pids[..count] {
        // PID 0 is the idle process, 4 is System; neither exposes a user-mode
        // image path, and we never list ourselves.
        if pid == 0 || pid == 4 || pid == current_pid {
            continue;
        }

        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if handle.is_null() {
            continue;
        }

        let mut path_buf = vec![0u16; MAX_PROCESS_PATH];
        let mut path_len = path_buf.len() as u32;
        let name_ok =
            unsafe { QueryFullProcessImageNameW(handle, 0, path_buf.as_mut_ptr(), &mut path_len) };

        let mut counters: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
        counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        let memory_ok =
            unsafe { GetProcessMemoryInfo(handle, &mut counters as *mut _, counters.cb) };

        unsafe { CloseHandle(handle) };

        if name_ok == 0 || path_len == 0 {
            continue;
        }

        let full_path = String::from_utf16_lossy(&path_buf[..path_len as usize]);
        let name = full_path
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or(full_path.as_str())
            .to_string();
        if name.is_empty() {
            continue;
        }

        let working_set = if memory_ok != 0 {
            counters.WorkingSetSize as u64
        } else {
            0
        };
        let memory_mb = working_set as f64 / (1024.0 * 1024.0);
        let memory_percent = if total_ram_bytes > 0 {
            (working_set as f64 / total_ram_bytes as f64) * 100.0
        } else {
            0.0
        };

        processes.push(ProcessInfo {
            pid,
            name,
            memory_mb,
            memory_percent,
        });
    }

    processes.sort_by(|left, right| {
        right
            .memory_mb
            .partial_cmp(&left.memory_mb)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.name.cmp(&right.name))
    });
    processes.truncate(300);

    Ok(processes)
}

#[tauri::command]
fn kill_process(pid: u32) -> ApiResult<()> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};

    if pid == 0 || pid == 4 || pid == std::process::id() {
        return Err(ApiError::validation(
            "Bu işlem sonlandırılamaz: sistem veya uygulamanın kendisi.",
        ));
    }

    let handle = unsafe { OpenProcess(PROCESS_TERMINATE, 0, pid) };
    if handle.is_null() {
        return Err(ApiError::new(
            "process_error",
            format!("İşlem {pid} için erişim reddedildi. Yönetici izni gerekebilir."),
        ));
    }

    let result = unsafe { TerminateProcess(handle, 1) };
    unsafe { CloseHandle(handle) };

    if result == 0 {
        return Err(ApiError::new(
            "process_error",
            format!("İşlem {pid} sonlandırılamadı."),
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Preferences & preferences-backed state
// ---------------------------------------------------------------------------

#[tauri::command]
fn get_preferences(state: State<AppState>) -> AppPreferences {
    state.storage.preferences()
}

#[tauri::command]
fn save_preferences(
    state: State<AppState>,
    preferences: AppPreferences,
) -> ApiResult<AppPreferences> {
    let guard = state.begin(OperationKind::Preferences)?;
    match state.storage.save_preferences(preferences) {
        Ok(saved) => {
            guard.mark_completed();
            Ok(saved)
        }
        Err(error) => {
            guard.mark_failed(error.message.clone());
            Err(error)
        }
    }
}

// ---------------------------------------------------------------------------
// Cleanup
// ---------------------------------------------------------------------------

#[tauri::command]
fn get_cleanup_options() -> Vec<cleanup::CleanupOption> {
    cleanup::options()
}

#[tauri::command]
fn cleanup_dry_run(options: Vec<String>) -> ApiResult<cleanup::CleanupDryRun> {
    cleanup::dry_run(&options)
}

#[tauri::command]
fn run_cleanup(
    state: State<AppState>,
    options: Vec<String>,
    backup: bool,
    acknowledge_irreversible: bool,
) -> ApiResult<cleanup::CleanupResult> {
    let guard = state.begin(OperationKind::CleanupFilesystem)?;
    let language = state.language();
    let outcome = cleanup::perform(
        &options,
        backup,
        Some(state.storage.backups_dir()),
        &language,
        acknowledge_irreversible,
    );
    match outcome {
        Ok((result, rollback)) => {
            let entry = HistoryEntry::new(
                "CleanupFilesystem",
                "cleanup",
                result.summary.clone(),
                "attention",
            )
            .details(vec![format!(
                "{} dosya, {} atlandı, {} bayt",
                result.removed_files, result.skipped_files, result.freed_bytes
            )])
            .undoable(rollback.is_some());
            // History is informational; a failure to persist it must not hide a
            // completed cleanup from the caller.
            let _ = state.storage.record(entry, rollback);
            guard.mark_completed();
            Ok(result)
        }
        Err(error) => {
            guard.mark_failed(error.message.clone());
            Err(error)
        }
    }
}

// ---------------------------------------------------------------------------
// Startup entries & executable icons
// ---------------------------------------------------------------------------

#[tauri::command]
fn get_startup_entries() -> ApiResult<Vec<storage::StartupEntry>> {
    storage::startup_entries()
}

#[tauri::command]
fn set_startup_entry_enabled(
    state: State<AppState>,
    name: String,
    enabled: bool,
) -> ApiResult<Vec<storage::StartupEntry>> {
    let guard = state.begin(OperationKind::StartupRegistry)?;
    match storage::set_startup_entry_enabled(&name, enabled) {
        Ok(()) => {
            guard.mark_completed();
            storage::startup_entries()
        }
        Err(error) => {
            guard.mark_failed(error.message.clone());
            Err(error)
        }
    }
}

/// Extracts the icon embedded in an executable and returns it as
/// `data:image/png;base64,...`. `None` means the caller should draw its own
/// vector badge (missing file, no icon resource, monochrome icon).
#[tauri::command]
fn get_executable_icon(path: String) -> Option<String> {
    icon::executable_icon_data_uri(&path)
}

// ---------------------------------------------------------------------------
// Updater metadata, external links, window chrome, operations
// ---------------------------------------------------------------------------

#[tauri::command]
fn get_updater_config(state: State<AppState>) -> UpdaterConfig {
    let override_endpoint = state.storage.preferences().update_endpoint;
    let mut endpoints = Vec::new();
    let candidate = if override_endpoint.trim().is_empty() {
        DEFAULT_UPDATE_ENDPOINT.to_string()
    } else {
        override_endpoint.trim().to_string()
    };
    if !candidate.is_empty() {
        endpoints.push(candidate);
    }
    let secure = endpoints
        .iter()
        .all(|endpoint| storage::validate_https(endpoint).is_ok());
    UpdaterConfig {
        configured: !endpoints.is_empty() && secure,
        secure,
        current_version: env!("CARGO_PKG_VERSION").to_string(),
        endpoints,
    }
}

#[tauri::command]
fn open_external_url(url: String) -> ApiResult<()> {
    storage::validate_https(&url)?;
    std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", &url])
        .spawn()
        .map_err(|error| ApiError::io(error.to_string()))?;
    Ok(())
}

#[tauri::command]
fn window_minimize(window: tauri::WebviewWindow) -> ApiResult<()> {
    window
        .minimize()
        .map_err(|error| ApiError::new("window_error", error.to_string()))
}

#[tauri::command]
fn window_toggle_maximize(window: tauri::WebviewWindow) -> ApiResult<bool> {
    let maximized = window
        .is_maximized()
        .map_err(|error| ApiError::new("window_error", error.to_string()))?;
    if maximized {
        window
            .unmaximize()
            .map_err(|error| ApiError::new("window_error", error.to_string()))?;
    } else {
        window
            .maximize()
            .map_err(|error| ApiError::new("window_error", error.to_string()))?;
    }
    Ok(!maximized)
}

#[tauri::command]
fn window_close(window: tauri::WebviewWindow) -> ApiResult<()> {
    window
        .close()
        .map_err(|error| ApiError::new("window_error", error.to_string()))
}

#[tauri::command]
fn window_hide(window: tauri::WebviewWindow) -> ApiResult<()> {
    window
        .hide()
        .map_err(|error| ApiError::new("window_error", error.to_string()))
}

fn tray_menu_text(language: &str, show: bool, clean: bool) -> (String, String, String) {
    let turkish = language.eq_ignore_ascii_case("tr");
    let show_text = if turkish {
        if show {
            "Gizle"
        } else {
            "Göster"
        }
    } else {
        if show {
            "Hide"
        } else {
            "Show"
        }
    };
    let clean_text = if turkish {
        if clean {
            "RAM Belleğini Temizle (çalışıyor)"
        } else {
            "RAM Belleğini Temizle"
        }
    } else {
        if clean {
            "Clean RAM Memory (working)"
        } else {
            "Clean RAM Memory"
        }
    };
    let quit_text = if turkish { "Çıkış" } else { "Exit" };
    (
        show_text.to_string(),
        clean_text.to_string(),
        quit_text.to_string(),
    )
}

fn tray_show_or_hide(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if window.is_visible().unwrap_or(false) {
            let _ = window.hide();
        } else {
            let _ = window.show();
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
    }
}

fn should_hide_on_close(app: &tauri::AppHandle) -> bool {
    app.try_state::<AppState>()
        .map(|state| {
            let preferences = state.storage.preferences();
            preferences.minimize_to_tray || preferences.close_to_tray
        })
        .unwrap_or(false)
}

fn tray_clean_memory(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.emit("tray-clean-memory", ());
    } else if let Some(state) = app.try_state::<AppState>() {
        let _ = crate::system::clean_memory();
        let _ = state.monitor.snapshot(false);
    }
}

#[tauri::command]
fn window_set_always_on_top(window: tauri::WebviewWindow, enabled: bool) -> ApiResult<()> {
    window
        .set_always_on_top(enabled)
        .map_err(|error| ApiError::new("window_error", error.to_string()))
}

#[tauri::command]
fn get_operations(state: State<AppState>) -> Vec<OperationSnapshot> {
    state.operations.get_operations()
}

// ---------------------------------------------------------------------------

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
            }
        }))
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let storage = Storage::new(app.handle())
                .map_err(|error| Box::<dyn std::error::Error>::from(error.message))?;
            let monitor = SystemMonitor::default();
            monitor.prime();
            let language = storage.preferences().language.clone();
            let state = AppState {
                storage,
                monitor,
                dpi_motor: Zapret2Motor::new(DpiConfig::new()),
                operations: OperationManager::new(),
            };
            app.manage(state);

            if let Some(window) = app.get_webview_window("main") {
                let _ = position_window_bottom_right(&window);
                let always_on_top = app.state::<AppState>().storage.preferences().always_on_top;
                let _ = window.set_always_on_top(always_on_top);
            }

            let (show_text, clean_text, quit_text) = tray_menu_text(&language, true, false);
            let show_item = MenuItem::with_id(app, "tray_toggle", show_text, true, None::<&str>)?;
            let clean_item = MenuItem::with_id(app, "tray_clean", clean_text, true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "tray_quit", quit_text, true, None::<&str>)?;
            let menu = MenuBuilder::new(app)
                .item(&show_item)
                .item(&clean_item)
                .separator()
                .item(&quit_item)
                .build()?;

            TrayIconBuilder::with_id("main")
                .icon(app.default_window_icon().cloned().ok_or_else(|| {
                    Box::<dyn std::error::Error>::from("missing default window icon")
                })?)
                .tooltip("WinCore X Lite")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "tray_toggle" => tray_show_or_hide(app),
                    "tray_clean" => tray_clean_memory(app),
                    "tray_quit" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.destroy();
                        }
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|_tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        tray_show_or_hide(_tray.app_handle());
                    }
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" && should_hide_on_close(window.app_handle()) {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_system_snapshot,
            get_memory_info,
            clean_memory,
            list_running_processes,
            kill_process,
            get_preferences,
            save_preferences,
            get_cleanup_options,
            cleanup_dry_run,
            run_cleanup,
            get_startup_entries,
            set_startup_entry_enabled,
            get_executable_icon,
            get_updater_config,
            open_external_url,
            window_minimize,
            window_toggle_maximize,
            window_close,
            window_hide,
            window_set_always_on_top,
            get_operations,
        ])
        .run(tauri::generate_context!())
        .expect("error while running WinCore X Lite");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_running_processes_with_real_names_and_memory() {
        let processes = list_running_processes().expect("enumerate processes");
        assert!(
            !processes.is_empty(),
            "expected at least one running process on a live system"
        );
        assert!(
            processes
                .iter()
                .any(|process| process.name.to_lowercase().ends_with(".exe")),
            "process names must be executable file names"
        );
        assert!(processes
            .iter()
            .all(|process| !process.name.trim().is_empty()));
        assert!(processes.iter().any(|process| process.memory_mb > 0.0));
        assert!(
            processes
                .windows(2)
                .all(|pair| pair[0].memory_mb >= pair[1].memory_mb),
            "rows must be sorted by memory descending"
        );
    }

    #[test]
    fn process_info_serializes_expected_json_contract() {
        let value = serde_json::to_value(ProcessInfo {
            pid: 1234,
            name: "demo.exe".to_string(),
            memory_mb: 42.5,
            memory_percent: 0.25,
        })
        .expect("serialize process info");
        let object = value.as_object().expect("object");
        for key in ["pid", "name", "memory_mb", "memory_percent"] {
            assert!(object.contains_key(key), "missing field {key}");
        }
    }
}
