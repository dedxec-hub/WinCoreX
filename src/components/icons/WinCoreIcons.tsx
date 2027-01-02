import type { ComponentType } from "react";
import {
  Activity,
  AlertTriangle,
  ArrowRight,
  BrainCircuit,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  CircleGauge,
  Clock3,
  Cpu,
  Database,
  Eraser,
  ExternalLink,
  Flame,
  FolderCog,
  Gamepad2,
  Gauge,
  Globe2,
  HardDrive,
  History,
  Info,
  LayoutGrid,
  LayoutPanelLeft,
  ListChecks,
  ListTree,
  MapPin,
  Megaphone,
  MemoryStick,
  MonitorCog,
  MousePointer2,
  Network,
  Package,
  Palette,
  PanelBottom,
  Plus,
  Power,
  RefreshCcw,
  RotateCcw,
  Save,
  ScanLine,
  Search,
  Server,
  Settings,
  Shield,
  ShieldAlert,
  ShieldCheck,
  SlidersHorizontal,
  Sparkles,
  SunMedium,
  SunMoon,
  Undo2,
  UserRound,
  Users,
  Wifi,
  Wrench,
  XCircle,
  Zap,
  Bot,
  type LucideIcon,
  type LucideProps,
} from "lucide-react";
import { cn } from "../../lib/utils";

export type WinCoreIconProps = Omit<LucideProps, "ref">;
export type WinCoreIconComponent = ComponentType<WinCoreIconProps>;

function createWinCoreIcon(
  source: LucideIcon,
  displayName: string,
): WinCoreIconComponent {
  function WinCoreIcon({
    size = 16,
    strokeWidth = 1.75,
    className,
    ...props
  }: WinCoreIconProps) {
    const Glyph = source;
    return (
      <Glyph
        {...props}
        aria-hidden="true"
        focusable="false"
        size={size}
        strokeWidth={strokeWidth}
        className={cn("wc-icon", className)}
      />
    );
  }
  WinCoreIcon.displayName = displayName;
  return WinCoreIcon;
}

/* Navigation and page identity */
export const DashboardIcon = createWinCoreIcon(Gauge, "DashboardIcon");
export const OptimizationIcon = createWinCoreIcon(Sparkles, "OptimizationIcon");
export const PowerModeIcon = createWinCoreIcon(Zap, "PowerModeIcon");
export const XecDpiIcon = createWinCoreIcon(Network, "XecDpiIcon");
export const SettingsIcon = createWinCoreIcon(Settings, "SettingsIcon");
export const SecurityIcon = createWinCoreIcon(Shield, "SecurityIcon");
export const HistoryIcon = createWinCoreIcon(History, "HistoryIcon");
export const MemoryIcon = createWinCoreIcon(MemoryStick, "MemoryIcon");
export const DnsIcon = createWinCoreIcon(Globe2, "DnsIcon");
export const AppsIcon = createWinCoreIcon(Package, "AppsIcon");
export const PersonalizationIcon = createWinCoreIcon(Palette, "PersonalizationIcon");
export const PrivacyIcon = createWinCoreIcon(ShieldCheck, "PrivacyIcon");
export const ToolsIcon = createWinCoreIcon(Wrench, "ToolsIcon");

/* Profiles and sidebar utilities */
export const ProfilePersonalIcon = createWinCoreIcon(UserRound, "ProfilePersonalIcon");
export const ProfileGameIcon = createWinCoreIcon(Gamepad2, "ProfileGameIcon");
export const ProfileAdvancedIcon = createWinCoreIcon(SlidersHorizontal, "ProfileAdvancedIcon");
export const HealthPulseIcon = createWinCoreIcon(Activity, "HealthPulseIcon");
export const CpuIcon = createWinCoreIcon(Cpu, "CpuIcon");
export const StorageIcon = createWinCoreIcon(HardDrive, "StorageIcon");

/* Dashboard and overview cards */
export const LiveGraphIcon = createWinCoreIcon(CircleGauge, "LiveGraphIcon");
export const HealthIcon = createWinCoreIcon(Shield, "HealthIcon");
export const QuickActionsIcon = createWinCoreIcon(Zap, "QuickActionsIcon");
export const DisksIcon = createWinCoreIcon(Database, "DisksIcon");
export const RecentIcon = createWinCoreIcon(Clock3, "RecentIcon");
export const DiskCardIcon = createWinCoreIcon(HardDrive, "DiskCardIcon");
export const RamCardIcon = createWinCoreIcon(MemoryStick, "RamCardIcon");
export const QuickCleanIcon = createWinCoreIcon(Eraser, "QuickCleanIcon");
export const QuickMemoryIcon = createWinCoreIcon(MemoryStick, "QuickMemoryIcon");
export const QuickDnsIcon = createWinCoreIcon(Globe2, "QuickDnsIcon");
export const QuickHistoryIcon = createWinCoreIcon(History, "QuickHistoryIcon");
export const SmartIcon = createWinCoreIcon(BrainCircuit, "SmartIcon");

