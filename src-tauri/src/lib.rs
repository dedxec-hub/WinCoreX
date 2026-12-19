#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apps;
mod cleanup;
mod deep_clean;
mod defender;
mod dns;
mod dpi;
mod error;
mod external;
mod firewall;
mod history;
mod network;
mod operations;
mod personalization;
mod powershell;
mod privacy;
mod smart;
#[allow(dead_code)]
mod startup;
mod startup_features;
mod storage;
mod system;
mod tools;
mod tweaks;
mod types;
mod updates;
mod window;
mod winget;

use crate::error::{ApiError, ApiResult};
use crate::storage::{AppPreferences, AutoRamSettings, HistoryEntry, Storage, DEFAULT_RETENTION_DAYS};
use crate::system::{MemoryInfo, SystemInfo, SystemMonitor, SystemSnapshot};
use crate::deep_clean::{get_browser_cache_scan, get_windows_update_cache_scan, flush_dns_cache, empty_recycle_bin};
use crate::types::ToolResult;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager, State, WindowEvent,
};
use tauri_plugin_notification::NotificationExt;

pub struct AppState {
    pub storage: Storage,
    pub monitor: SystemMonitor,
    pub last_auto_ram_clean: Option<std::time::Instant>,
    operations: operations::OperationManager,
}

impl AppState {
    fn language(&self) -> String {
        self.storage.preferences().language
    }
}

fn tray_clean_label(language: &str) -> &'static str {
    if language.eq_ignore_ascii_case("en") {
        "Clean Memory"
    } else {
        "Belleği Temizle"
    }
}

/// Handle to the tray "clean memory" entry so its label can follow the
/// active UI language without rebuilding the whole tray menu.
struct TrayMenuState {
    clean_memory: std::sync::Mutex<Option<MenuItem<tauri::Wry>>>,
}

impl TrayMenuState {
    fn new() -> Self {
        Self {
            clean_memory: std::sync::Mutex::new(None),
        }
    }

    fn set_language(&self, language: &str) {
        if let Ok(slot) = self.clean_memory.lock() {
            if let Some(item) = slot.as_ref() {
                let _ = item.set_text(tray_clean_label(language));
            }
        }
    }
}

/// Background RAM cleanup fired from the tray menu. Runs off the UI thread,
/// never shows or focuses the main window, and reports the result through a
/// native notification.
fn run_tray_clean_memory(app: &tauri::AppHandle) {
    use tauri_plugin_notification::NotificationExt;

    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let english = state.language().eq_ignore_ascii_case("en");

    let operation =
        match state
            .operations
            .begin(&["memory:working_sets"], "RAM temizleniyor", true)
        {
            Ok(operation) => operation,
            Err(_) => {
                let body = if english {
                    "Another operation is running. Try again in a moment."
                } else {
                    "Başka bir işlem sürüyor. Birazdan tekrar deneyin."
                };
                let _ = app
                    .notification()
                    .builder()
                    .title("WinCore X")
                    .body(body)
                    .show();
                return;
            }
        };

    let before_free = system::memory_info().map(|info| info.free).unwrap_or(0);
    let result = system::clean_memory();
    // Release the operation lock before notifying so the window can start work.
    drop(operation);

    match result {
        Ok((memory, trimmed)) => {
            let freed = memory.free.saturating_sub(before_free);
            let freed_mb = freed as f64 / (1024.0 * 1024.0);
            let body = if english {
                format!("{freed_mb:.0} MB RAM freed · {trimmed} processes trimmed")
            } else {
                format!("{freed_mb:.0} MB RAM boşaltıldı · {trimmed} işlem temizlendi")
            };
            let entry = HistoryEntry::new(
                "op.memory_clean",
                "system",
                format!("Working sets trimmed ({trimmed} processes)"),
                "safe",
            )
            .details(vec![
                format!("trimmed_processes={trimmed}"),
                format!("free_bytes={}", memory.free),
                "source=tray".to_string(),
            ]);
            let _ = state.storage.record(entry, None);
            let _ = app.emit("memory-cleaned", &memory);
            let _ = app
                .notification()
                .builder()
                .title("WinCore X")
                .body(body)
                .show();
        }
        Err(error) => {
            let body = if english {
                format!("Memory cleanup failed: {}", error.message)
            } else {
                format!("Bellek temizliği başarısız: {}", error.message)
            };
            let _ = app
                .notification()
                .builder()
                .title("WinCore X")
                .body(body)
                .show();
        }
    }
}

