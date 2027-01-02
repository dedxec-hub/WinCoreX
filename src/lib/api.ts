import { invoke } from "@tauri-apps/api/core";
import type {
  AppPreferences,
  CleanupOption,
  CleanupResult,
  CleanupDryRun,
  DefenderStatus,
  DnsInfo,
  DnsProvider,
  EmydpiStatus,
  EmydpiServiceId,
  EmydpiServicesResult,
  EmydpiCheck,
  FirewallRule,
  FirewallStatus,
  HistoryEntry,
  MemoryInfo,
  SmartAnalysis,
  StartupItem,
  SystemInfo,
  SystemSnapshot,
  ToolResult,
  UpdaterConfig,
  PersonalizationState,
  PowerPlan,
  PrivacyState,
  AppxInventory,
  AppxRemovalResult,
  AppxRemovalTarget,
  AppxScope,
  VisualEffectMode,
  WindowsService,
  WingetUpdates,
  ActiveOperation,
} from "./types";

export interface ApiError {
  code: string;
  message: string;
  detail?: string;
  admin_required?: boolean;
}

export function normalizeError(error: unknown): ApiError {
  if (typeof error === "object" && error !== null) {
    const value = error as Record<string, unknown>;
    if (typeof value.message === "string") {
      return {
        code: typeof value.code === "string" ? value.code : "unknown",
        message: value.message,
        detail: typeof value.detail === "string" ? value.detail : undefined,
        admin_required: Boolean(value.admin_required),
      };
    }
  }
  if (typeof error === "string") {
    return { code: "unknown", message: error };
  }
  return { code: "unknown", message: "Bilinmeyen bir hata oluştu." };
}

