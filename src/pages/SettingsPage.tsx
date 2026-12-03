import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import {
  Check,
  ChevronRight,
  Download,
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
  Sun,
  Info as InfoIcon,
  Cpu,
  MemoryStick,
  CircuitBoard,
  Database,
  Disc3,
} from "lucide-react";
import { api, normalizeError } from "../lib/api";
import { useApp } from "../lib/app-context";
import { useI18n } from "../lib/i18n";
import type { SystemInfo, UpdateCheck } from "../lib/types";
import { cn } from "../lib/utils";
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
  const [systemInfo, setSystemInfo] = useState<SystemInfo | null>(null);
  const [scanning, setScanning] = useState(false);
  const [endpoint, setEndpoint] = useState(preferences.update_endpoint);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [update, setUpdate] = useState<UpdateCheck | null>(null);

  useEffect(() => {
    setEndpoint(preferences.update_endpoint);
  }, [preferences.update_endpoint]);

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

  const saveEndpoint = async () => {
    const value = endpoint.trim();
    if (value && !/^https:\/\/[^\s]+$/i.test(value)) {
      toast.warning(t("settings.invalidEndpoint"));
      return;
    }
    await savePreference({ update_endpoint: value }, t("common.saved"));
    setUpdate(null);
  };

  const checkUpdate = async () => {
    if (!preferences.update_endpoint) {
      toast.warning(t("settings.updateUnconfigured"));
      return;
    }
    setCheckingUpdate(true);
    setUpdate(null);
    try {
      const result = await api.checkUpdate(preferences.update_endpoint);
      setUpdate(result);
      if (!result.configured || result.error) {
        toast.warning(t("settings.updateCheckFailed"), result.error ?? undefined);
      } else if (result.available) {
        toast.info(
          t("settings.updateAvailable", {
            version: result.latest_version ?? "",
          }),
        );
      } else {
        toast.success(t("settings.upToDate"));
      }
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setCheckingUpdate(false);
    }
  };

  const openUpdate = async () => {
    if (!update?.download_url) return;
    try {
      await api.openExternalUrl(update.download_url);
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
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
          <Badge tone={isAdmin ? "success" : "warning"}>
            {isAdmin ? (
              <ShieldCheck size={11} />
            ) : (
              <ShieldAlert size={11} />
            )}
            {isAdmin ? t("common.admin") : t("common.standardUser")}
          </Badge>
        }
      />

      <div className="grid grid-cols-12 gap-4">
        <div className="col-span-7 space-y-4">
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
                    value={snapshot?.app_version ?? "1.0.0"}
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
                      version: snapshot?.app_version ?? "1.0.0",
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

              <div>
                <label className="field-label">
                  {t("settings.updateEndpoint")}
                </label>
                <div className="flex gap-2">
                  <input
                    className="input text-[11px]"
                    value={endpoint}
                    placeholder="https://example.com/wincorex/latest.json"
                    onChange={(event) => setEndpoint(event.target.value)}
                  />
                  <Button size="sm" variant="secondary" onClick={() => void saveEndpoint()}>
                    {t("common.save")}
                  </Button>
                </div>
                <div className="mt-1.5 text-[9.5px] leading-[1.5] text-[var(--faint)]">
                  {t("settings.updateEndpointDesc")}
                </div>
              </div>

              <Button
                variant="secondary"
                className="w-full"
                icon={<RefreshCcw size={13} />}
                loading={checkingUpdate}
                onClick={() => void checkUpdate()}
              >
                {t("settings.checkUpdate")}
              </Button>

              {update && (
                <div className="rounded-[8px] border border-[var(--border)] bg-[var(--bg-elevated)] p-3">
                  {update.available ? (
                    <>
                      <div className="flex items-center justify-between">
                        <span className="text-[11px] font-semibold text-[var(--text)]">
                          {t("settings.updateAvailable", {
                            version: update.latest_version ?? "",
                          })}
                        </span>
                        <Badge tone="accent">{update.latest_version}</Badge>
                      </div>
                      {update.notes && (
                        <div className="mt-1.5 line-clamp-3 text-[10px] leading-[1.5] text-[var(--muted)]">
                          {update.notes}
                        </div>
                      )}
                      {update.download_url && (
                        <Button
                          size="sm"
                          variant="primary"
                          className="mt-2 w-full"
                          icon={<Download size={12} />}
                          onClick={() => void openUpdate()}
                        >
                          {t("settings.downloadUpdate")}
                        </Button>
                      )}
                    </>
                  ) : (
                    <div className="flex items-center gap-2 text-[10.5px] text-[var(--success)]">
                      <Check size={12} />
                      {update.error
                        ? update.error
                        : update.configured
                          ? t("settings.upToDate")
                          : t("settings.updateUnconfigured")}
                    </div>
                  )}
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