fn setup_tray(app: &tauri::AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let language = app
        .try_state::<AppState>()
        .map(|state| state.language())
        .unwrap_or_else(|| "tr".to_string());
    let show = MenuItem::with_id(app, "show", "WinCore X", true, None::<&str>)?;
    let clean_memory =
        MenuItem::with_id(app, "clean_memory", tray_clean_label(&language), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Çıkış", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &clean_memory, &quit])?;
    if let Some(tray_state) = app.try_state::<TrayMenuState>() {
        if let Ok(mut slot) = tray_state.clean_memory.lock() {
            *slot = Some(clean_memory);
        }
    }
    let mut builder = TrayIconBuilder::with_id("main")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("WinCore X")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.unminimize();
                    let _ = window.set_focus();
                }
            }
            "clean_memory" => {
                // Keep the tray responsive: trim working sets on a worker thread.
                let handle = app.clone();
                std::thread::spawn(move || run_tray_clean_memory(&handle));
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.unminimize();
                    let _ = window.set_focus();
                }
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let storage =
                Storage::new(app.handle()).map_err(|error| std::io::Error::other(error.message))?;
            let preferences = storage.preferences();
            // Best-effort quarantine retention: prune cleanup backups older than
            // the window. Never fatal; failures are logged and the app keeps
            // running.
            let prune = storage.prune_expired_cleanup_backups(DEFAULT_RETENTION_DAYS);
            if prune.pruned > 0 || !prune.errors.is_empty() || prune.busy {
                eprintln!(
                    "WinCore X cleanup retention: pruned={} kept={} busy={} errors={}",
                    prune.pruned,
                    prune.kept,
                    prune.busy,
                    prune.errors.len()
                );
            }
            app.manage(AppState {
                storage,
                monitor: SystemMonitor::default(),
                last_auto_ram_clean: None,
                operations: operations::OperationManager::default(),
            });
            app.manage(TrayMenuState::new());
            if let Some(state) = app.try_state::<AppState>() {
                state.monitor.prime();
            }
            setup_tray(app.handle())?;
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_always_on_top(preferences.always_on_top);
                let autostart = std::env::args().any(|arg| arg == "--autostart");
                if autostart && preferences.minimize_to_tray {
                    let _ = window.hide();
                }
            }

            // Background auto-RAM scheduler: check every 60 seconds
            let app_handle = app.handle().clone();
            std::thread::spawn(move || {
                let mut last_auto_ram_clean: Option<std::time::Instant> = None;
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(60));

                    let Some(app_state) = app_handle.try_state::<crate::AppState>() else {
                        continue;
                    };

                    let preferences = app_state.storage.preferences();
                    let enabled = preferences.auto_ram.enabled;

                    let memory = match crate::system::memory_info() {
                        Ok(m) => m,
                        Err(_) => continue,
                    };
                    let ram_pct = if memory.total > 0 {
                        memory.used as f64 / memory.total as f64 * 100.0
                    } else {
                        0.0
                    };
                    let threshold_pct = preferences.auto_ram.threshold_pct;
                    let interval_mins = preferences.auto_ram.interval_mins;

                    if !should_auto_clean_ram(enabled, ram_pct, threshold_pct, None, interval_mins.into()) {
                        continue;
                    }

                    // Perform EmptyWorkingSet cleanup
                    let cancel = std::sync::atomic::AtomicBool::new(false);
                    let Ok((cleaned_memory, _)) = crate::system::clean_memory_with(&cancel, |_| {}) else {
                        continue;
                    };

                    let freed = cleaned_memory.free.saturating_sub(
                        memory.free,
                    );
                    let freed_mb = freed as f64 / (1024.0 * 1024.0);

                    // Update last clean time
                    last_auto_ram_clean = Some(std::time::Instant::now());

                    // Emit event for UI sync
                    let _ = app_handle.emit("memory-cleaned", &cleaned_memory);

                    // Show notification if enabled
                    if preferences.auto_ram.notify {
                        let body = if preferences.language.eq_ignore_ascii_case("en") {
                            format!("{} MB RAM freely trimmed via auto-scheduler", freed_mb)
                        } else {
                            format!("{} MB RAM otomically temizlendi", freed_mb)
                        };
                        let _ = app_handle
                            .notification()
                            .builder()
                            .title("WinCore X")
                            .body(&body)
                            .show();
                    }
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() != "main" {
                    return;
                }
                let app = window.app_handle();
                if let Some(state) = app.try_state::<AppState>() {
                    if state.storage.preferences().close_to_tray {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_system_snapshot,
            get_memory_info,
            get_preferences,
            save_preferences,
            get_history,
            rollback_history,
            rollback_all_history,
            create_restore_point,
            analyze_smart,
            apply_smart_actions,
            get_cleanup_options,
            run_cleanup,
            cleanup_dry_run,
            clean_memory,
            empty_working_sets,
            get_dns_info,
            set_dns,
            restore_dns,
            get_visual_effects,
            get_game_mode,
            set_visual_effects,
            set_game_mode,
            optimize_network,
            reset_network,
            get_firewall_status,
            set_firewall,
            reset_firewall,
            get_firewall_rules,
            add_firewall_rule,
            remove_firewall_rule,
            get_defender_status,
            set_defender,
            run_defender_scan,
            open_windows_security,
            reset_defender,
            check_winget_updates,
            upgrade_winget_packages,
            launch_external_tool,
            run_system_tool,
            get_system_info,
            get_startup_items,
            set_startup_item,
            get_services,
            control_service,
            set_service_startup,
            get_dpi_status,
            get_dpi_config,
            save_dpi_config,
            get_dpi_strategies,
            get_dpi_lists,
            save_dpi_lists,
            seed_dpi_hostlist,
            get_dpi_logs,
            clear_dpi_logs,
            install_dpi_service,
            remove_dpi_service,
            start_dpi,
            stop_dpi,
            restart_dpi,
            set_dpi_engine,
            cleanup_dpi,
            set_dpi_startup,
            install_dpi_driver,
            remove_dpi_driver,
            check_dpi_connectivity,
            run_dpi_blockcheck,
            get_personalization,
            set_personalization,
            get_privacy,
            set_privacy,
            get_appx_inventory,
            remove_appx,
            open_store_for_package,
            relaunch_as_admin,
            get_updater_config,
            open_external_url,
            window_minimize,
            window_toggle_maximize,
            window_close,
            window_set_always_on_top,
            get_active_operations,
            cancel_operation,
            get_auto_ram_settings,
            set_auto_ram_settings,
            get_browser_cache_scan,
            get_windows_update_cache_scan,
            flush_dns_cache,
            empty_recycle_bin,
        ])
        .run(tauri::generate_context!())
        .expect("WinCore X başlatılamadı");
}

#[tauri::command(async)]
fn get_system_snapshot(state: State<'_, AppState>) -> ApiResult<SystemSnapshot> {
    state.monitor.snapshot(state.storage.is_portable())
}

#[tauri::command(async)]
fn get_memory_info() -> ApiResult<MemoryInfo> {
    system::memory_info()
}

#[tauri::command(async)]
fn get_active_operations(state: State<'_, AppState>) -> Vec<operations::ActiveOperation> {
    state.operations.active()
}

#[tauri::command(async)]
fn cancel_operation(id: String, state: State<'_, AppState>) -> ApiResult<()> {
    state.operations.cancel(&id)
}

#[tauri::command(async)]
fn get_preferences(state: State<'_, AppState>) -> AppPreferences {
    state.storage.preferences()
}

#[tauri::command(async)]
fn save_preferences(
    preferences: AppPreferences,
    state: State<'_, AppState>,
    window: tauri::Window,
) -> ApiResult<AppPreferences> {
    let _operation =
        state
            .operations
            .begin(&["storage:preferences"], "Ayarlar kaydediliyor", false)?;
    let saved = state.storage.save_preferences(preferences)?;
    let _ = window.set_always_on_top(saved.always_on_top);
    if let Some(tray_state) = window.app_handle().try_state::<TrayMenuState>() {
        tray_state.set_language(&saved.language);
    }
    Ok(saved)
}

