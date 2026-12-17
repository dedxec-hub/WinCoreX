export type RiskLevel = "safe" | "attention" | "critical";

export interface MemoryInfo {
  used: number;
  total: number;
  free: number;
  commit_used: number;
  commit_total: number;
  cached: number;
}

export interface CleanupResult {
  freed_bytes: number;
  removed_files: number;
  skipped_files: number;
  duration_ms: number;
  summary: string;
  backup: boolean;
  warnings?: string[];
}

export interface CleanupDryRunItem {
  id: string;
  paths: string[];
  file_count: number;
  folder_count: number;
  total_size: number;
  locked_count: number;
  missing: boolean;
  inaccessible: boolean;
  sample_paths: string[];
  locked_sample: string[];
}

export interface CleanupDryRun {
  items: CleanupDryRunItem[];
  is_admin: boolean;
  total_files: number;
  total_size: number;
}

export interface ToolResult {
  success: boolean;
  title: string;
  output: string;
  duration_ms: number;
}

export interface DiskInfo {
  name: string;
  mount: string;
  file_system: string;
  total: number;
  free: number;
  removable: boolean;
}

export interface SystemHealth {
  score: number;
  status: string;
  issues: string[];
}

export interface SystemSnapshot {
  cpu_percent: number;
  ram_used: number;
  ram_total: number;
  ram_free: number;
  swap_used: number;
  swap_total: number;
  uptime_secs: number;
  disks: DiskInfo[];
  health: SystemHealth;
  is_admin: boolean;
  os_name: string;
  os_version: string;
  hostname: string;
  app_version: string;
  is_portable: boolean;
}

export type ProfileId = "personal" | "game" | "advanced";

export interface AppPreferences {
  theme: "dark" | "light";
  language: "tr" | "en";
  profile: ProfileId | "";
  autostart: boolean;
  minimize_to_tray: boolean;
  close_to_tray: boolean;
  always_on_top: boolean;
  update_endpoint: string;
  auto_update_check: boolean;
  last_update_check: string;
  last_update_result: "up_to_date" | "available" | "error" | "";
  last_update_version: string;
}

export interface CleanupOption {
  id:
    | "temp"
    | "windows_temp"
    | "prefetch"
    | "browser"
    | "thumbnail"
    | "dns_cache";
  label: string;
  description: string;
  risk: RiskLevel;
  selected: boolean;
  requires_admin: boolean;
}

export interface StartupEntry {
  name: string;
  command: string;
  enabled: boolean;
  manageable: boolean;
  reason: string;
}

export interface UpdaterConfig {
  configured: boolean;
  secure: boolean;
  current_version: string;
  endpoints: string[];
}

export type OperationKind =
  | "MemoryTrim"
  | "CleanupFilesystem"
  | "StartupRegistry"
  | "Preferences"
  | "CleanupRollback";

export type OperationStatus = "Pending" | "Running" | "Completed" | "Failed";

export interface ProcessInfo {
  pid: number;
  name: string;
  memory_mb: number;
  memory_percent: number;
}

export interface ApiResult<T = unknown> {
  success: boolean;
  data?: T;
  error?: string;
}

export interface OperationSnapshot {
  id: string;
  kind: OperationKind;
  status: OperationStatus;
  started_at: string | null;
  finished_at: string | null;
  error_message: string | null;
}
