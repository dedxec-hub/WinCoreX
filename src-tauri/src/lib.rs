#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cleanup;
mod defender;
mod dns;
mod error;
mod external;
mod firewall;
mod history;
mod network;
mod powershell;
mod smart;
mod startup;
mod storage;
mod system;
mod tools;
mod tweaks;
mod types;
mod updates;
mod window;
mod winget;

use crate::error::{ApiError, ApiResult};
use crate::storage::{AppPreferences, HistoryEntry, Storage};
use crate::system::{MemoryInfo, SystemInfo, SystemMonitor, SystemSnapshot};
use crate::types::ToolResult;
use std::sync::{Mutex, MutexGuard};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager, State, WindowEvent,
};

pub struct AppState {
    pub storage: Storage,
    pub monitor: SystemMonitor,
    operation: Mutex<()>,
}

impl AppState {
    fn begin(&self) -> ApiResult<MutexGuard<'_, ()>> {
        self.operation.try_lock().map_err(|_| ApiError::busy())
    }

    fn language(&self) -> String {
        self.storage.preferences().language
    }
}

fn setup_tray(app: &tauri::AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let show = MenuItem::with_id(app, "show", "WinCore X", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Çıkış", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;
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
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let storage =
                Storage::new(app.handle()).map_err(|error| std::io::Error::other(error.message))?;
            let preferences = storage.preferences();
            app.manage(AppState {
                storage,
                monitor: SystemMonitor::default(),
                operation: Mutex::new(()),
            });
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
            relaunch_as_admin,
            get_updater_config,
            open_external_url,
            window_minimize,
            window_toggle_maximize,
            window_close,
            window_set_always_on_top,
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
fn get_preferences(state: State<'_, AppState>) -> AppPreferences {
    state.storage.preferences()
}

#[tauri::command(async)]
fn save_preferences(
    preferences: AppPreferences,
    state: State<'_, AppState>,
    window: tauri::Window,
) -> ApiResult<AppPreferences> {
    let _guard = state.begin()?;
    let saved = state.storage.save_preferences(preferences)?;
    let _ = window.set_always_on_top(saved.always_on_top);
    Ok(saved)
}

#[tauri::command(async)]
fn get_history(state: State<'_, AppState>) -> Vec<HistoryEntry> {
    state.storage.history()
}

#[tauri::command(async)]
fn rollback_history(id: String, state: State<'_, AppState>) -> ApiResult<String> {
    let _guard = state.begin()?;
    history::rollback_one(&state.storage, &id)
}

#[tauri::command(async)]
fn rollback_all_history(state: State<'_, AppState>) -> ApiResult<String> {
    let _guard = state.begin()?;
    history::rollback_all(&state.storage)
}

#[tauri::command(async)]
fn create_restore_point(label: String, state: State<'_, AppState>) -> ApiResult<ToolResult> {
    let _guard = state.begin()?;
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
    let _guard = state.begin()?;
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
    state: State<'_, AppState>,
) -> ApiResult<cleanup::CleanupResult> {
    let _guard = state.begin()?;
    let _ = backup;
    let language = state.language();
    let result = cleanup::perform(&options, &language)?;
    let risky = options.iter().any(|id| {
        id == "windows_update_cache" || id == "recycle_bin" || id == "delivery_optimization"
    });
    let entry = HistoryEntry::new(
        "op.cleanup",
        "cleanup",
        format!("Cleanup: {}", options.join(", ")),
        if risky { "attention" } else { "safe" },
    )
    .details(vec![
        format!("options={}", options.join(",")),
        format!("freed_bytes={}", result.freed_bytes),
        format!("removed_files={}", result.removed_files),
        format!("skipped_files={}", result.skipped_files),
    ]);
    state.storage.record(entry, None)?;
    Ok(result)
}

#[tauri::command(async)]
fn clean_memory(state: State<'_, AppState>) -> ApiResult<MemoryInfo> {
    let _guard = state.begin()?;
    let (memory, trimmed) = system::clean_memory()?;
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
    let _guard = state.begin()?;
    let (memory, trimmed) = system::clean_memory()?;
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
    let _guard = state.begin()?;
    let outcome = dns::apply(&state.storage, &provider, backup)?;
    dns::record_history(&state.storage, &outcome, &provider)?;
    Ok(outcome.result)
}

#[tauri::command(async)]
fn restore_dns(state: State<'_, AppState>) -> ApiResult<ToolResult> {
    let _guard = state.begin()?;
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
    let _guard = state.begin()?;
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
    let _guard = state.begin()?;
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
    let _guard = state.begin()?;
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
    let _guard = state.begin()?;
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
    let _guard = state.begin()?;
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
    let _guard = state.begin()?;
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
    let _guard = state.begin()?;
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
    let _guard = state.begin()?;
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
    let _guard = state.begin()?;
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
    let _guard = state.begin()?;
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
    let _guard = state.begin()?;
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
    let _guard = state.begin()?;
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
    let _guard = state.begin()?;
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
    let _guard = state.begin()?;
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
fn get_startup_items() -> ApiResult<Vec<startup::StartupItem>> {
    startup::items()
}

#[tauri::command(async)]
fn set_startup_item(
    name: String,
    location: String,
    enabled: bool,
    state: State<'_, AppState>,
) -> ApiResult<ToolResult> {
    let _guard = state.begin()?;
    let result = startup::set_item(&name, &location, enabled)?;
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
fn get_services() -> ApiResult<Vec<startup::WindowsService>> {
    startup::services()
}

#[tauri::command(async)]
fn control_service(
    name: String,
    action: String,
    state: State<'_, AppState>,
) -> ApiResult<ToolResult> {
    let _guard = state.begin()?;
    let result = startup::control_service(&name, &action)?;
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
    let _guard = state.begin()?;
    let result = startup::set_service_startup(&name, &startup_type)?;
    let entry = HistoryEntry::new(
        "op.service_startup",
        "system",
        format!("Service {name}: {startup_type}"),
        "attention",
    );
    state.storage.record(entry, None)?;
    Ok(result)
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

        let startup_items = startup::items().expect("startup items");
        println!("startup items: {}", startup_items.len());
        for item in startup_items.iter().take(5) {
            println!(
                "  {} | {} | enabled={}",
                item.name, item.location, item.enabled
            );
        }

        let services = startup::services().expect("services");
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