#[tauri::command(async)]
fn get_history(state: State<'_, AppState>) -> Vec<HistoryEntry> {
    state.storage.history()
}

#[tauri::command(async)]
fn rollback_history(id: String, state: State<'_, AppState>) -> ApiResult<String> {
    let _operation =
        state
            .operations
            .begin(&["storage:rollback"], "Geçmiş geri yükleniyor", false)?;
    history::rollback_one(&state.storage, &id)
}

#[tauri::command(async)]
fn rollback_all_history(state: State<'_, AppState>) -> ApiResult<String> {
    let _operation =
        state
            .operations
            .begin(&["storage:rollback"], "Geçmiş geri yükleniyor", false)?;
    history::rollback_all(&state.storage)
}

#[tauri::command(async)]
fn create_restore_point(label: String, state: State<'_, AppState>) -> ApiResult<ToolResult> {
    let _operation = state.operations.begin(
        &["system:restore_point"],
        "Geri yükleme noktası oluşturuluyor",
        false,
    )?;
    let result = history::create_restore_point(&label)?;
    let entry = HistoryEntry::new(
        "op.restore_point",
        "system",
        format!("Restore point: {label}"),
        "safe",
    );
    state.storage.record(entry, None)?;
    Ok(result)
}

#[tauri::command(async)]
fn analyze_smart(state: State<'_, AppState>) -> ApiResult<smart::SmartAnalysis> {
    smart::analyze(&state.monitor, state.storage.is_portable())
}

#[tauri::command(async)]
fn apply_smart_actions(
    ids: Vec<String>,
    backup: bool,
    state: State<'_, AppState>,
) -> ApiResult<ToolResult> {
    let mut resources = Vec::new();
    for id in &ids {
        match id.as_str() {
            "temp_files" | "browser_cache" => resources.push("disk:cleanup".to_string()),
            "dns_cache" => resources.push("network:dns".to_string()),
            "memory_pressure" => resources.push("memory:working_sets".to_string()),
            "visual_effects" => resources.push("registry:visual_effects".to_string()),
            _ => resources.push("system:tweaks".to_string()),
        }
    }
    let _operation =
        state
            .operations
            .begin_owned(resources, "Akıllı sistem ayarları uygulanıyor", false)?;
    let language = state.language();
    smart::apply(
        &state.storage,
        &state.monitor,
        state.storage.is_portable(),
        &ids,
        backup,
        &language,
    )
}

#[tauri::command(async)]
fn get_cleanup_options() -> Vec<cleanup::CleanupOption> {
    cleanup::options()
}

#[tauri::command(async)]
fn run_cleanup(
    options: Vec<String>,
    backup: bool,
    acknowledge_irreversible: bool,
    state: State<'_, AppState>,
) -> ApiResult<cleanup::CleanupResult> {
    let mut resources = vec!["disk:cleanup".to_string()];
    if options.iter().any(|option| option == "dns_cache") {
        resources.push("network:dns".to_string());
    }
    let _operation =
        state
            .operations
            .begin_owned(resources, "Gereksiz dosyalar temizleniyor", false)?;
    let language = state.language();
    let risky = options.iter().any(|id| {
        id == "windows_update_cache" || id == "recycle_bin" || id == "delivery_optimization"
    });
    let entry = HistoryEntry::new(
        "op.cleanup",
        "cleanup",
        format!("Cleanup: {}", options.join(", ")),
        if risky { "attention" } else { "safe" },
    );
    let history_id = entry.id.clone();
    let backup_dir = if backup {
        Some(
            state
                .storage
                .backups_dir()
                .join(format!("{history_id}-cleanup")),
        )
    } else {
        None
    };

    let (result, rollback) = match cleanup::perform(
        &options,
        backup,
        backup_dir.as_deref(),
        &language,
        acknowledge_irreversible,
    ) {
        Ok(value) => value,
        Err(error) => {
            // A failed backup must not leave quarantined files behind. Restore
            // anything that was moved before returning the error.
            if let Some(dir) = &backup_dir {
                if let Some(parent) = dir.parent() {
                    let _ = cleanup::restore_files(&dir.to_string_lossy(), parent);
                }
            }
            return Err(error);
        }
    };

    let entry = entry.details(vec![
        format!("options={}", options.join(",")),
        format!("freed_bytes={}", result.freed_bytes),
        format!("removed_files={}", result.removed_files),
        format!("skipped_files={}", result.skipped_files),
        format!("backup={}", result.backup),
    ]);
    state.storage.record(entry, rollback)?;
    Ok(result)
}

#[tauri::command(async)]
fn cleanup_dry_run(options: Vec<String>) -> ApiResult<cleanup::CleanupDryRun> {
    cleanup::dry_run(&options)
}

#[tauri::command(async)]
fn clean_memory(state: State<'_, AppState>) -> ApiResult<MemoryInfo> {
    let operation = state
        .operations
        .begin(&["memory:working_sets"], "RAM temizleniyor", true)?;
    let (memory, trimmed) = system::clean_memory_with(operation.cancel_flag(), |progress| {
        operation.report_progress(progress);
    })?;
    let entry = HistoryEntry::new(
        "op.memory_clean",
        "system",
        format!("Working sets trimmed ({trimmed} processes)"),
        "safe",
    )
    .details(vec![
        format!("trimmed_processes={trimmed}"),
        format!("free_bytes={}", memory.free),
    ]);
    state.storage.record(entry, None)?;
    Ok(memory)
}

#[tauri::command(async)]
fn empty_working_sets(state: State<'_, AppState>) -> ApiResult<MemoryInfo> {
    let operation = state
        .operations
        .begin(&["memory:working_sets"], "RAM temizleniyor", true)?;
    let (memory, trimmed) = system::clean_memory_with(operation.cancel_flag(), |progress| {
        operation.report_progress(progress);
    })?;
    let entry = HistoryEntry::new(
        "op.memory_clean",
        "system",
        format!("Working sets trimmed ({trimmed} processes)"),
        "safe",
    )
    .details(vec![format!("trimmed_processes={trimmed}")]);
    state.storage.record(entry, None)?;
    Ok(memory)
}

#[tauri::command(async)]
fn get_dns_info() -> ApiResult<dns::DnsInfo> {
    dns::info()
}