export const api = {
  activeOperations: () => invoke<ActiveOperation[]>("get_active_operations"),
  cancelOperation: (id: string) => invoke<void>("cancel_operation", { id }),
  snapshot: () => invoke<SystemSnapshot>("get_system_snapshot"),
  memoryInfo: () => invoke<MemoryInfo>("get_memory_info"),

  getPreferences: () => invoke<AppPreferences>("get_preferences"),
  savePreferences: (preferences: AppPreferences) =>
    invoke<AppPreferences>("save_preferences", { preferences }),

  history: () => invoke<HistoryEntry[]>("get_history"),
  rollback: (id: string) => invoke<string>("rollback_history", { id }),
  rollbackAll: () => invoke<string>("rollback_all_history"),
  createRestorePoint: (label: string) =>
    invoke<ToolResult>("create_restore_point", { label }),

  analyzeSmart: () => invoke<SmartAnalysis>("analyze_smart"),
  applySmartActions: (ids: string[], backup: boolean) =>
    invoke<ToolResult>("apply_smart_actions", { ids, backup }),
  cleanupOptions: () => invoke<CleanupOption[]>("get_cleanup_options"),
  runCleanup: (
    options: string[],
    backup: boolean,
    acknowledgeIrreversible = false,
  ) =>
    invoke<CleanupResult>("run_cleanup", {
      options,
      backup,
      acknowledgeIrreversible,
    }),
  cleanupDryRun: (options: string[]) =>
    invoke<CleanupDryRun>("cleanup_dry_run", { options }),
  cleanMemory: () => invoke<MemoryInfo>("clean_memory"),
  emptyWorkingSets: () => invoke<MemoryInfo>("empty_working_sets"),

  dnsInfo: () => invoke<DnsInfo>("get_dns_info"),
  setDns: (provider: DnsProvider, backup: boolean) =>
    invoke<ToolResult>("set_dns", { provider, backup }),
  restoreDns: () => invoke<ToolResult>("restore_dns"),

  getVisualEffects: () => invoke<string>("get_visual_effects"),
  getGameMode: () => invoke<boolean>("get_game_mode"),
  setVisualEffects: (mode: VisualEffectMode, backup: boolean) =>
    invoke<ToolResult>("set_visual_effects", { mode, backup }),
  setGameMode: (enabled: boolean, backup: boolean) =>
    invoke<ToolResult>("set_game_mode", { enabled, backup }),
  optimizeNetwork: (backup: boolean) =>
    invoke<ToolResult>("optimize_network", { backup }),
  resetNetwork: (mode: "winsock" | "dns" | "tcpip", backup: boolean) =>
    invoke<ToolResult>("reset_network", { mode, backup }),

  firewallStatus: () => invoke<FirewallStatus>("get_firewall_status"),
  setFirewall: (profile: string, enabled: boolean, backup: boolean) =>
    invoke<ToolResult>("set_firewall", { profile, enabled, backup }),
  resetFirewall: (backup: boolean) =>
    invoke<ToolResult>("reset_firewall", { backup }),
  firewallRules: () => invoke<FirewallRule[]>("get_firewall_rules"),
  addFirewallRule: (
    name: string,
    direction: "in" | "out",
    action: "allow" | "block",
    protocol: "tcp" | "udp",
    port: string,
    backup: boolean,
  ) =>
    invoke<ToolResult>("add_firewall_rule", {
      name,
      direction,
      action,
      protocol,
      port,
      backup,
    }),
  removeFirewallRule: (name: string, backup: boolean) =>
    invoke<ToolResult>("remove_firewall_rule", { name, backup }),

  defenderStatus: () => invoke<DefenderStatus>("get_defender_status"),
  setDefender: (
    feature: "realtime" | "cloud" | "samples",
    enabled: boolean,
    backup: boolean,
  ) => invoke<ToolResult>("set_defender", { feature, enabled, backup }),
  defenderScan: (scanType: "quick" | "full") =>
    invoke<ToolResult>("run_defender_scan", { scanType }),
  openWindowsSecurity: () => invoke<void>("open_windows_security"),
  resetDefender: (backup: boolean) =>
    invoke<ToolResult>("reset_defender", { backup }),

  wingetUpdates: () => invoke<WingetUpdates>("check_winget_updates"),
  wingetUpgrade: (ids: string[]) =>
    invoke<ToolResult>("upgrade_winget_packages", { ids }),

  externalTool: (id: "revo" | "winutil") =>
    invoke<ToolResult>("launch_external_tool", { id }),

  runTool: (id: string) => invoke<ToolResult>("run_system_tool", { id }),
  systemInfo: () => invoke<SystemInfo>("get_system_info"),

  startupItems: () => invoke<StartupItem[]>("get_startup_items"),
  setStartupItem: (name: string, location: string, enabled: boolean) =>
    invoke<ToolResult>("set_startup_item", { name, location, enabled }),
  services: () => invoke<WindowsService[]>("get_services"),
  setService: (name: string, action: "start" | "stop" | "restart") =>
    invoke<ToolResult>("control_service", { name, action }),
  setServiceStartup: (name: string, startupType: string) =>
    invoke<ToolResult>("set_service_startup", { name, startupType }),

  emydpiStatus: () => invoke<EmydpiStatus>("get_emydpi_status"),
  emydpiStart: (consent: boolean, services: EmydpiServiceId[]) =>
    invoke<ToolResult>("start_emydpi", { consent, services }),
  emydpiStop: (consent: boolean) => invoke<ToolResult>("stop_emydpi", { consent }),
  emydpiRestart: (consent: boolean, services: EmydpiServiceId[]) =>
    invoke<ToolResult>("restart_emydpi", { consent, services }),
  setEmydpiServices: (services: EmydpiServiceId[]) =>
    invoke<EmydpiServicesResult>("set_emydpi_services", { services, consent: true }),
  emydpiConnectivity: () => invoke<EmydpiCheck[]>("check_emydpi_connectivity"),

  powerPlans: () => invoke<PowerPlan[]>("list_power_plans"),
  activePowerPlan: () => invoke<PowerPlan>("get_active_power_plan"),
  setActivePowerPlan: (guid: string) =>
    invoke<ToolResult>("set_active_power_plan", { guid }),
  ensureUltimatePlan: () => invoke<string>("ensure_ultimate_plan"),

  personalizationState: () =>
    invoke<PersonalizationState>("get_personalization"),
  setPersonalization: (id: string, enabled: boolean) =>
    invoke<ToolResult>("set_personalization", { id, enabled }),

  privacyState: () => invoke<PrivacyState>("get_privacy"),
  setPrivacy: (id: string, enabled: boolean) =>
    invoke<ToolResult>("set_privacy", { id, enabled }),

  appxInventory: () => invoke<AppxInventory>("get_appx_inventory"),
  removeAppx: (
    targets: AppxRemovalTarget[],
    scope: AppxScope,
    createRestorePoint: boolean,
  ) =>
    invoke<AppxRemovalResult>("remove_appx", {
      targets,
      scope,
      createRestorePoint,
    }),
  openStoreForPackage: (familyName: string) =>
    invoke<void>("open_store_for_package", { familyName }),

  relaunchAsAdmin: () => invoke<void>("relaunch_as_admin"),
  updaterConfig: () => invoke<UpdaterConfig>("get_updater_config"),
  openExternalUrl: (url: string) => invoke<void>("open_external_url", { url }),

  windowMinimize: () => invoke<void>("window_minimize"),
  windowToggleMaximize: () => invoke<boolean>("window_toggle_maximize"),
  windowClose: () => invoke<void>("window_close"),
  windowSetAlwaysOnTop: (enabled: boolean) =>
    invoke<void>("window_set_always_on_top", { enabled }),
};
