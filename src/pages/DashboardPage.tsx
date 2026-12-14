import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import {
  ArrowRight,
  BrainCircuit,
  Check,
  ChevronRight,
  CircleGauge,
  Clock3,
  Cpu,
  Database,
  Eraser,
  Globe2,
  HardDrive,
  History,
  MemoryStick,
  RefreshCw,
  Shield,
  ShieldAlert,
  Sparkles,
  Trash2,
  Zap,
} from "lucide-react";
import { api, normalizeError } from "../lib/api";
import { useApp } from "../lib/app-context";
import { useI18n } from "../lib/i18n";
import type {
  HistoryEntry,
  SmartAnalysis,
  SmartSuggestion,
} from "../lib/types";
import {
  cn,
  formatBytes,
  formatDate,
  formatUptime,
  percentage,
} from "../lib/utils";
import { useConfirm } from "../components/ConfirmProvider";
import { useToast } from "../components/ToastProvider";
import { isFeatureAllowed, isPageAllowed } from "../lib/profiles";
import { APP_VERSION_LABEL } from "../lib/version";
import { GaugeRing, UsageChart } from "../components/charts";
import { Badge, RiskBadge, StatusDot } from "../components/Badges";
import {
  Button,
  Card,
  CardHeader,
  EmptyState,
  InlineNotice,
  PageHeader,
  Progress,
} from "../components/ui";
import type { PageId } from "../components/Sidebar";

function UsageTone(value: number) {
  return value >= 90 ? "danger" : value >= 72 ? "warning" : "accent";
}