#[tauri::command(async)]
fn set_dns(provider: String, backup: bool, state: State<'_, AppState>) -> ApiResult<ToolResult> {
    let _operation = state
        .operations
        .begin(&["network:dns"], "DNS ayarı değiştiriliyor", false)?;
    let outcome = dns::apply(&state.storage, &provider, backup)?;
    dns::record_history(&state.storage, &outcome, &provider)?;
    Ok(outcome.result)
}

#[tauri::command(async)]
fn restore_dns(state: State<'_, AppState>) -> ApiResult<ToolResult> {
    let _operation =
        state
            .operations
            .begin(&["network:dns"], "DNS ayarı geri yükleniyor", false)?;
    let (result, _) = dns::restore(&state.storage)?;
    Ok(result)
}

#[tauri::command(async)]
fn get_visual_effects() -> ApiResult<String> {
    tweaks::visual_mode()
}

#[tauri::command(async)]
fn get_game_mode() -> ApiResult<bool> {
    tweaks::game_mode()
}

#[tauri::command(async)]
fn set_visual_effects(
    mode: String,
    backup: bool,
    state: State<'_, AppState>,
) -> ApiResult<ToolResult> {
    let _operation = state.operations.begin(
        &["registry:visual_effects"],
        "Görsel efektler değiştiriliyor",
        false,
    )?;
    let entry = HistoryEntry::new(
        "op.visual_effects",
        "system",
        format!("Visual effects: {mode}"),
        "attention",
    );
    let history_id = entry.id.clone();
    let (result, rollback) = tweaks::apply_visual(&state.storage, &mode, backup, &history_id)?;
    state.storage.record(entry, rollback)?;
    Ok(result)
}

#[tauri::command(async)]
fn set_game_mode(enabled: bool, backup: bool, state: State<'_, AppState>) -> ApiResult<ToolResult> {
    let _operation =
        state
            .operations
            .begin(&["registry:game_mode"], "Oyun modu değiştiriliyor", false)?;
    let entry = HistoryEntry::new(
        "op.game_mode",
        "system",
        format!("Game mode: {enabled}"),
        "attention",
    );
    let history_id = entry.id.clone();
    let (result, rollback) = tweaks::apply_game_mode(&state.storage, enabled, backup, &history_id)?;
    state.storage.record(entry, rollback)?;
    Ok(result)
}

#[tauri::command(async)]
fn optimize_network(backup: bool, state: State<'_, AppState>) -> ApiResult<ToolResult> {
    let _operation =
        state
            .operations
            .begin(&["network:stack"], "Ağ ayarları optimize ediliyor", false)?;
    let (result, rollback) = network::optimize(&state.storage, backup, "network")?;
    let entry = HistoryEntry::new(
        "op.network_optimize",
        "network",
        "TCP parameters optimized",
        "attention",
    );
    state.storage.record(entry, rollback)?;
    Ok(result)
}

#[tauri::command(async)]
fn reset_network(mode: String, backup: bool, state: State<'_, AppState>) -> ApiResult<ToolResult> {
    let _operation =
        state
            .operations
            .begin(&["network:stack"], "Ağ ayarları sıfırlanıyor", false)?;
    let entry = HistoryEntry::new(
        if mode == "dns" {
            "op.dns_restore"
        } else {
            "op.network_reset"
        },
        "network",
        format!("Network reset: {mode}"),
        "critical",
    );
    let history_id = entry.id.clone();
    let (result, rollback) = network::reset(&state.storage, &mode, backup, &history_id)?;
    state.storage.record(entry, rollback)?;
    Ok(result)
}

#[tauri::command(async)]
fn get_firewall_status() -> ApiResult<firewall::FirewallStatus> {
    firewall::status()
}

#[tauri::command(async)]
fn set_firewall(
    profile: String,
    enabled: bool,
    backup: bool,
    state: State<'_, AppState>,
) -> ApiResult<ToolResult> {
    let _operation = state.operations.begin(
        &["firewall:configuration"],
        "Güvenlik duvarı değiştiriliyor",
        false,
    )?;
    let entry = HistoryEntry::new(
        "op.firewall",
        "security",
        format!("Firewall {profile}: {enabled}"),
        if enabled { "attention" } else { "critical" },
    );
    let history_id = entry.id.clone();
    let (result, rollback, details) =
        firewall::set_profile(&state.storage, &profile, enabled, backup, &history_id)?;
    let entry = entry.details(details);
    state.storage.record(entry, rollback)?;
    Ok(result)
}

#[tauri::command(async)]
fn reset_firewall(backup: bool, state: State<'_, AppState>) -> ApiResult<ToolResult> {
    let _operation = state.operations.begin(
        &["firewall:configuration"],
        "Güvenlik duvarı sıfırlanıyor",
        false,
    )?;
    let entry = HistoryEntry::new(
        "op.firewall_reset",
        "security",
        "Firewall reset to defaults",
        "critical",
    );
    let history_id = entry.id.clone();
    let (result, rollback, details) = firewall::reset(&state.storage, backup, &history_id)?;
    let entry = entry.details(details);
    state.storage.record(entry, rollback)?;
    Ok(result)
}

#[tauri::command(async)]
fn get_firewall_rules() -> ApiResult<Vec<firewall::FirewallRule>> {
    firewall::rules()
}

#[tauri::command(async)]
fn add_firewall_rule(
    name: String,
    direction: String,
    action: String,
    protocol: String,
    port: String,
    backup: bool,
    state: State<'_, AppState>,
) -> ApiResult<ToolResult> {
    let _operation = state.operations.begin(
        &["firewall:configuration"],
        "Güvenlik duvarı kuralı ekleniyor",
        false,
    )?;
    let entry = HistoryEntry::new(
        "op.firewall_rule",
        "security",
        format!("Firewall rule added: {name}"),
        "attention",
    );
    let history_id = entry.id.clone();
    let (result, rollback, details) = firewall::add_rule(
        &state.storage,
        &name,
        &direction,
        &action,
        &protocol,
        &port,
        backup,
        &history_id,
    )?;
    let entry = entry.details(details);
    state.storage.record(entry, rollback)?;
    Ok(result)
}

