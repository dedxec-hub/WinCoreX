import { useState } from "react";
import type { ReactNode } from "react";
import {
  Check,
  ChevronRight,
  Download,
  Gamepad2,
  Globe2,
  HardDrive,
  Info,
  Languages,
  LayoutPanelLeft,
  MonitorCog,
  Moon,
  Palette,
  RefreshCcw,
  RotateCcw,
  ScanLine,
  ShieldAlert,
  ShieldCheck,
  SlidersHorizontal,
  Sun,
  TriangleAlert,
  Info as InfoIcon,
  Cpu,
  MemoryStick,
  CircuitBoard,
  Database,
  Disc3,
  UserRound,
} from "lucide-react";
import { api, normalizeError } from "../lib/api";
import { useApp } from "../lib/app-context";
import { useI18n } from "../lib/i18n";
import { PROFILE_IDS, hiddenPages } from "../lib/profiles";
import type { ProfileId, SystemInfo } from "../lib/types";
import { formatBytes, type UpdaterError } from "../lib/updater";
import { useUpdater } from "../lib/updater-context";
import { cn } from "../lib/utils";
import { APP_VERSION_LABEL, formatVersionLabel } from "../lib/version";
import { useConfirm } from "../components/ConfirmProvider";
import { useToast } from "../components/ToastProvider";
import { Badge } from "../components/Badges";
import {
  Button,
  Card,
  CardHeader,
  InlineNotice,
  PageHeader,
  SettingsRow,
  Toggle,
} from "../components/ui";

const profileIcons = {
  personal: UserRound,
  game: Gamepad2,
  advanced: SlidersHorizontal,
} as const;

