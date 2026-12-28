export type RiskLevel = "safe" | "attention" | "critical";

export interface ActiveOperation {
  id: string;
  label: string;
  resources: string[];
  progress: number | null;
  cancellable: boolean;
  cancellation_requested: boolean;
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
  status: "healthy" | "attention" | "critical";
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

export interface DnsInterface {
  name: string;
  description: string;
  dns: string[];
  dhcp: boolean;
  status: string;
}

export interface DnsInfo {
  interfaces: DnsInterface[];
  active_servers: string[];
}

export interface FirewallStatus {
  domain: boolean;
  private: boolean;
  public: boolean;
  profiles: { name: string; enabled: boolean }[];
}

export interface FirewallRule {
  name: string;
  direction: string;
  action: string;
  protocol: string;
  local_port: string;
  enabled: boolean;
  profile: string;
}

export interface DefenderStatus {
  realtime: boolean;
  cloud: boolean;
  sample_submission: boolean;
  antivirus_enabled: boolean;
  tamper_protection: boolean | null;
  signature_version: string;
  last_scan: string;
}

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
  /** True when files were quarantined and the cleanup can be undone. */
  backup: boolean;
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

export interface SmartSuggestion {
  id: string;
  category: string;
  title: string;
  description: string;
  risk: RiskLevel;
  estimated_bytes: number | null;
  recommended: boolean;
  action: string;
  actionable: boolean;
}

export interface SmartAnalysis {
  suggestions: SmartSuggestion[];
  analyzed_at: string;
  total_recoverable: number;
}

export interface HistoryEntry {
  id: string;
  timestamp: string;
  operation: string;
  category: string;
  description: string;
  risk: RiskLevel;
  undoable: boolean;
  undone: boolean;
  details: string[];
}

export interface ToolResult {
  success: boolean;
  title: string;
  output: string;
  duration_ms: number;
}

export interface WingetUpdate {
  name: string;
  id: string;
  current: string;
  available: string;
  source: string;
}

export interface WingetUpdates {
  updates: WingetUpdate[];
  checked_at: string;
  error: string | null;
}

export interface StartupItem {
  name: string;
  command: string;
  location: string;
  enabled: boolean;
  scope: string;
}

export interface WindowsService {
  name: string;
  display_name: string;
  status: string;
  startup_type: string;
  description: string;
}

export interface SystemInfo {
  cpu: string;
  cores: string;
  gpu: string;
  vram: string;
  ram: string;
  ram_speed: string;
  motherboard: string;
  bios: string;
  disks: { model: string; size: string; type: string }[];
  os: string;
  hostname: string;
}

export type VisualEffectMode = "default" | "performance" | "quality";
export type DnsProvider = "google" | "cloudflare" | "quad9" | "adguard" | "comodo" | "dhcp";

export type ProfileId = "personal" | "game" | "advanced";

export interface AutoRamSettings {
  enabled: boolean;
  threshold_pct: number;
  interval_mins: number;
  notify: boolean;
}

export interface AppPreferences {
  theme: "dark" | "light";
  language: "tr" | "en";
  profile: ProfileId | "";
  autostart: boolean;
  minimize_to_tray: boolean;
  close_to_tray: boolean;
  always_on_top: boolean;
  startup_sound_enabled: boolean;
  update_endpoint: string;
  auto_update_check: boolean;
  last_update_check: string;
  last_update_result: "up_to_date" | "available" | "error" | "";
  last_update_version: string;
  auto_ram: AutoRamSettings;
}

export interface UpdaterConfig {
  configured: boolean;
  secure: boolean;
  current_version: string;
  endpoints: string[];
}

export interface CleanupOption {
  id:
    | "temp"
    | "windows_temp"
    | "prefetch"
    | "browser"
    | "thumbnail"
    | "dns_cache"
    | "delivery_optimization"
    | "windows_update_cache"
    | "recycle_bin"
    | "game_cache";
  label: string;
  description: string;
  risk: RiskLevel;
  selected: boolean;
  /** True when the option targets a protected location and needs elevation. */
  requires_admin: boolean;
}

export interface OperationSpec {
  title: string;
  description: string;
  impact: string;
  risk: RiskLevel;
  confirmLabel?: string;
  backupSupported?: boolean;
}

export interface DpiConfig {
  engine: string;
  strategy_id: string;
  filter: string;
  custom_args: string[];
  use_blacklist: boolean;
}

export interface DpiEngineStatus {
  id: string;
  label: string;
  available: boolean;
  version: string;
  source: string;
  license: string;
}

export interface DpiStrategy {
  id: string;
  args: string[];
  recommended: boolean;
  builtin: boolean;
}

export interface DpiConflict {
  id: string;
  detail: string;
}

export interface DpiStatus {
  engine_available: boolean;
  engine_version: string;
  engine_dir: string;
  engine_source: string;
  engine_license: string;
  engines: DpiEngineStatus[];
  is_admin: boolean;
  running: boolean;
  ready: boolean;
  mode: "service" | "process" | "stopped" | string;
  active_engine: string;
  selected_engine: string;
  selected_strategy: string;
  selected_filter: string;
  service_name: string;
  service_installed: boolean;
  service_owned: boolean;
  service_running: boolean;
  service_state: string;
  service_start_mode: string;
  service_command: string;
  process_running: boolean;
  process_id: number | null;
  driver_installed: boolean;
  driver_state: string;
  driver_name: string;
  autostart: boolean;
  active_strategy: string;
  active_filter: string;
  active_args: string;
  conflicts: DpiConflict[];
}

export interface DpiLists {
  hostlist: string[];
  excludelist: string[];
  effective_count: number;
  hostlist_path: string;
  excludelist_path: string;
  effective_path: string;
}

export interface DpiLogs {
  lines: string[];
  path: string;
  engine_lines: string[];
  engine_path: string;
}

export interface DpiCheck {
  id: string;
  url: string;
  ok: boolean;
  status: string;
  latency_ms: number;
  detail: string;
}

export interface ConfirmResult {
  confirmed: boolean;
  backup: boolean;
}

export interface PersonalizationSetting {
  id: string;
  enabled: boolean;
  /** False when the value is absent and the reported state is the default. */
  explicit: boolean;
  supported: boolean;
  reason: string;
  requires_restart: boolean;
  requires_admin: boolean;
}

export interface PersonalizationState {
  settings: PersonalizationSetting[];
  windows_build: number;
  is_admin: boolean;
}

export interface PrivacySetting {
  id: string;
  group: string;
  enabled: boolean;
  /** False when at least one underlying value is absent (Windows default). */
  explicit: boolean;
  supported: boolean;
  reason: string;
  requires_admin: boolean;
  requires_restart: boolean;
  risk: RiskLevel;
  min_build: number;
}

export interface PrivacyState {
  settings: PrivacySetting[];
  windows_build: number;
  windows_edition: string;
  is_admin: boolean;
}

export type AppxCategory = "system" | "oem" | "optional" | "framework" | "unknown";
export type AppxScope = "user" | "all_users" | "provisioned";
export type AppxRestoreState =
  | "restore_available"
  | "conditional_restore"
  | "not_restorable";

export interface AppxPackage {
  name: string;
  packageName: string;
  packageFullName: string;
  packageFamilyName: string;
  publisher: string;
  version: string;
  architecture: string;
  isFramework: boolean;
  nonRemovable: boolean;
  signatureKind: string;
  installLocation: string;
  isBundle: boolean;
  installedCurrentUser: boolean;
  installedAllUsers: boolean;
  provisioned: boolean;
  users: string[];
  scope: string;
  category: AppxCategory;
  removable: boolean;
  protectedReason: string;
  restore: AppxRestoreState;
}

export interface AppxInventory {
  packages: AppxPackage[];
  isAdmin: boolean;
  allUsersAvailable: boolean;
  provisionedAvailable: boolean;
  errors: string[];
  scannedAt: string;
}

export interface AppxRemovalTarget {
  packageFullName: string;
  packageFamilyName: string;
  packageName: string;
}

export interface AppxRemovalItem {
  packageFullName: string;
  packageFamilyName: string;
  name: string;
  success: boolean;
  verified: boolean;
  error: string;
  restore: AppxRestoreState;
}

export interface AppxRemovalResult {
  scope: AppxScope;
  items: AppxRemovalItem[];
  restorePointCreated: boolean;
  restorePointError: string;
  removedCount: number;
  failedCount: number;
}