export function DashboardPage({
  onNavigate,
}: {
  onNavigate: (page: PageId) => void;
}) {
  const { t, language } = useI18n();
  const {
    snapshot,
    metrics,
    isAdmin,
    refreshSnapshot,
    loading,
    backendError,
    preferences,
  } = useApp();
  const profile = preferences.profile;
  const { confirm } = useConfirm();
  const toast = useToast();
  const [history, setHistory] = useState<HistoryEntry[]>([]);
  const [analysis, setAnalysis] = useState<SmartAnalysis | null>(null);
  const [selected, setSelected] = useState<string[]>([]);
  const [analyzing, setAnalyzing] = useState(false);
  const [applying, setApplying] = useState(false);
  const [quickBusy, setQuickBusy] = useState<string | null>(null);
  const showSmart = isFeatureAllowed(profile, "dashboard.smart");
  const showQuickClean = isFeatureAllowed(profile, "dashboard.quickClean");
  const showQuickMemory = isFeatureAllowed(profile, "dashboard.quickMemory");
  const showQuickDns = isPageAllowed(profile, "dns");
  const showQuickHistory = isFeatureAllowed(profile, "dashboard.quickHistory");
  const showRecent = isFeatureAllowed(profile, "dashboard.recent");
  const hasAnyQuickAction = showQuickClean || showQuickMemory || showQuickDns || showQuickHistory;

  useEffect(() => {
    if (showRecent) {
      let active = true;
      api
        .history()
        .then((items) => {
          if (active) setHistory(items.slice(0, 4));
        })
        .catch(() => undefined);
      return () => {
        active = false;
      };
    }
    // When !showRecent: preserve history state; do NOT clear it.
  }, [showRecent]);

  const ramPercent = snapshot ? percentage(snapshot.ram_used, snapshot.ram_total) : 0;
  const visibleSuggestions = (analysis?.suggestions ?? []).filter(
    (item) => item.id !== "startup_apps" || isPageAllowed(profile, "tools"),
  );
  const cpu = snapshot?.cpu_percent ?? 0;
  const diskUsed = snapshot
    ? snapshot.disks.reduce((total, disk) => total + (disk.total - disk.free), 0)
    : 0;
  const diskTotal = snapshot
    ? snapshot.disks.reduce((total, disk) => total + disk.total, 0)
    : 0;
  const diskPercent = percentage(diskUsed, diskTotal);
  const health = snapshot?.health;

  const showError = (error: unknown) => {
    const normalized = normalizeError(error);
    toast.error(t("error.prefix"), normalized.message);
  };

  const runQuickClean = async () => {
    const result = await confirm({
      title: t("dashboard.quickClean"),
      description: t("opt.cleanDesc"),
      impact: t("opt.cleanImpact"),
      risk: "safe",
      backupSupported: false,
      confirmLabel: t("dashboard.quickClean"),
    });
    if (!result.confirmed) return;
    setQuickBusy("clean");
    try {
      const cleanup = await api.runCleanup(
        ["temp", "dns_cache", "thumbnail"],
        false,
      );
      toast.success(
        t("opt.cleanSuccess"),
        `${formatBytes(cleanup.freed_bytes)} · ${cleanup.removed_files} ${t("opt.removed").toLowerCase()}`,
      );
      setHistory(await api.history().then((items) => items.slice(0, 4)));
      await refreshSnapshot();
    } catch (error) {
      showError(error);
    } finally {
      setQuickBusy(null);
    }
  };

  const runQuickDns = async () => {
    const result = await confirm({
      title: t("dashboard.quickDns"),
      description: t("clean.dns_cache.desc"),
      impact: t("opt.cleanImpact"),
      risk: "safe",
      backupSupported: false,
    });
    if (!result.confirmed) return;
    setQuickBusy("dns");
    try {
      const cleanup = await api.runCleanup(["dns_cache"], false);
      toast.success(t("clean.dns_cache"), t("common.success"));
      setHistory(await api.history().then((items) => items.slice(0, 4)));
      void cleanup;
    } catch (error) {
      showError(error);
    } finally {
      setQuickBusy(null);
    }
  };

  const cleanRam = async () => {
    const result = await confirm({
      title: t("memory.clean"),
      description: t("memory.cleanDesc"),
      impact: t("memory.note"),
      risk: "safe",
      backupSupported: false,
    });
    if (!result.confirmed) return;
    setQuickBusy("memory");
    try {
      const info = await api.cleanMemory();
      toast.success(
        t("memory.cleanTitle"),
        `${t("memory.free")}: ${formatBytes(info.free)}`,
      );
      await refreshSnapshot();
    } catch (error) {
      showError(error);
    } finally {
      setQuickBusy(null);
    }
  };

  const analyze = async () => {
    setAnalyzing(true);
    try {
      const result = await api.analyzeSmart();
      setAnalysis(result);
      setSelected(
        result.suggestions
          .filter((item) => item.actionable && item.recommended)
          .map((item) => item.id),
      );
    } catch (error) {
      showError(error);
    } finally {
      setAnalyzing(false);
    }
  };

  const applySmart = async () => {
    if (selected.length === 0) {
      toast.warning(t("smart.selectAtLeast"));
      return;
    }
    const needsBackup = selected.some(
      (id) => id === "visual_effects" || id === "startup_apps",
    );
    const result = await confirm({
      title: t("dashboard.smart"),
      description: `${selected.length} ${t("common.actions").toLowerCase()}`,
      impact: t("opt.cleanImpact"),
      risk: "attention",
      backupSupported: needsBackup,
      requiresAdmin: selected.some((id) => id !== "dns_cache"),
      confirmLabel: t("smart.applySelected"),
    });
    if (!result.confirmed) return;
    setApplying(true);
    try {
      await api.applySmartActions(selected, result.backup);
      toast.success(t("dashboard.smartApplied"), t("smart.applied"));
      setAnalysis(null);
      setSelected([]);
      setHistory(await api.history().then((items) => items.slice(0, 4)));
      await refreshSnapshot();
    } catch (error) {
      showError(error);
    } finally {
      setApplying(false);
    }
  };

  const toggleSuggestion = (item: SmartSuggestion) => {
    if (!item.actionable) {
      const target = item.id === "startup_apps" ? "tools" : "optimization";
      if (isPageAllowed(profile, target)) onNavigate(target);
      return;
    }
    setSelected((previous) =>
      previous.includes(item.id)
        ? previous.filter((id) => id !== item.id)
        : [...previous, item.id],
    );
  };

  return (
    <div className="reveal mx-auto w-full max-w-[1420px]">
      <PageHeader
        eyebrow={t("dashboard.eyebrow")}
        title={t("dashboard.greeting")}
        description={
          <span className="block">
            {t("dashboard.subtitle", {
              host: snapshot?.hostname ?? "—",
            })}
            <span className="welcome-fade mt-1.5 flex items-center gap-1.5 text-[11px] font-semibold text-[var(--accent)]">
              <Sparkles size={11} />
              {t("dashboard.welcome")}
            </span>
          </span>
        }
        action={
          <div className="flex items-center gap-2">
            {profile && (
              <Badge tone="accent">{t(`profile.${profile}.name`)}</Badge>
            )}
            <span className="flex items-center gap-2 rounded-[7px] border border-[var(--border)] bg-[var(--panel)] px-2.5 py-1.5 text-[10.5px] text-[var(--muted)]">
              <span className="status-dot pulse-soft" />
              {t("dashboard.live")}
            </span>
            <Button
              variant="ghost"
              size="sm"
              icon={<RefreshCw size={13} />}
              onClick={() => void refreshSnapshot()}
            >
              {t("common.refresh")}
            </Button>
          </div>
        }
      />

      {backendError && (
        <div className="mb-4">
          <InlineNotice
            tone="danger"
            icon={<ShieldAlert size={15} />}
            title={t("error.prefix")}
          >
            {backendError}
          </InlineNotice>
        </div>
      )}

      {!isAdmin && !loading && (
        <div className="mb-4">
          <InlineNotice
            tone="warning"
            icon={<Shield size={15} />}
            title={t("common.standardUser")}
          >
            <div className="flex flex-wrap items-center justify-between gap-3">
              <span>{t("dashboard.adminBanner")}</span>
              <button
                type="button"
                onClick={() => onNavigate("settings")}
                className="text-[11px] font-semibold text-[var(--warning)] hover:opacity-80"
              >
                {t("dashboard.relaunchAdmin")}
              </button>
            </div>
          </InlineNotice>
        </div>
      )}

      <div className="grid grid-cols-12 gap-4">
        <Card className="col-span-4 overflow-hidden p-4">
          <div className="flex items-start justify-between">
            <div className="flex items-center gap-2">
              <div className="grid h-7 w-7 place-items-center rounded-[7px] border border-[var(--border)] bg-[var(--panel-2)] text-[var(--accent)]">
                <Cpu size={14} />
              </div>
              <div>
                <div className="text-[11.5px] font-semibold text-[var(--text)]">
                  {t("dashboard.cpu")}
                </div>
                <div className="text-[9.5px] text-[var(--faint)]">
                  {t("dashboard.cpuCores", {
                    count: Math.round(cpu),
                  })}
                </div>
              </div>
            </div>
            <Badge tone={cpu > 85 ? "warning" : "accent"}>
              {cpu > 85 ? t("risk.attention") : "Realtime"}
            </Badge>
          </div>
          <div className="mt-4">
            <GaugeRing
              value={cpu}
              label={t("dashboard.used")}
              sublabel={t("dashboard.uptime") + ": " + (snapshot ? formatUptime(snapshot.uptime_secs, language) : "—")}
              size={82}
              tone={UsageTone(cpu)}
            />
          </div>
        </Card>

        <Card className="col-span-4 p-4">
          <div className="flex items-start justify-between">
            <div className="flex items-center gap-2">
              <div className="grid h-7 w-7 place-items-center rounded-[7px] border border-[var(--border)] bg-[var(--panel-2)] text-[var(--info)]">
                <MemoryStick size={14} />
              </div>
              <div>
                <div className="text-[11.5px] font-semibold text-[var(--text)]">
                  {t("dashboard.ram")}
                </div>
                <div className="text-[9.5px] text-[var(--faint)]">
                  {snapshot
                    ? `${formatBytes(snapshot.ram_total)} ${t("dashboard.total").toLowerCase()}`
                    : "—"}
                </div>
              </div>
            </div>
            <Badge tone={ramPercent > 85 ? "warning" : "info"}>
              {Math.round(ramPercent)}%
            </Badge>
          </div>
          <div className="mt-4">
            <GaugeRing
              value={ramPercent}
              label={snapshot ? formatBytes(snapshot.ram_used) : "—"}
              sublabel={`${t("dashboard.free")}: ${snapshot ? formatBytes(snapshot.ram_free) : "—"}`}
              size={82}
              tone={UsageTone(ramPercent)}
            />
          </div>
        </Card>

        <Card className="col-span-4 p-4">
          <div className="flex items-start justify-between">
            <div className="flex items-center gap-2">
              <div className="grid h-7 w-7 place-items-center rounded-[7px] border border-[var(--border)] bg-[var(--panel-2)] text-[var(--accent)]">
                <HardDrive size={14} />
              </div>
              <div>
                <div className="text-[11.5px] font-semibold text-[var(--text)]">
                  {t("dashboard.disk")}
                </div>
                <div className="text-[9.5px] text-[var(--faint)]">
                  {snapshot
                    ? t("dashboard.diskSummary", {
                        count: snapshot.disks.length,
                      })
                    : "—"}
                </div>
              </div>
            </div>
            <Badge tone={diskPercent > 88 ? "warning" : "accent"}>
              {Math.round(diskPercent)}%
            </Badge>
          </div>
          <div className="mt-4">
            <GaugeRing
              value={diskPercent}
              label={formatBytes(diskTotal - diskUsed)}
              sublabel={`${t("dashboard.free")} / ${formatBytes(diskTotal)}`}
              size={82}
              tone={UsageTone(diskPercent)}
            />
          </div>
        </Card>

        <Card className="col-span-8">
          <CardHeader
            title={t("memory.liveGraph")}
            description={t("dashboard.subtitle", {
              host: snapshot?.hostname ?? "—",
            })}
            icon={<CircleGauge size={14} />}
            action={
              <div className="flex items-center gap-3 text-[10px] text-[var(--muted)]">
                <span className="flex items-center gap-1.5">
                  <span className="h-1.5 w-1.5 rounded-full bg-[var(--accent)]" />
                  CPU
                </span>
                <span className="flex items-center gap-1.5">
                  <span className="h-1.5 w-1.5 rounded-full bg-[var(--info)]" />
                  RAM
                </span>
              </div>
            }
          />
          <div className="px-4 pb-2 pt-3">
            <UsageChart data={metrics} height={162} />
          </div>
        </Card>

        <Card className="col-span-4">
          <CardHeader
            title={t("dashboard.health")}
            icon={<Shield size={14} />}
            action={
              <Badge
                tone={
                  health?.status === "critical"
                    ? "danger"
                    : health?.status === "attention"
                      ? "warning"
                      : "success"
                }
              >
                <StatusDot status={health?.status ?? "normal"} />
                {health?.status === "critical"
                  ? t("dashboard.healthCritical")
                  : health?.status === "attention"
                    ? t("dashboard.healthAttention")
                    : t("dashboard.healthHealthy")}
              </Badge>
            }
          />
          <div className="p-4">
            <div className="flex items-end gap-2">
              <span className="numeric text-[34px] font-semibold leading-none tracking-[-0.04em]">
                {health?.score ?? "—"}
              </span>
              <span className="mb-1 text-[11px] text-[var(--muted)]">/ 100</span>
              <div className="ml-auto mb-0.5 text-[10px] text-[var(--faint)]">
                {t("system.healthScore")}
              </div>
            </div>
            <Progress
              value={health?.score ?? 0}
              className="mt-3"
              tone={
                health?.status === "critical"
                  ? "danger"
                  : health?.status === "attention"
                    ? "warning"
                    : "success"
              }
            />
            <div className="mt-4 space-y-2">
              {(health?.issues?.length ?? 0) === 0 ? (
                <div className="flex items-center gap-2 text-[11px] text-[var(--muted)]">
                  <div className="grid h-5 w-5 place-items-center rounded-full bg-[var(--success-soft)] text-[var(--success)]">
                    <Check size={11} />
                  </div>
                  {t("issue.healthy")}
                </div>
              ) : (
                health?.issues.slice(0, 4).map((issue) => (
                  <div
                    key={issue}
                    className="flex items-start gap-2 text-[11px] leading-[1.45] text-[var(--text-soft)]"
                  >
                    <span
                      className={cn(
                        "mt-1.5 h-1.5 w-1.5 flex-none rounded-full",
                        issue === "disk_low" || issue === "ram_high"
                          ? "bg-[var(--warning)]"
                          : "bg-[var(--faint)]",
                      )}
                    />
                    {t(`issue.${issue}`)}
                  </div>
                ))
              )}
            </div>
            <div className="mt-4 flex items-center justify-between border-t border-[var(--border)] pt-3 text-[10px] text-[var(--faint)]">
              <span>{snapshot?.os_name ?? "—"}</span>
              <span>{APP_VERSION_LABEL}</span>
            </div>
          </div>
        </Card>

        {showSmart && (
          <Card className="col-span-8 overflow-hidden">
            <div className="relative">
              <div className="hero-glow" />
              <div className="relative flex items-start justify-between gap-4 px-4 pb-3 pt-4">
                <div className="flex items-start gap-2.5">
                  <div className="grid h-8 w-8 place-items-center rounded-[8px] border border-[var(--accent-border)] bg-[var(--accent-soft)] text-[var(--accent)]">
                    <BrainCircuit size={16} />
                  </div>
                  <div>
                    <div className="flex items-center gap-2">
                      <h3 className="font-display text-[13.5px] font-semibold">
                        {t("dashboard.smart")}
                      </h3>
                      <Badge tone="accent">{t("common.recommended")}</Badge>
                    </div>
                    <p className="mt-0.5 max-w-[460px] text-[11px] leading-[1.5] text-[var(--muted)]">
                      {t("dashboard.smartDesc")}
                    </p>
                  </div>
                </div>
                {!analysis && (
                  <Button
                    variant="primary"
                    size="sm"
                    icon={<Zap size={13} />}
                    loading={analyzing}
                    onClick={() => void analyze()}
                  >
                    {analyzing ? t("smart.analyzing") : t("dashboard.smartStart")}
                  </Button>
                )}
              </div>

            {analyzing && (
              <div className="mx-4 mb-4 rounded-[9px] border border-[var(--border)] bg-[var(--bg-elevated)] p-3">
                <div className="mb-2 flex items-center justify-between text-[11px] text-[var(--text-soft)]">
                  <span>{t("dashboard.analyzingHint")}</span>
                  <span className="spinner text-[var(--accent)]" />
                </div>
                <div className="space-y-2">
                  <div className="skeleton h-2 w-full" />
                  <div className="skeleton h-2 w-[83%]" />
                  <div className="skeleton h-2 w-[68%]" />
                </div>
              </div>
            )}

            {analysis && !analyzing && (
              <div className="px-4 pb-4">
                <div className="mb-3 flex items-center justify-between">
                  <span className="text-[11px] text-[var(--muted)]">
                    {visibleSuggestions.length > 0
                      ? t("dashboard.smartFound", {
                          count: visibleSuggestions.length,
                        })
                      : t("smart.noSuggestions")}
                  </span>
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      className="text-[10.5px] text-[var(--muted)] hover:text-[var(--text)]"
                      onClick={() => setAnalysis(null)}
                    >
                      {t("common.close")}
                    </button>
                    <Button
                      variant="primary"
                      size="sm"
                      loading={applying}
                      disabled={selected.length === 0}
                      onClick={() => void applySmart()}
                    >
                      {t("smart.applySelected")}
                    </Button>
                  </div>
                </div>
                <div className="grid gap-1.5">
                  {visibleSuggestions.map((item) => {
                    const checked = selected.includes(item.id);
                    return (
                      <button
                        key={item.id}
                        type="button"
                        onClick={() => toggleSuggestion(item)}
                        className={cn(
                          "flex items-start gap-2.5 rounded-[8px] border px-2.5 py-2 text-left transition-colors",
                          item.actionable && checked
                            ? "border-[var(--accent-border)] bg-[var(--accent-soft)]"
                            : "border-[var(--border)] bg-[var(--bg-elevated)] hover:border-[var(--border-strong)]",
                        )}
                      >
                        {item.actionable ? (
                          <span
                            className={cn(
                              "mt-0.5 grid h-4 w-4 flex-none place-items-center rounded-[4px] border",
                              checked
                                ? "border-[var(--accent)] bg-[var(--accent)] text-[#041312]"
                                : "border-[var(--border-strong)]",
                            )}
                          >
                            {checked && <Check size={10} strokeWidth={3} />}
                          </span>
                        ) : (
                          <span className="mt-1 h-1.5 w-1.5 flex-none rounded-full bg-[var(--warning)]" />
                        )}
                        <span className="min-w-0 flex-1">
                          <span className="flex items-center gap-2 text-[11.5px] font-medium text-[var(--text)]">
                            {t(`smart.${item.id}`)}
                            {item.estimated_bytes !== null &&
                              item.estimated_bytes > 0 && (
                                <span className="text-[9.5px] font-normal text-[var(--faint)]">
                                  ~{formatBytes(item.estimated_bytes)}
                                </span>
                              )}
                          </span>
                          <span className="mt-0.5 block text-[10px] leading-[1.45] text-[var(--muted)]">
                            {t(`smart.${item.id}.desc`)}
                          </span>
                        </span>
                        {!item.actionable && (
                          <ChevronRight
                            size={13}
                            className="mt-1 flex-none text-[var(--faint)]"
                          />
                        )}
                      </button>
                    );
                  })}
                </div>
              </div>
            )}

            {!analysis && !analyzing && (
              <div className="grid grid-cols-3 gap-2 border-t border-[var(--border)] bg-[var(--bg-elevated)] px-4 py-2.5">
                <div className="flex items-center gap-1.5 text-[10px] text-[var(--muted)]">
                  <Trash2 size={11} className="text-[var(--accent)]" />
                  {t("smart.temp_files")}
                </div>
                <div className="flex items-center gap-1.5 text-[10px] text-[var(--muted)]">
                  <Globe2 size={11} className="text-[var(--accent)]" />
                  {t("smart.dns_cache")}
                </div>
                <div className="flex items-center gap-1.5 text-[10px] text-[var(--muted)]">
                  <Sparkles size={11} className="text-[var(--accent)]" />
                  {t("smart.startup_apps")}
                </div>
              </div>
            )}
          </div>
        </Card>
        )}

        {hasAnyQuickAction && (
          <Card className="col-span-4">
            <CardHeader
              title={t("dashboard.quickActions")}
              icon={<Zap size={14} />}
            />
            <div className="grid grid-cols-2 gap-2 p-3">
              {showQuickClean && (
                <QuickAction
                  icon={<Eraser size={14} />}
                  title={t("dashboard.quickClean")}
                  description={t("dashboard.quickCleanDesc")}
                  loading={quickBusy === "clean"}
                  onClick={() => void runQuickClean()}
                />
              )}
              {showQuickMemory && (
                <QuickAction
                  icon={<MemoryStick size={14} />}
                  title={t("dashboard.quickMemory")}
                  description={t("dashboard.quickMemoryDesc")}
                  loading={quickBusy === "memory"}
                  onClick={() => void cleanRam()}
                />
              )}
              {showQuickDns && (
                <QuickAction
                  icon={<Globe2 size={14} />}
                  title={t("dashboard.quickDns")}
                  description={t("dashboard.quickDnsDesc")}
                  loading={quickBusy === "dns"}
                  onClick={() => void runQuickDns()}
                />
              )}
              {showQuickHistory && (
                <QuickAction
                  icon={<History size={14} />}
                  title={t("dashboard.quickHistory")}
                  description={t("dashboard.quickHistoryDesc")}
                  onClick={() => onNavigate("history")}
                />
              )}
            </div>
          </Card>
        )}

        <Card className="col-span-7">
          <CardHeader
            title={t("dashboard.disks")}
            icon={<Database size={14} />}
            action={
              <Badge tone="neutral">
                {snapshot?.disks.length ?? 0} {t("dashboard.disks").toLowerCase()}
              </Badge>
            }
          />
          <div className="space-y-0 p-1">
            {snapshot?.disks.length ? (
              snapshot.disks.map((disk) => {
                const used = disk.total - disk.free;
                const usedPercent = percentage(used, disk.total);
                return (
                  <div
                    key={`${disk.mount}-${disk.name}`}
                    className="rounded-[8px] px-3 py-2.5 transition-colors hover:bg-[var(--panel-2)]"
                  >
                    <div className="flex items-center justify-between gap-3">
                      <div className="flex min-w-0 items-center gap-2">
                        <div className="grid h-6 w-6 flex-none place-items-center rounded-[6px] border border-[var(--border)] bg-[var(--panel-2)] text-[var(--muted)]">
                          <HardDrive size={12} />
                        </div>
                        <div className="min-w-0">
                          <div className="truncate text-[11.5px] font-medium text-[var(--text)]">
                            {disk.mount} — {disk.name || disk.file_system}
                          </div>
                          <div className="text-[9.5px] text-[var(--faint)]">
                            {disk.file_system} · {formatBytes(disk.free)}{" "}
                            {t("dashboard.free").toLowerCase()}
                          </div>
                        </div>
                      </div>
                      <div className="text-right">
                        <div className="numeric text-[11px] font-medium text-[var(--text-soft)]">
                          {formatBytes(used)} / {formatBytes(disk.total)}
                        </div>
                        <div className="text-[9.5px] text-[var(--faint)]">
                          {Math.round(usedPercent)}%
                        </div>
                      </div>
                    </div>
                    <Progress
                      value={usedPercent}
                      className="mt-2"
                      tone={
                        usedPercent > 92
                          ? "danger"
                          : usedPercent > 82
                            ? "warning"
                            : "accent"
                      }
                    />
                  </div>
                );
              })
            ) : (
              <EmptyState
                icon={<HardDrive size={17} />}
                title={t("dashboard.noDisks")}
              />
            )}
          </div>
        </Card>

        {showRecent ? (
          <Card className="col-span-5">
            <CardHeader
              title={t("dashboard.recent")}
              icon={<Clock3 size={14} />}
              action={
                <button
                  type="button"
                  className="flex items-center gap-1 text-[10.5px] font-medium text-[var(--accent)] hover:opacity-80"
                  onClick={() => onNavigate("history")}
                >
                  {t("common.all")}
                  <ArrowRight size={11} />
                </button>
              }
            />
            {history.length === 0 ? (
              <EmptyState
                icon={<History size={16} />}
                title={t("dashboard.noRecent")}
              />
            ) : (
              <div className="p-1.5">
                {history.map((entry) => (
                  <div
                    key={entry.id}
                    className="flex items-start gap-2.5 rounded-[7px] px-2.5 py-2 transition-colors hover:bg-[var(--panel-2)]"
                  >
                    <div className="mt-0.5 grid h-6 w-6 flex-none place-items-center rounded-full border border-[var(--border)] bg-[var(--panel-2)] text-[var(--muted)]">
                      <History size={11} />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="truncate text-[11px] font-medium text-[var(--text-soft)]">
                        {t(entry.operation)}
                      </div>
                      <div className="mt-0.5 text-[9.5px] text-[var(--faint)]">
                        {formatDate(entry.timestamp, language)}
                      </div>
                    </div>
                    <RiskBadge level={entry.risk} showIcon={false} />
                  </div>
                ))}
              </div>
            )}
          </Card>
        ) : (
          <div className="col-span-5 text-center py-8">
            <InlineNotice tone="info">
              <div>{t("dashboard.recentUnavailable")}</div>
            </InlineNotice>
          </div>
        )}
      </div>
    </div>
  );
}

function QuickAction({
  icon,
  title,
  description,
  onClick,
  loading,
}: {
  icon: ReactNode;
  title: string;
  description: string;
  onClick: () => void;
  loading?: boolean;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={loading}
      className="group flex flex-col items-start rounded-[8px] border border-[var(--border)] bg-[var(--bg-elevated)] p-2.5 text-left transition-colors hover:border-[var(--border-strong)] hover:bg-[var(--panel-2)] disabled:opacity-60"
    >
      <span className="mb-2 grid h-6 w-6 place-items-center rounded-[6px] bg-[var(--panel-2)] text-[var(--accent)] group-hover:bg-[var(--accent-soft)]">
        {loading ? <span className="spinner" /> : icon}
      </span>
      <span className="text-[10.5px] font-semibold text-[var(--text)]">
        {title}
      </span>
      <span className="mt-0.5 line-clamp-2 text-[9.5px] leading-[1.4] text-[var(--faint)]">
        {description}
      </span>
    </button>
  );
}