/* Optimization and sections */
export const CleanupListIcon = createWinCoreIcon(ListChecks, "CleanupListIcon");
export const PreviewIcon = createWinCoreIcon(Search, "PreviewIcon");
export const UsageIcon = createWinCoreIcon(Gauge, "UsageIcon");
export const GameModeIcon = createWinCoreIcon(Gamepad2, "GameModeIcon");
export const VisualEffectsIcon = createWinCoreIcon(MonitorCog, "VisualEffectsIcon");
export const FpsIcon = createWinCoreIcon(Zap, "FpsIcon");
export const NetworkIcon = createWinCoreIcon(Network, "NetworkIcon");
export const DnsBoostIcon = createWinCoreIcon(Wifi, "DnsBoostIcon");
export const RefreshIcon = createWinCoreIcon(RefreshCcw, "RefreshIcon");
export const ResetIcon = createWinCoreIcon(RotateCcw, "ResetIcon");

/* XecDPI */
export const EmydpiServicesIcon = createWinCoreIcon(ShieldCheck, "EmydpiServicesIcon");
export const AdvancedIcon = createWinCoreIcon(SlidersHorizontal, "AdvancedIcon");
export const ReleasesIcon = createWinCoreIcon(ExternalLink, "ReleasesIcon");
export const SaveIcon = createWinCoreIcon(Save, "SaveIcon");
export const WarningIcon = createWinCoreIcon(AlertTriangle, "WarningIcon");
export const ErrorIcon = createWinCoreIcon(XCircle, "ErrorIcon");

/* Security */
export const FirewallIcon = createWinCoreIcon(Flame, "FirewallIcon");
export const AddRuleIcon = createWinCoreIcon(Plus, "AddRuleIcon");
export const RulesIcon = createWinCoreIcon(Users, "RulesIcon");
export const DefenderIcon = createWinCoreIcon(Shield, "DefenderIcon");
export const DefenderScanIcon = createWinCoreIcon(ScanLine, "DefenderScanIcon");

/* Settings */
export const ProfileCardIcon = createWinCoreIcon(UserRound, "ProfileCardIcon");
export const AppearanceIcon = createWinCoreIcon(Palette, "AppearanceIcon");
export const WindowIcon = createWinCoreIcon(LayoutPanelLeft, "WindowIcon");
export const SystemInfoIcon = createWinCoreIcon(MonitorCog, "SystemInfoIcon");
export const PrivilegesIcon = createWinCoreIcon(ShieldCheck, "PrivilegesIcon");
export const AboutIcon = createWinCoreIcon(Info, "AboutIcon");
export const DangerZoneIcon = createWinCoreIcon(RotateCcw, "DangerZoneIcon");

/* History and shared section glyphs */
export const UndoAllIcon = createWinCoreIcon(Undo2, "UndoAllIcon");
export const ResultIcon = createWinCoreIcon(CheckCircle2, "ResultIcon");
export const AppsPreviewIcon = createWinCoreIcon(ShieldAlert, "AppsPreviewIcon");
export const ExternalToolIcon = createWinCoreIcon(Wrench, "ExternalToolIcon");
export const ServerIcon = createWinCoreIcon(Server, "ServerIcon");
export const StartupItemsIcon = createWinCoreIcon(ListTree, "StartupItemsIcon");
export const ServicesIcon = createWinCoreIcon(Cpu, "ServicesIcon");

/* Personalization groups */
export const AppearanceGroupIcon = createWinCoreIcon(SunMoon, "AppearanceGroupIcon");
export const StartupGroupIcon = createWinCoreIcon(LayoutGrid, "StartupGroupIcon");
export const TaskbarGroupIcon = createWinCoreIcon(PanelBottom, "TaskbarGroupIcon");
export const ExplorerGroupIcon = createWinCoreIcon(FolderCog, "ExplorerGroupIcon");
export const PowerGroupIcon = createWinCoreIcon(Power, "PowerGroupIcon");
export const InputGroupIcon = createWinCoreIcon(MousePointer2, "InputGroupIcon");
export const VisualGroupIcon = createWinCoreIcon(Sparkles, "VisualGroupIcon");

/* Privacy groups */
export const PrivacyTelemetryIcon = createWinCoreIcon(SunMedium, "PrivacyTelemetryIcon");
export const PrivacyAdvertisingIcon = createWinCoreIcon(Megaphone, "PrivacyAdvertisingIcon");
export const PrivacyActivityIcon = createWinCoreIcon(Clock3, "PrivacyActivityIcon");
export const PrivacySuggestionsIcon = createWinCoreIcon(Sparkles, "PrivacySuggestionsIcon");
export const PrivacyLocationIcon = createWinCoreIcon(MapPin, "PrivacyLocationIcon");
export const PrivacyAiIcon = createWinCoreIcon(Bot, "PrivacyAiIcon");

/* UI glyphs kept in the same icon family */
export const ChevronDownIcon = createWinCoreIcon(ChevronDown, "ChevronDownIcon");
export const ChevronRightIcon = createWinCoreIcon(ChevronRight, "ChevronRightIcon");
export const ArrowRightIcon = createWinCoreIcon(ArrowRight, "ArrowRightIcon");

export type IconBadgeTone =
  | "accent"
  | "info"
  | "neutral"
  | "warning"
  | "success"
  | "danger";

export function IconBadge({
  icon: Icon,
  tone = "accent",
  size = "md",
  className,
}: {
  icon: WinCoreIconComponent;
  tone?: IconBadgeTone;
  size?: "sm" | "md" | "lg";
  className?: string;
}) {
  const iconSize = size === "sm" ? 13 : size === "md" ? 15 : 18;
  return (
    <span
      className={cn(
        "wc-icon-badge",
        `wc-icon-badge-${tone}`,
        `wc-icon-badge-${size}`,
        className,
      )}
      aria-hidden="true"
    >
      <Icon size={iconSize} />
    </span>
  );
}
