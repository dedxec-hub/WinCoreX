export type RiskLevel = "safe" | "attention" | "critical";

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
    | "recycle_bin";
  label: string;
  description: string;
  risk: RiskLevel;
  selected: boolean;
}

export interface OperationSpec {
  title: string;
  description: string;
  impact: string;
  risk: RiskLevel;
  confirmLabel?: string;
  backupSupported?: boolean;
}

export interface ConfirmResult {
  confirmed: boolean;
  backup: boolean;
}