#[tauri::command(async)]
fn remove_firewall_rule(
    name: String,
    backup: bool,
    state: State<'_, AppState>,
) -> ApiResult<ToolResult> {
    let _operation = state.operations.begin(
        &["firewall:configuration"],
        "Güvenlik duvarı kuralı kaldırılıyor",
        false,
    )?;
    let entry = HistoryEntry::new(
        "op.firewall_rule",
        "security",
        format!("Firewall rule removed: {name}"),
        "attention",
    );
    let history_id = entry.id.clone();
    let (result, rollback, details) =
        firewall::remove_rule(&state.storage, &name, backup, &history_id)?;
    let entry = entry.details(details);
    state.storage.record(entry, rollback)?;
    Ok(result)
}

#[tauri::command(async)]
fn get_defender_status() -> ApiResult<defender::DefenderStatus> {
    defender::status()
}

#[tauri::command(async)]
fn set_defender(
    feature: String,
    enabled: bool,
    backup: bool,
    state: State<'_, AppState>,
) -> ApiResult<ToolResult> {
    let _operation = state.operations.begin(
        &["defender:configuration"],
        "Defender ayarı değiştiriliyor",
        false,
    )?;
    let entry = HistoryEntry::new(
        "op.defender",
        "security",
        format!("Defender {feature}: {enabled}"),
        if feature == "realtime" && !enabled {
            "critical"
        } else {
            "attention"
        },
    );
    let history_id = entry.id.clone();
    let (result, rollback, details) =
        defender::set_feature(&state.storage, &feature, enabled, backup, &history_id)?;
    let entry = entry.details(details);
    state.storage.record(entry, rollback)?;
    Ok(result)
}

#[tauri::command(async)]
fn run_defender_scan(scan_type: String, state: State<'_, AppState>) -> ApiResult<ToolResult> {
    let _operation =
        state
            .operations
            .begin(&["defender:scan"], "Defender taraması çalışıyor", false)?;
    let result = defender::scan(&scan_type)?;
    let entry = HistoryEntry::new(
        "op.defender",
        "security",
        format!("Defender scan: {scan_type}"),
        "safe",
    );
    state.storage.record(entry, None)?;
    Ok(result)
}

#[tauri::command(async)]
fn open_windows_security() -> ApiResult<()> {
    defender::open_security()
}

#[tauri::command(async)]
fn reset_defender(backup: bool, state: State<'_, AppState>) -> ApiResult<ToolResult> {
    let _operation = state.operations.begin(
        &["defender:configuration"],
        "Defender ayarları geri yükleniyor",
        false,
    )?;
    let entry = HistoryEntry::new(
        "op.defender_reset",
        "security",
        "Defender defaults restored",
        "attention",
    );
    let history_id = entry.id.clone();
    let (result, rollback, details) = defender::reset(&state.storage, backup, &history_id)?;
    let entry = entry.details(details);
    state.storage.record(entry, rollback)?;
    Ok(result)
}

#[tauri::command(async)]
fn check_winget_updates() -> ApiResult<winget::WingetUpdates> {
    winget::check()
}

#[tauri::command(async)]
fn upgrade_winget_packages(ids: Vec<String>, state: State<'_, AppState>) -> ApiResult<ToolResult> {
    let _operation = state.operations.begin(
        &["package-manager:winget"],
        "Uygulamalar güncelleniyor",
        false,
    )?;
    let result = winget::upgrade(&ids)?;
    let entry = HistoryEntry::new(
        "op.winget_upgrade",
        "system",
        format!("Winget upgrade: {} packages", ids.len()),
        "attention",
    )
    .details(ids);
    state.storage.record(entry, None)?;
    Ok(result)
}

#[tauri::command(async)]
fn launch_external_tool(id: String, state: State<'_, AppState>) -> ApiResult<ToolResult> {
    let resource = format!("process:external-tool:{}", id.to_lowercase());
    let _operation = state
        .operations
        .begin_owned([resource], "Harici araç başlatılıyor", false)?;
    let result = external::launch(&id, state.storage.data_dir())?;
    let entry = HistoryEntry::new(
        "op.external_tool",
        "system",
        format!("External tool: {id}"),
        "critical",
    );
    state.storage.record(entry, None)?;
    Ok(result)
}

#[tauri::command(async)]
fn run_system_tool(id: String, state: State<'_, AppState>) -> ApiResult<ToolResult> {
    let resource = format!("process:system-tool:{}", id.to_lowercase());
    let _operation =
        state
            .operations
            .begin_owned([resource], "Sistem aracı çalıştırılıyor", false)?;
    let result = tools::run(&id)?;
    let risk = if id == "sfc" || id == "dism" {
        "attention"
    } else {
        "safe"
    };
    let entry = HistoryEntry::new(result.title.clone(), "system", format!("Tool: {id}"), risk)
        .details(vec![id]);
    state.storage.record(entry, None)?;
    Ok(result)
}

#[tauri::command(async)]
fn get_system_info() -> ApiResult<SystemInfo> {
    system::system_info()
}

#[tauri::command(async)]
fn get_startup_items() -> ApiResult<Vec<startup_features::StartupItem>> {
    startup_features::items()
}

#[tauri::command(async)]
fn set_startup_item(
    name: String,
    location: String,
    enabled: bool,
    state: State<'_, AppState>,
) -> ApiResult<ToolResult> {
    let resource = format!(
        "startup:{}:{}",
        location.to_lowercase(),
        name.to_lowercase()
    );
    let _operation =
        state
            .operations
            .begin_owned([resource], "Başlangıç öğesi değiştiriliyor", false)?;
    let result = startup_features::set_item(&name, &location, enabled)?;
    let entry = HistoryEntry::new(
        "op.startup",
        "system",
        format!("Startup {name}: {enabled}"),
        "attention",
    )
    .details(vec![format!("location={location}")]);
    state.storage.record(entry, None)?;
    Ok(result)
}

#[tauri::command(async)]
fn get_services() -> ApiResult<Vec<startup_features::WindowsService>> {
    startup_features::services()
}

#[tauri::command(async)]
fn control_service(
    name: String,
    action: String,
    state: State<'_, AppState>,
) -> ApiResult<ToolResult> {
    let resource = format!("service:{}", name.to_lowercase());
    let _operation =
        state
            .operations
            .begin_owned([resource], "Windows servisi yönetiliyor", false)?;
    let result = startup_features::control_service(&name, &action)?;
    let entry = HistoryEntry::new(
        "op.service",
        "system",
        format!("Service {name}: {action}"),
        if action == "stop" {
            "attention"
        } else {
            "safe"
        },
    );
    state.storage.record(entry, None)?;
    Ok(result)
}

