import { invoke } from "@tauri-apps/api/core";
import type {
  AppPreferences,
  CleanupOption,
  CleanupResult,
  CleanupDryRun,
  MemoryInfo,
  OperationSnapshot,
  ProcessInfo,
  SystemSnapshot,
  StartupEntry,
  ToolResult,
  UpdaterConfig,
  ApiResult,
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
  snapshot: () => invoke<SystemSnapshot>("get_system_snapshot"),
  memoryInfo: () => invoke<MemoryInfo>("get_memory_info"),
  cleanMemory: () => invoke<MemoryInfo>("clean_memory"),

  listRunningProcesses: () => invoke<ProcessInfo[]>("list_running_processes"),
  killProcess: (pid: number) => invoke<ApiResult<{}>>("kill_process", { pid }),

  getPreferences: () => invoke<AppPreferences>("get_preferences"),
  savePreferences: (preferences: AppPreferences) =>
    invoke<AppPreferences>("save_preferences", { preferences }),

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
  startupEntries: () => invoke<StartupEntry[]>("get_startup_entries"),
  setStartupEntryEnabled: (name: string, enabled: boolean) =>
    invoke<StartupEntry[]>("set_startup_entry_enabled", { name, enabled }),
  getExecutableIcon: (path: string) =>
    invoke<string | null>("get_executable_icon", { path }),

  updaterConfig: () => invoke<UpdaterConfig>("get_updater_config"),
  openExternalUrl: (url: string) => invoke<void>("open_external_url", { url }),

  windowMinimize: () => invoke<void>("window_minimize"),
  windowToggleMaximize: () => invoke<boolean>("window_toggle_maximize"),
  windowClose: () => invoke<void>("window_close"),
  windowHide: () => invoke<void>("window_hide"),
  windowSetAlwaysOnTop: (enabled: boolean) =>
    invoke<void>("window_set_always_on_top", { enabled }),

  getOperations: () => invoke<OperationSnapshot[]>("get_operations"),
};