export function SettingsPage() {
  const { t, language } = useI18n();
  const {
    preferences,
    updatePreferences,
    resetPreferences,
    snapshot,
    isAdmin,
  } = useApp();
  const { confirm } = useConfirm();
  const toast = useToast();
  const {
    config: updaterConfig,
    phase: updatePhase,
    updateInfo,
    portableRelease,
    progress,
    error: updateError,
    currentVersion,
    isPortable,
    busy: updaterBusy,
    checkUpdate,
    installUpdate,
    openReleasePage,
    openPortableDownload,
  } = useUpdater();
  const [systemInfo, setSystemInfo] = useState<SystemInfo | null>(null);
  const [scanning, setScanning] = useState(false);

  const profile = preferences.profile;

  const formatReleaseDate = (value: string) => {
    const parsed = new Date(value);
    if (Number.isNaN(parsed.getTime())) return value;
    return parsed.toLocaleString(language === "tr" ? "tr-TR" : "en-US", {
      year: "numeric",
      month: "short",
      day: "numeric",
    });
  };

  const formatCheckTime = (value: string) => {
    const parsed = new Date(value);
    if (Number.isNaN(parsed.getTime())) return value;
    return parsed.toLocaleString(language === "tr" ? "tr-TR" : "en-US", {
      year: "numeric",
      month: "short",
      day: "numeric",
      hour: "2-digit",
      minute: "2-digit",
    });
  };

  const updateErrorTitle = (kind: UpdaterError["kind"]) => {
    switch (kind) {
      case "network":
        return t("settings.updateError.network");
      case "signature":
        return t("settings.updateError.signature");
      case "config":
        return t("settings.updateError.config");
      default:
        return t("settings.updateError.generic");
    }
  };

  const savePreference = async (
    patch: Parameters<typeof updatePreferences>[0],
    successMessage?: string,
  ) => {
    try {
      await updatePreferences(patch);
      if (successMessage) toast.success(successMessage);
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    }
  };

  const changeProfile = async (nextProfile: ProfileId) => {
    if (profile === nextProfile) return;
    try {
      await updatePreferences({ profile: nextProfile });
      toast.success(
        t("profile.changed"),
        t("profile.changedDesc", {
          profile: t(`profile.${nextProfile}.name`),
        }),
      );
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    }
  };

  const relaunch = async () => {
    const result = await confirm({
      title: t("settings.relaunch"),
      description: t("common.adminRequiredText"),
      impact: t("settings.launchAdmin"),
      risk: "attention",
      backupSupported: false,
      requiresAdmin: false,
      confirmLabel: t("settings.relaunch"),
    });
    if (!result.confirmed) return;
    try {
      await api.relaunchAsAdmin();
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    }
  };

  const scan = async () => {
    setScanning(true);
    setSystemInfo(null);
    try {
      setSystemInfo(await api.systemInfo());
    } catch (error) {
      toast.error(t("system.scanFailed"), normalizeError(error).message);
    } finally {
      setScanning(false);
    }
  };

  const reset = async () => {
    const result = await confirm({
      title: t("settings.resetPreferences"),
      description: t("settings.resetPreferencesDesc"),
      impact: t("settings.resetPreferencesDesc"),
      risk: "safe",
      backupSupported: false,
      confirmLabel: t("common.reset"),
    });
    if (!result.confirmed) return;
    try {
      await resetPreferences();
      toast.success(t("settings.resetDone"));
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    }
  };

  return (
    <div className="reveal mx-auto w-full max-w-[1420px]">
      <PageHeader
        eyebrow={t("nav.settings")}
        title={t("settings.title")}
        description={t("settings.subtitle")}
        action={
          <div className="flex items-center gap-2">
            {profile && (
              <Badge tone="accent">{t(`profile.${profile}.name`)}</Badge>
            )}
            <Badge tone={isAdmin ? "success" : "warning"}>
              {isAdmin ? (
                <ShieldCheck size={11} />
              ) : (
                <ShieldAlert size={11} />
              )}
              {isAdmin ? t("common.admin") : t("common.standardUser")}
            </Badge>
          </div>
        }
      />

      <div className="grid grid-cols-12 gap-4">
        <div className="col-span-7 space-y-4">
          <Card>
            <CardHeader
              title={t("settings.profile")}
              description={t("settings.profileDesc")}
              icon={<UserRound size={14} />}
            />
            <div className="p-4">
              <div className="grid grid-cols-3 gap-2">
                {PROFILE_IDS.map((id) => {
                  const Icon = profileIcons[id];
                  const active = profile === id;
                  return (
                    <button
                      key={id}
                      type="button"
                      onClick={() => void changeProfile(id)}
                      aria-pressed={active}
                      className={cn(
                        "cursor-pointer rounded-[9px] border p-3 text-left transition-all",
                        active
                          ? "border-[var(--accent-border)] bg-[var(--accent-soft)]"
                          : "border-[var(--border)] bg-[var(--bg-elevated)] hover:border-[var(--border-strong)]",
                      )}
                    >
                      <div className="flex items-center justify-between">
                        <span
                          className={cn(
                            "grid h-7 w-7 place-items-center rounded-[7px]",
                            active
                              ? "bg-[var(--accent-soft)] text-[var(--accent)]"
                              : "bg-[var(--panel-2)] text-[var(--muted)]",
                          )}
                        >
                          <Icon size={14} />
                        </span>
                        {active && (
                          <Check size={13} className="text-[var(--accent)]" />
                        )}
                      </div>
                      <div className="mt-2 text-[11.5px] font-semibold text-[var(--text)]">
                        {t(`profile.${id}.name`)}
                      </div>
                      <div className="mt-0.5 text-[9.5px] leading-[1.45] text-[var(--muted)]">
                        {t(`profile.${id}.desc`)}
                      </div>
                    </button>
                  );
                })}
              </div>

              {profile && profile !== "advanced" && (
                <div className="mt-3 rounded-[8px] border border-[var(--border)] bg-[var(--bg-elevated)] px-3 py-2">
                  <div className="text-[8.5px] font-semibold uppercase tracking-[0.09em] text-[var(--faint)]">
                    {t("profile.hiddenModules")}
                  </div>
                  <div className="mt-1 text-[10px] leading-[1.5] text-[var(--muted)]">
                    {hiddenPages(profile)
                      .map((page) => t(`nav.${page}`))
                      .join(" · ")}
                  </div>
                  <div className="mt-1 text-[9px] leading-[1.5] text-[var(--faint)]">
                    {t("profile.hiddenModulesHint")}
                  </div>
                </div>
              )}
            </div>
          </Card>

          <Card>
            <CardHeader
              title={t("settings.appearance")}
              description={t("settings.languageLive")}
              icon={<Palette size={14} />}
            />
            <div className="p-4">
              <div className="grid grid-cols-2 gap-3">
                <button
                  type="button"
                  onClick={() => void savePreference({ theme: "dark" })}
                  className={cn(
                    "overflow-hidden rounded-[9px] border text-left transition-all",
                    preferences.theme === "dark"
                      ? "border-[var(--accent-border)] ring-2 ring-[var(--accent-soft)]"
                      : "border-[var(--border)] hover:border-[var(--border-strong)]",
                  )}
                >
                  <div className="relative h-[74px] bg-[#080b0e] p-2">
                    <div className="flex h-full gap-1.5">
                      <div className="w-9 rounded-[3px] bg-[#0d1216]" />
                      <div className="flex-1 space-y-1">
                        <div className="h-2 w-1/2 rounded-[2px] bg-[#27343b]" />
                        <div className="grid grid-cols-3 gap-1">
                          <div className="h-8 rounded-[3px] bg-[#11181d]" />
                          <div className="h-8 rounded-[3px] bg-[#11181d]" />
                          <div className="h-8 rounded-[3px] bg-[#11181d]" />
                        </div>
                        <div className="h-6 rounded-[3px] bg-[#11181d]" />
                      </div>
                    </div>
                    <div className="absolute right-2 top-2 h-2 w-2 rounded-full bg-[#2dd4bf]" />
                  </div>
                  <div className="flex items-center justify-between border-t border-[var(--border)] px-3 py-2">
                    <span className="flex items-center gap-1.5 text-[11px] font-semibold">
                      <Moon size={12} />
                      {t("settings.theme.dark")}
                    </span>
                    {preferences.theme === "dark" && (
                      <Check size={13} className="text-[var(--accent)]" />
                    )}
                  </div>
                </button>
                <button
                  type="button"
                  onClick={() => void savePreference({ theme: "light" })}
                  className={cn(
                    "overflow-hidden rounded-[9px] border text-left transition-all",
                    preferences.theme === "light"
                      ? "border-[var(--accent-border)] ring-2 ring-[var(--accent-soft)]"
                      : "border-[var(--border)] hover:border-[var(--border-strong)]",
                  )}
                >
                  <div className="relative h-[74px] bg-[#eef2f3] p-2">
                    <div className="flex h-full gap-1.5">
                      <div className="w-9 rounded-[3px] bg-[#f7fafa]" />
                      <div className="flex-1 space-y-1">
                        <div className="h-2 w-1/2 rounded-[2px] bg-[#c7d5d3]" />
                        <div className="grid grid-cols-3 gap-1">
                          <div className="h-8 rounded-[3px] bg-white" />
                          <div className="h-8 rounded-[3px] bg-white" />
                          <div className="h-8 rounded-[3px] bg-white" />
                        </div>
                        <div className="h-6 rounded-[3px] bg-white" />
                      </div>
                    </div>
                    <div className="absolute right-2 top-2 h-2 w-2 rounded-full bg-[#0d9488]" />
                  </div>
                  <div className="flex items-center justify-between border-t border-[var(--border)] px-3 py-2">
                    <span className="flex items-center gap-1.5 text-[11px] font-semibold">
                      <Sun size={12} />
                      {t("settings.theme.light")}
                    </span>
                    {preferences.theme === "light" && (
                      <Check size={13} className="text-[var(--accent)]" />
                    )}
                  </div>
                </button>
              </div>

              <div className="mt-4">
                <div className="mb-2 flex items-center gap-1.5 text-[11px] font-semibold text-[var(--text)]">
                  <Languages size={13} className="text-[var(--accent)]" />
                  {t("settings.language")}
                </div>
                <div className="grid grid-cols-2 gap-2">
                  {(["tr", "en"] as const).map((value) => (
                    <button
                      key={value}
                      type="button"
                      onClick={() => void savePreference({ language: value })}
                      className={cn(
                        "flex items-center justify-between rounded-[8px] border px-3 py-2.5 text-[11.5px] font-medium transition-colors",
                        preferences.language === value
                          ? "border-[var(--accent-border)] bg-[var(--accent-soft)] text-[var(--text)]"
                          : "border-[var(--border)] bg-[var(--bg-elevated)] text-[var(--muted)] hover:border-[var(--border-strong)]",
                      )}
                    >
                      <span>{t(`settings.language.${value}`)}</span>
                      {preferences.language === value && (
                        <Check size={12} className="text-[var(--accent)]" />
                      )}
                    </button>
                  ))}
                </div>
                <div className="mt-2 text-[10px] text-[var(--faint)]">
                  {t("settings.languageLive")}
                </div>
              </div>
            </div>
          </Card>

          <Card>
            <CardHeader
              title={t("settings.window")}
              description={t("settings.privilegesDesc")}
              icon={<LayoutPanelLeft size={14} />}
            />
            <div>
              <SettingsRow
                title={t("settings.autostart")}
                description={t("settings.autostartDesc")}
              >
                <Toggle
                  label={t("settings.autostart")}
                  checked={preferences.autostart}
                  onChange={(value) =>
                    void savePreference({ autostart: value })
                  }
                />
              </SettingsRow>
              <SettingsRow
                title={t("settings.minimizeToTray")}
                description={t("settings.minimizeToTrayDesc")}
              >
                <Toggle
                  label={t("settings.minimizeToTray")}
                  checked={preferences.minimize_to_tray}
                  onChange={(value) =>
                    void savePreference({ minimize_to_tray: value })
                  }
                />
              </SettingsRow>
              <SettingsRow
                title={t("settings.closeToTray")}
                description={t("settings.closeToTrayDesc")}
              >
                <Toggle
                  label={t("settings.closeToTray")}
                  checked={preferences.close_to_tray}
                  onChange={(value) =>
                    void savePreference({ close_to_tray: value })
                  }
                />
              </SettingsRow>
              <SettingsRow
                title={t("settings.alwaysOnTop")}
                description={t("settings.alwaysOnTopDesc")}
              >
                <Toggle
                  label={t("settings.alwaysOnTop")}
                  checked={preferences.always_on_top}
                  onChange={(value) =>
                    void savePreference({ always_on_top: value })
                  }
                />
              </SettingsRow>
              <SettingsRow
                title={t("settings.startup_sound")}
                description={t("settings.startup_sound_desc")}
              >
                <Toggle
                  label={t("settings.startup_sound")}
                  checked={preferences.startup_sound_enabled}
                  onChange={(value) =>
                    void savePreference({ startup_sound_enabled: value })
                  }
                />
              </SettingsRow>
            </div>
          </Card>

          <Card>
            <CardHeader
              title={t("settings.systemInfo")}
              description={t("settings.systemInfoDesc")}
              icon={<MonitorCog size={14} />}
              action={
                <Button
                  size="sm"
                  variant="secondary"
                  icon={<ScanLine size={12} />}
                  loading={scanning}
                  onClick={() => void scan()}
                >
                  {t("settings.scan")}
                </Button>
              }
            />
            <div className="p-4">
              {scanning ? (
                <div className="grid grid-cols-2 gap-2">
                  {Array.from({ length: 8 }).map((_, index) => (
                    <div key={index} className="skeleton h-12 w-full" />
                  ))}
                </div>
              ) : systemInfo ? (
                <div className="grid grid-cols-2 gap-2">
                  <InfoCard
                    icon={<Cpu size={13} />}
                    label={t("settings.cpu")}
                    value={systemInfo.cpu}
                    sub={systemInfo.cores}
                  />
                  <InfoCard
                    icon={<MonitorCog size={13} />}
                    label={t("settings.gpu")}
                    value={systemInfo.gpu}
                    sub={`${t("settings.vram")}: ${systemInfo.vram}`}
                  />
                  <InfoCard
                    icon={<MemoryStick size={13} />}
                    label={t("settings.ram")}
                    value={systemInfo.ram}
                    sub={systemInfo.ram_speed}
                  />
                  <InfoCard
                    icon={<CircuitBoard size={13} />}
                    label={t("settings.motherboard")}
                    value={systemInfo.motherboard}
                    sub={systemInfo.bios}
                  />
                  <InfoCard
                    icon={<Disc3 size={13} />}
                    label={t("settings.disk")}
                    value={systemInfo.disks.map((disk) => disk.model).join(", ") || "—"}
                    sub={systemInfo.disks
                      .map((disk) => `${disk.size} ${disk.type}`)
                      .join(" · ")}
                    className="col-span-2"
                  />
                  <InfoCard
                    icon={<ShieldCheck size={13} />}
                    label={t("dashboard.os")}
                    value={systemInfo.os}
                    sub={systemInfo.hostname}
                  />
                  <InfoCard
                    icon={<InfoIcon size={13} />}
                    label={t("common.version")}
                    value={APP_VERSION_LABEL}
                    sub={
                      snapshot?.is_portable
                        ? t("settings.distPortable")
                        : t("settings.distInstalled")
                    }
                  />
                </div>
              ) : (
                <div className="flex flex-col items-center justify-center rounded-[9px] border border-dashed border-[var(--border-strong)] px-4 py-8 text-center">
                  <ScanLine size={20} className="mb-2 text-[var(--faint)]" />
                  <div className="text-[11.5px] font-medium text-[var(--text-soft)]">
                    {t("settings.systemInfo")}
                  </div>
                  <div className="mt-1 text-[10px] text-[var(--muted)]">
                    {t("settings.systemInfoDesc")}
                  </div>
                </div>
              )}
            </div>
          </Card>
        </div>

        <div className="col-span-5 space-y-4">
          <Card>
            <CardHeader
              title={t("settings.privileges")}
              description={t("settings.privilegesDesc")}
              icon={<ShieldCheck size={14} />}
            />
            <div className="p-4">
              <div className="flex items-center justify-between rounded-[9px] border border-[var(--border)] bg-[var(--bg-elevated)] px-3 py-3">
                <div className="flex items-center gap-2.5">
                  <div
                    className={cn(
                      "grid h-8 w-8 place-items-center rounded-[8px]",
                      isAdmin
                        ? "bg-[var(--success-soft)] text-[var(--success)]"
                        : "bg-[var(--warning-soft)] text-[var(--warning)]",
                    )}
                  >
                    {isAdmin ? (
                      <ShieldCheck size={16} />
                    ) : (
                      <ShieldAlert size={16} />
                    )}
                  </div>
                  <div>
                    <div className="text-[11.5px] font-semibold text-[var(--text)]">
                      {isAdmin ? t("common.admin") : t("common.standardUser")}
                    </div>
                    <div className="text-[9.5px] text-[var(--muted)]">
                      {t("settings.privilegesDesc")}
                    </div>
                  </div>
                </div>
                {!isAdmin && (
                  <Button
                    size="sm"
                    variant="secondary"
                    icon={<RefreshCcw size={12} />}
                    onClick={() => void relaunch()}
                  >
                    {t("common.admin")}
                  </Button>
                )}
              </div>
            </div>
          </Card>

          <Card>
            <CardHeader
              title={t("settings.about")}
              description={t("settings.aboutDesc")}
              icon={<Info size={14} />}
            />
            <div className="space-y-3 p-4">
              <div className="flex items-center justify-between">
                <div>
                  <div className="text-[12px] font-semibold">
                    {t("settings.version", {
                      version: APP_VERSION_LABEL,
                    })}
                  </div>
                  <div className="text-[9.5px] text-[var(--faint)]">
                    {snapshot?.is_portable
                      ? t("settings.distPortable")
                      : t("settings.distInstalled")}
                  </div>
                </div>
                <Badge tone="accent">WinCore X</Badge>
              </div>

              <div className="flex items-center justify-between rounded-[9px] border border-[var(--border)] bg-[var(--bg-elevated)] px-3 py-2.5">
                <div className="min-w-0 pr-3">
                  <div className="text-[11px] font-semibold text-[var(--text)]">
                    {t("settings.autoUpdateCheck")}
                  </div>
                  <div className="mt-0.5 text-[9.5px] leading-[1.45] text-[var(--muted)]">
                    {isPortable
                      ? t("settings.portableUpdateDisabled")
                      : t("settings.autoUpdateCheckDesc")}
                  </div>
                </div>
                <Toggle
                  label={t("settings.autoUpdateCheck")}
                  checked={isPortable ? false : preferences.auto_update_check}
                  disabled={isPortable}
                  onChange={(value) =>
                    void savePreference({ auto_update_check: value })
                  }
                />
              </div>

              <div className="flex items-center justify-between text-[9.5px]">
                <span className="text-[var(--faint)]">
                  {t("settings.lastCheck")}
                </span>
                <span className="font-medium text-[var(--muted)]">
                  {preferences.last_update_check
                    ? formatCheckTime(preferences.last_update_check)
                    : t("settings.lastCheckNever")}
                </span>
              </div>
              {preferences.last_update_result && (
                <div className="flex items-center justify-between gap-2 text-[9.5px]">
                  <span className="text-[var(--faint)]">
                    {t("settings.lastCheckResult")}
                  </span>
                  <span
                    className={cn(
                      "font-medium",
                      preferences.last_update_result === "error"
                        ? "text-[var(--danger)]"
                        : preferences.last_update_result === "available"
                          ? "text-[var(--accent)]"
                          : "text-[var(--success)]",
                    )}
                  >
                    {t(
                      `settings.lastCheckResult.${preferences.last_update_result}`,
                    )}
                    {preferences.last_update_version
                      ? ` · ${preferences.last_update_version}`
                      : ""}
                  </span>
                </div>
              )}

               {/* Auto RAM Maintenance Card */}
<div className="mt-4">
                  <div className="text-[11px] font-semibold text-[var(--text)]">
                    {t("auto_ram.enabled")}
                  </div>
                  <Toggle
                    label={t("auto_ram.enabled")}
                    checked={preferences.auto_ram.enabled}
                    onChange={(value) =>
                      void savePreference({ auto_ram: { ...preferences.auto_ram, enabled: value } })
                    }
                  />
                  <div className="mt-2 text-[10px] text-[var(--faint)]">
                    {t("auto_ram.status", { usage: preferences.auto_ram.threshold_pct })}
                  </div>
                </div>
                <div className="space-y-2">
                  <div className="mb-2 flex items-center gap-1.5 text-[11px] font-semibold text-[var(--text)]">
                    {t("auto_ram.threshold")}
                  </div>
                  <input
                    type="range"
                    min="50"
                    max="95"
                    step="5"
                    value={preferences.auto_ram.threshold_pct}
                    onChange={(e) =>
                      void savePreference({
                        auto_ram: { ...preferences.auto_ram, threshold_pct: Number(e.target.value) },
                      })
                    }
                    className="w-full rounded-[8px] border border-[var(--border)] bg-[var(--bg-elevated)] px-2 py-1 text-[11px] focus:outline-none focus:border-[var(--accent-border)]"
                  />
                  <div className="mt-2 text-[10px] text-[var(--faint)]">
                    {t("auto_ram.status", { usage: preferences.auto_ram.threshold_pct })}
                  </div>
                </div>
                <div className="space-y-2">
                  <div className="mb-2 flex items-center gap-1.5 text-[11px] font-semibold text-[var(--text)]">
                    {t("auto_ram.interval")}
                  </div>
                  <div className="grid grid-cols-2 gap-2">
                    {[15, 30, 60, 120].map((mins) => (
                      <label key={mins} className="flex flex-col items-center gap-1 cursor-pointer rounded-[8px] border border-[var(--border)] bg-[var(--bg-elevated)] px-2 py-1 text-[11px] transition-colors hover:border-[var(--accent-border)]">
                        <span>{t(`auto_ram.interval.${mins}`)}</span>
                        <Toggle
                          label={t(`auto_ram.interval.${mins}`)}
                          checked={preferences.auto_ram.interval_mins === mins}
                          onChange={(value) =>
                            void savePreference({
                              auto_ram: { ...preferences.auto_ram, interval_mins: value ? mins : 60 },
                            })
                          }
                        />
                      </label>
                    ))}
                  </div>
                  <div className="mt-2 text-[10px] text-[var(--faint)]">
                    {t("auto_ram.status", { usage: preferences.auto_ram.threshold_pct })}
                  </div>
                </div>
                <div className="space-y-2">
                  <div className="mb-2 flex items-center gap-1.5 text-[11px] font-semibold text-[var(--text)]">
                    {t("auto_ram.notify")}
                  </div>
                  <Toggle
                    label={t("auto_ram.notify")}
                    checked={preferences.auto_ram.notify}
                    onChange={(value) =>
                      void savePreference({ auto_ram: { ...preferences.auto_ram, notify: value } })
                    }
                  />
                </div>
              {/* Auto RAM Maintenance Card End */}

              {isPortable && (
                <InlineNotice tone="info" icon={<Info size={13} />}>
                  <div className="space-y-1">
                    <div className="font-semibold">
                      {t("settings.portableUpdateDisabled")}
                    </div>
                    <div>{t("settings.portableUpdateNotice")}</div>
                    {portableRelease && (
                      <div className="font-medium text-[var(--text-soft)]">
                        {t("settings.portableLatest", {
                          version: portableRelease.version,
                        })}
                      </div>
                    )}
                  </div>
                </InlineNotice>
              )}

              <div>
                <label className="field-label">
                  {t("settings.updateEndpoint")}
                </label>
                <div className="flex gap-2">
                  <input
                    className="input cursor-default text-[11px]"
                    value={updaterConfig?.endpoints.join(", ") ?? ""}
                    placeholder={t("settings.updateUnconfigured")}
                    readOnly
                    aria-readonly="true"
                  />
                  <Badge
                    tone={
                      updaterConfig === null
                        ? "neutral"
                        : updaterConfig.configured && updaterConfig.secure
                          ? "success"
                          : "warning"
                    }
                  >
                    {updaterConfig === null
                      ? t("common.loading")
                      : updaterConfig.configured
                        ? updaterConfig.secure
                          ? t("settings.updaterHttps")
                          : t("settings.updaterInsecure")
                        : t("settings.updaterNotConfigured")}
                  </Badge>
                </div>
                <div className="mt-1.5 text-[9.5px] leading-[1.5] text-[var(--faint)]">
                  {t("settings.updateEndpointDesc")}
                </div>
              </div>

              <Button
                variant="secondary"
                className="w-full"
                icon={<RefreshCcw size={13} />}
                loading={updatePhase === "checking"}
                disabled={updaterBusy || updaterConfig === null}
                onClick={() => void checkUpdate()}
              >
                {isPortable
                  ? t("settings.portableCheck")
                  : t("settings.checkUpdate")}
              </Button>

              <button
                type="button"
                onClick={() => void openReleasePage()}
                className="w-full text-center text-[9.5px] font-medium text-[var(--accent)] transition-colors hover:text-[var(--text)]"
              >
                {t("settings.releasePage")}
              </button>

              {updatePhase === "upToDate" && (
                <div className="flex items-center gap-2 text-[10.5px] text-[var(--success)]">
                  <Check size={12} />
                  {t("settings.upToDate")}
                </div>
              )}

              {updateInfo &&
                (updatePhase === "available" ||
                  updatePhase === "downloading" ||
                  updatePhase === "installing" ||
                  updatePhase === "restarting") && (
                  <div className="rounded-[8px] border border-[var(--border)] bg-[var(--bg-elevated)] p-3">
                    <div className="flex items-center justify-between">
                      <span className="text-[11px] font-semibold text-[var(--text)]">
                        {t("settings.updateAvailable", {
                          version: updateInfo.version,
                        })}
                      </span>
                      <Badge tone="accent">{updateInfo.version}</Badge>
                    </div>

                    <div className="mt-2 grid grid-cols-2 gap-2 text-[9.5px]">
                      <div>
                        <div className="text-[var(--faint)]">
                          {t("settings.currentVersion")}
                        </div>
                        <div className="font-semibold text-[var(--text)]">
                          {formatVersionLabel(updateInfo.currentVersion)}
                        </div>
                      </div>
                      <div>
                        <div className="text-[var(--faint)]">
                          {t("settings.newVersion")}
                        </div>
                        <div className="font-semibold text-[var(--text)]">
                          {updateInfo.version}
                        </div>
                      </div>
                      {updateInfo.date && (
                        <div className="col-span-2">
                          <div className="text-[var(--faint)]">
                            {t("settings.releaseDate")}
                          </div>
                          <div className="font-semibold text-[var(--text)]">
                            {formatReleaseDate(updateInfo.date)}
                          </div>
                        </div>
                      )}
                    </div>

                    <div className="mt-2">
                      <div className="text-[9.5px] text-[var(--faint)]">
                        {t("settings.releaseNotes")}
                      </div>
                      <div className="mt-0.5 max-h-28 overflow-y-auto whitespace-pre-wrap text-[10px] leading-[1.5] text-[var(--muted)]">
                        {updateInfo.body?.trim() ||
                          t("settings.noReleaseNotes")}
                      </div>
                    </div>

                    {updatePhase === "available" && (
                      <Button
                        size="sm"
                        variant="primary"
                        className="mt-3 w-full"
                        icon={<Download size={12} />}
                        onClick={() =>
                          isPortable
                            ? void openPortableDownload()
                            : void installUpdate()
                        }
                      >
                        {isPortable
                          ? t("settings.portableDownload")
                          : t("settings.installUpdate")}
                      </Button>
                    )}

                    {(updatePhase === "downloading" ||
                      updatePhase === "installing" ||
                      updatePhase === "restarting") && (
                      <div className="mt-3 space-y-2">
                        <div className="flex items-center justify-between text-[9.5px] text-[var(--muted)]">
                          <span>
                            {updatePhase === "downloading"
                              ? t("settings.downloading")
                              : updatePhase === "installing"
                                ? t("settings.installing")
                                : t("settings.restarting")}
                          </span>
                          {progress.percent !== null && (
                            <span className="font-semibold text-[var(--text)]">
                              {progress.percent}%
                            </span>
                          )}
                        </div>
                        <div className="h-1.5 overflow-hidden rounded-full bg-[var(--border)]">
                          <div
                            className="h-full rounded-full bg-[var(--accent)] transition-[width] duration-200"
                            style={{
                              width: `${
                                progress.percent ??
                                (updatePhase === "downloading" ? 5 : 100)
                              }%`,
                            }}
                          />
                        </div>
                        <div className="flex items-center justify-between gap-2 text-[9px] text-[var(--faint)]">
                          <span>
                            {formatBytes(progress.downloaded)}
                            {progress.total
                              ? ` / ${formatBytes(progress.total)}`
                              : ""}
                          </span>
                          {updatePhase === "downloading" && (
                            <span>{t("settings.downloadNotCancelable")}</span>
                          )}
                        </div>
                        {updatePhase === "installing" && (
                          <div className="text-[9.5px] text-[var(--muted)]">
                            {t("settings.awaitingInstall")}
                          </div>
                        )}
                        {updatePhase === "restarting" && (
                          <div className="text-[9.5px] text-[var(--success)]">
                            {t("settings.restartPending")}
                          </div>
                        )}
                      </div>
                    )}
                  </div>
                )}

              {updatePhase === "error" && updateError && (
                <div className="rounded-[8px] border border-[var(--border)] bg-[var(--bg-elevated)] p-3">
                  <div className="flex items-start gap-2 text-[10.5px] text-[var(--danger)]">
                    <TriangleAlert size={12} className="mt-0.5 flex-none" />
                    <div className="min-w-0">
                      <div className="font-semibold">
                        {updateErrorTitle(updateError.kind)}
                      </div>
                      <div className="mt-0.5 leading-[1.5] text-[var(--muted)]">
                        {updateError.message}
                      </div>
                      {updateError.kind === "signature" && (
                        <div className="mt-1 leading-[1.5] text-[var(--muted)]">
                          {t("settings.updateError.signatureBlocked")}
                        </div>
                      )}
                    </div>
                  </div>
                  <Button
                    size="sm"
                    variant="secondary"
                    className="mt-2 w-full"
                    icon={<RefreshCcw size={12} />}
                    onClick={() => void checkUpdate()}
                  >
                    {t("settings.retry")}
                  </Button>
                </div>
              )}
            </div>
          </Card>

          <Card>
            <CardHeader
              title={t("settings.dangerZone")}
              description={t("settings.resetPreferencesDesc")}
              icon={<RotateCcw size={14} />}
            />
            <div className="p-4">
              <Button
                variant="danger"
                className="w-full"
                icon={<RotateCcw size={13} />}
                onClick={() => void reset()}
              >
                {t("settings.resetPreferences")}
              </Button>
            </div>
          </Card>

          <InlineNotice tone="info" icon={<Globe2 size={14} />}>
            {t("settings.aboutDesc")} Windows 10 / 11 · 64-bit
          </InlineNotice>
        </div>
      </div>
    </div>
  );
}

function InfoCard({
  icon,
  label,
  value,
  sub,
  className,
}: {
  icon: ReactNode;
  label: string;
  value: string;
  sub?: string;
  className?: string;
}) {
  return (
    <div
      className={cn(
        "rounded-[8px] border border-[var(--border)] bg-[var(--bg-elevated)] px-3 py-2.5",
        className,
      )}
    >
      <div className="flex items-center gap-1.5 text-[9px] text-[var(--faint)]">
        <span className="text-[var(--accent)]">{icon}</span>
        {label}
      </div>
      <div className="mt-1 line-clamp-1 text-[11px] font-semibold text-[var(--text)]">
        {value}
      </div>
      {sub && (
        <div className="mt-0.5 line-clamp-1 text-[9px] text-[var(--muted)]">
          {sub}
        </div>
      )}
    </div>
  );
}