#[tauri::command(async)]
fn set_service_startup(
    name: String,
    startup_type: String,
    state: State<'_, AppState>,
) -> ApiResult<ToolResult> {
    let resource = format!("service:{}", name.to_lowercase());
    let _operation =
        state
            .operations
            .begin_owned([resource], "Servis başlangıcı değiştiriliyor", false)?;
    let result = startup_features::set_service_startup(&name, &startup_type)?;
    let entry = HistoryEntry::new(
        "op.service_startup",
        "system",
        format!("Service {name}: {startup_type}"),
        "attention",
    );
    state.storage.record(entry, None)?;
    Ok(result)
}

fn track_dpi<T>(
    state: &State<'_, AppState>,
    operation: &str,
    result: ApiResult<T>,
) -> ApiResult<T> {
    if let Err(error) = &result {
        dpi::log_failure(&state.storage, operation, error);
    }
    result
}

#[tauri::command(async)]
fn get_dpi_status(app: tauri::AppHandle, state: State<'_, AppState>) -> ApiResult<dpi::DpiStatus> {
    dpi::status(&app, &state.storage)
}

#[tauri::command(async)]
fn get_dpi_config(state: State<'_, AppState>) -> dpi::DpiConfig {
    dpi::load_config(&state.storage)
}

#[tauri::command(async)]
fn save_dpi_config(
    config: dpi::DpiConfig,
    state: State<'_, AppState>,
) -> ApiResult<dpi::DpiConfig> {
    let _operation = state.operations.begin(
        &["dpi:configuration"],
        "XecDPI yapılandırması kaydediliyor",
        false,
    )?;
    track_dpi(
        &state,
        "save_config",
        dpi::save_config(&state.storage, config),
    )
}

#[tauri::command(async)]
fn get_dpi_strategies(state: State<'_, AppState>) -> Vec<dpi::DpiStrategy> {
    dpi::strategies(&state.storage)
}

#[tauri::command(async)]
fn get_dpi_lists(state: State<'_, AppState>) -> ApiResult<dpi::DpiLists> {
    let _operation = state
        .operations
        .begin(&["dpi:lists"], "XecDPI listeleri okunuyor", false)?;
    dpi::lists(&state.storage)
}

#[tauri::command(async)]
fn save_dpi_lists(
    hostlist: Vec<String>,
    excludelist: Vec<String>,
    state: State<'_, AppState>,
) -> ApiResult<dpi::DpiLists> {
    let _operation =
        state
            .operations
            .begin(&["dpi:lists"], "XecDPI listeleri kaydediliyor", false)?;
    track_dpi(
        &state,
        "save_lists",
        dpi::save_lists(&state.storage, hostlist, excludelist),
    )
}

#[tauri::command(async)]
fn seed_dpi_hostlist(state: State<'_, AppState>) -> ApiResult<dpi::DpiLists> {
    let _operation = state.operations.begin(
        &["dpi:lists"],
        "XecDPI varsayılan hostlist yazılıyor",
        false,
    )?;
    track_dpi(&state, "seed_hostlist", dpi::seed_hostlist(&state.storage))
}

#[tauri::command(async)]
fn get_dpi_logs(state: State<'_, AppState>) -> ApiResult<dpi::DpiLogs> {
    let _operation = state
        .operations
        .begin(&["dpi:logs"], "XecDPI günlükleri okunuyor", false)?;
    dpi::logs(&state.storage)
}

#[tauri::command(async)]
fn clear_dpi_logs(state: State<'_, AppState>) -> ApiResult<()> {
    let _operation =
        state
            .operations
            .begin(&["dpi:logs"], "XecDPI günlükleri temizleniyor", false)?;
    dpi::clear_logs(&state.storage)
}

#[tauri::command(async)]
fn install_dpi_service(
    consent: bool,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> ApiResult<ToolResult> {
    let _operation = state.operations.begin(
        &["dpi:runtime", "dpi:logs"],
        "XecDPI servisi kuruluyor",
        false,
    )?;
    track_dpi(
        &state,
        "install_service",
        dpi::install_service(&app, &state.storage, consent),
    )
}

#[tauri::command(async)]
fn remove_dpi_service(
    consent: bool,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> ApiResult<ToolResult> {
    let _operation = state.operations.begin(
        &["dpi:runtime", "dpi:logs"],
        "XecDPI servisi kaldırılıyor",
        false,
    )?;
    track_dpi(
        &state,
        "remove_service",
        dpi::remove_service(&app, &state.storage, consent),
    )
}

#[tauri::command(async)]
fn start_dpi(
    consent: bool,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> ApiResult<ToolResult> {
    let _operation = state.operations.begin(
        &["dpi:runtime", "dpi:configuration", "dpi:lists", "dpi:logs"],
        "XecDPI başlatılıyor",
        false,
    )?;
    track_dpi(&state, "start", dpi::start(&app, &state.storage, consent))
}

#[tauri::command(async)]
fn stop_dpi(
    consent: bool,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> ApiResult<ToolResult> {
    let _operation =
        state
            .operations
            .begin(&["dpi:runtime", "dpi:logs"], "XecDPI durduruluyor", false)?;
    track_dpi(&state, "stop", dpi::stop(&app, &state.storage, consent))
}

#[tauri::command(async)]
fn restart_dpi(
    consent: bool,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> ApiResult<ToolResult> {
    let _operation = state.operations.begin(
        &["dpi:runtime", "dpi:configuration", "dpi:lists", "dpi:logs"],
        "XecDPI yeniden başlatılıyor",
        false,
    )?;
    track_dpi(
        &state,
        "restart",
        dpi::restart(&app, &state.storage, consent),
    )
}

#[tauri::command(async)]
fn set_dpi_engine(
    engine: String,
    consent: bool,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> ApiResult<dpi::DpiStatus> {
    let _operation = state.operations.begin(
        &["dpi:runtime", "dpi:configuration", "dpi:lists", "dpi:logs"],
        "XecDPI motoru değiştiriliyor",
        false,
    )?;
    track_dpi(
        &state,
        "set_engine",
        dpi::set_engine(&app, &state.storage, &engine, consent),
    )
}

#[tauri::command(async)]
fn cleanup_dpi(
    consent: bool,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> ApiResult<ToolResult> {
    let _operation =
        state
            .operations
            .begin(&["dpi:runtime", "dpi:logs"], "XecDPI temizleniyor", false)?;
    track_dpi(
        &state,
        "cleanup",
        dpi::cleanup(&app, &state.storage, consent),
    )
}

#[tauri::command(async)]
fn set_dpi_startup(
    enabled: bool,
    consent: bool,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> ApiResult<ToolResult> {
    let _operation = state.operations.begin(
        &["dpi:runtime", "dpi:logs"],
        "XecDPI başlangıç ayarı değiştiriliyor",
        false,
    )?;
    track_dpi(
        &state,
        "set_startup",
        dpi::set_startup(&app, &state.storage, enabled, consent),
    )
}

#[tauri::command(async)]
fn install_dpi_driver(
    consent: bool,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> ApiResult<ToolResult> {
    let _operation = state.operations.begin(
        &["dpi:runtime", "dpi:logs"],
        "WinDivert sürücüsü kuruluyor",
        false,
    )?;
    track_dpi(
        &state,
        "install_driver",
        dpi::install_driver(&app, &state.storage, consent),
    )
}

#[tauri::command(async)]
fn remove_dpi_driver(
    consent: bool,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> ApiResult<ToolResult> {
    let _operation = state.operations.begin(
        &["dpi:runtime", "dpi:logs"],
        "WinDivert sürücüsü kaldırılıyor",
        false,
    )?;
    track_dpi(
        &state,
        "remove_driver",
        dpi::remove_driver(&app, &state.storage, consent),
    )
}

#[tauri::command(async)]
fn check_dpi_connectivity(state: State<'_, AppState>) -> ApiResult<Vec<dpi::DpiCheck>> {
    track_dpi(
        &state,
        "connectivity",
        dpi::check_connectivity(&state.storage),
    )
}

#[tauri::command(async)]
fn run_dpi_blockcheck(
    target: String,
    consent: bool,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> ApiResult<Vec<dpi::DpiCheck>> {
    let _operation = state.operations.begin(
        &["dpi:runtime", "dpi:logs"],
        "DPI bağlantı testi çalışıyor",
        false,
    )?;
    track_dpi(
        &state,
        "blockcheck",
        dpi::blockcheck(&app, &state.storage, &target, consent),
    )
}

#[tauri::command(async)]
fn get_personalization() -> ApiResult<personalization::PersonalizationState> {
    personalization::state()
}

#[tauri::command(async)]
fn set_personalization(
    id: String,
    enabled: bool,
    state: State<'_, AppState>,
) -> ApiResult<ToolResult> {
    let resource = format!("registry:personalization:{}", id.to_lowercase());
    let _operation =
        state
            .operations
            .begin_owned([resource], "Kişiselleştirme ayarı değiştiriliyor", false)?;
    let (result, rollback) = personalization::set(&id, enabled)?;
    let risk = if id == "classic_context_menu" {
        "attention"
    } else {
        "safe"
    };
    let entry = HistoryEntry::new(
        "op.personalization",
        "system",
        format!("Personalization {id}: {enabled}"),
        risk,
    )
    .details(vec![format!("setting={id}"), format!("enabled={enabled}")]);
    state.storage.record(entry, rollback)?;
    Ok(result)
}

#[tauri::command(async)]
fn get_privacy() -> ApiResult<privacy::PrivacyState> {
    privacy::state()
}

#[tauri::command(async)]
fn set_privacy(id: String, enabled: bool, state: State<'_, AppState>) -> ApiResult<ToolResult> {
    let resource = format!("registry:privacy:{}", id.to_lowercase());
    let _operation =
        state
            .operations
            .begin_owned([resource], "Gizlilik ayarı değiştiriliyor", false)?;
    let (result, rollback) = privacy::set(&id, enabled)?;
    let entry = HistoryEntry::new(
        "op.privacy",
        "security",
        format!("Privacy {id}: {enabled}"),
        privacy::risk_for(&id),
    )
    .details(vec![format!("setting={id}"), format!("enabled={enabled}")]);
    state.storage.record(entry, rollback)?;
    Ok(result)
}

#[tauri::command(async)]
fn get_appx_inventory() -> ApiResult<apps::AppxInventory> {
    apps::inventory()
}

#[tauri::command(async)]
fn remove_appx(
    targets: Vec<apps::AppxRemovalTarget>,
    scope: String,
    create_restore_point: bool,
    state: State<'_, AppState>,
) -> ApiResult<apps::AppxRemovalResult> {
    let resources = targets
        .iter()
        .map(|target| format!("appx:{}", target.package_family_name.to_lowercase()));
    let _operation =
        state
            .operations
            .begin_owned(resources, "Windows uygulaması kaldırılıyor", false)?;
    let result = apps::remove(&targets, &scope, create_restore_point)?;
    for item in &result.items {
        let risk = if result.scope == "user" {
            "attention"
        } else {
            "critical"
        };
        let entry = HistoryEntry::new(
            "op.appx_remove",
            "system",
            format!("Appx remove ({}): {}", result.scope, item.name),
            risk,
        )
        .details(vec![
            format!("scope={}", result.scope),
            format!("package={}", item.package_full_name),
            format!("family={}", item.package_family_name),
            format!("success={}", item.success),
            format!("verified={}", item.verified),
            format!("restore={}", item.restore),
            format!("restore_point_created={}", result.restore_point_created),
            format!("restore_point_error={}", result.restore_point_error),
            format!("error={}", item.error),
        ]);
        if let Err(error) = state.storage.record(entry, None) {
            eprintln!(
                "WinCore X app removal history could not be written: {}",
                error.message
            );
        }
    }
    Ok(result)
}

#[tauri::command(async)]
fn open_store_for_package(family_name: String) -> ApiResult<()> {
    apps::open_store(&family_name)
}

#[tauri::command(async)]
fn relaunch_as_admin(app: tauri::AppHandle) -> ApiResult<()> {
    window::relaunch_as_admin(&app)
}

#[tauri::command(async)]
fn get_updater_config(app: tauri::AppHandle) -> updates::UpdaterConfig {
    updates::config(&app)
}

#[tauri::command(async)]
fn open_external_url(url: String) -> ApiResult<()> {
    updates::open_url_external(&url)
}

#[tauri::command(async)]
fn window_minimize(window: tauri::Window, state: State<'_, AppState>) -> ApiResult<()> {
    if state.storage.preferences().minimize_to_tray {
        window
            .hide()
            .map_err(|error| ApiError::io(error.to_string()))
    } else {
        window
            .minimize()
            .map_err(|error| ApiError::io(error.to_string()))
    }
}

#[tauri::command(async)]
fn window_toggle_maximize(window: tauri::Window) -> ApiResult<bool> {
    let maximized = window
        .is_maximized()
        .map_err(|error| ApiError::io(error.to_string()))?;
    if maximized {
        window
            .unmaximize()
            .map_err(|error| ApiError::io(error.to_string()))?;
    } else {
        window
            .maximize()
            .map_err(|error| ApiError::io(error.to_string()))?;
    }
    window
        .is_maximized()
        .map_err(|error| ApiError::io(error.to_string()))
}

#[tauri::command(async)]
fn window_close(window: tauri::Window, state: State<'_, AppState>) -> ApiResult<()> {
    if state.storage.preferences().close_to_tray {
        window
            .hide()
            .map_err(|error| ApiError::io(error.to_string()))
    } else {
        window.app_handle().exit(0);
        Ok(())
    }
}

#[tauri::command(async)]
fn window_set_always_on_top(window: tauri::Window, enabled: bool) -> ApiResult<()> {
    window
        .set_always_on_top(enabled)
        .map_err(|error| ApiError::io(error.to_string()))
}

pub fn should_auto_clean_ram(enabled: bool, ram_pct: f64, threshold_pct: u8, elapsed_secs: Option<u64>, interval_mins: u64) -> bool {
    if !enabled {
        return false;
    }
    if ram_pct < threshold_pct as f64 {
        return false;
    }
    match elapsed_secs {
        Some(s) => s >= interval_mins * 60,
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_read_only_commands() {
        let memory = system::memory_info().expect("memory info");
        assert!(memory.total > 0, "memory total should be positive");
        println!(
            "memory: used={} total={} free={}",
            memory.used, memory.total, memory.free
        );

        let snapshot = SystemMonitor::default()
            .snapshot(true)
            .expect("system snapshot");
        assert!(snapshot.ram_total > 0);
        println!(
            "snapshot: cpu={} disks={} admin={} os={}",
            snapshot.cpu_percent,
            snapshot.disks.len(),
            snapshot.is_admin,
            snapshot.os_name
        );

        let startup_items = startup_features::items().expect("startup items");
        println!("startup items: {}", startup_items.len());
        for item in startup_items.iter().take(5) {
            println!(
                "  {} | {} | enabled={}",
                item.name, item.location, item.enabled
            );
        }

        let services = startup_features::services().expect("services");
        assert!(!services.is_empty(), "services should not be empty");
        println!("services: {}", services.len());

        let sizes = cleanup::measure();
        println!(
            "cleanup sizes: temp={} browser={} windows_temp={}",
            sizes.temp, sizes.browser, sizes.windows_temp
        );

        let analysis = smart::analyze(&SystemMonitor::default(), true).expect("smart analysis");
        assert!(!analysis.suggestions.is_empty() || analysis.total_recoverable == 0);
        println!(
            "smart: suggestions={} recoverable={}",
            analysis.suggestions.len(),
            analysis.total_recoverable
        );
        for suggestion in &analysis.suggestions {
            println!(
                "  {} risk={} recommended={} actionable={}",
                suggestion.id, suggestion.risk, suggestion.recommended, suggestion.actionable
            );
        }

        let dns = dns::info();
        match dns {
            Ok(info) => println!(
                "dns: interfaces={} servers={:?}",
                info.interfaces.len(),
                info.active_servers
            ),
            Err(error) => println!("dns error: {}", error.message),
        }

        let defender = defender::status();
        match defender {
            Ok(status) => println!(
                "defender: realtime={} cloud={} antivirus={} signature={}",
                status.realtime, status.cloud, status.antivirus_enabled, status.signature_version
            ),
            Err(error) => println!("defender error: {}", error.message),
        }

        let winget = winget::check();
        match winget {
            Ok(result) => println!(
                "winget: updates={} error={:?}",
                result.updates.len(),
                result.error
            ),
            Err(error) => println!("winget error: {}", error.message),
        }

        let update = tools::run("update").expect("update status");
        assert!(
            !update.output.trim().is_empty(),
            "update output should not be empty"
        );
        println!("update output: {}", update.output.trim());
    }
}

#[test]
fn should_auto_clean_ram_disabled_returns_false() {
    assert!(!should_auto_clean_ram(false, 80.0, 70, None, 30));
}

#[test]
fn should_auto_clean_ram_below_threshold_returns_false() {
    assert!(!should_auto_clean_ram(true, 40.0, 70, None, 30));
}

#[test]
fn should_auto_clean_ram_above_threshold_no_cooldown_returns_true() {
    assert!(should_auto_clean_ram(true, 80.0, 70, None, 30));
}

#[test]
fn should_auto_clean_ram_cooldown_not_elapsed_returns_false() {
    assert!(!should_auto_clean_ram(true, 80.0, 70, Some(30), 60));
}

#[test]
fn should_auto_clean_ram_cooldown_elapsed_returns_true() {
    // interval=60min=3600s, elapsed=7200s >= 3600s => true (cooldown elapsed)
    assert!(should_auto_clean_ram(true, 80.0, 70, Some(7200), 60));
}

#[tauri::command]
fn get_auto_ram_settings(state: State<'_, AppState>) -> ApiResult<AutoRamSettings> {
    Ok(state.storage.preferences().auto_ram)
}

#[tauri::command]
fn set_auto_ram_settings(
    settings: AutoRamSettings,
    state: State<'_, AppState>,
) -> ApiResult<ToolResult> {
    let mut prefs = state.storage.preferences().clone();
    prefs.auto_ram = settings.clone();
    let _normalized = state.storage.save_preferences(prefs)?;
    Ok(ToolResult::ok(
        "Auto RAM ayarları güncellendi".to_string(),
        format!("Auto RAM ayarları kaydedildi: enabled={}, threshold={}%, interval={} mins", settings.enabled, settings.threshold_pct, settings.interval_mins),
        0
    ))
}
