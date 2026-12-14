import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import {
  Activity,
  AlertTriangle,
  CheckCircle2,
  ChevronRight,
  Download,
  ExternalLink,
  FileText,
  FlaskConical,
  FolderCog,
  Gauge,
  ListChecks,
  Network,
  Play,
  RefreshCcw,
  RotateCw,
  Save,
  ServerCog,
  ShieldCheck,
  SlidersHorizontal,
  Square,
  Terminal,
  Trash2,
  XCircle,
} from "lucide-react";
import { api, normalizeError } from "../lib/api";
import { useApp } from "../lib/app-context";
import { useI18n } from "../lib/i18n";
import { isFeatureAllowed } from "../lib/profiles";
import type {
  DpiCheck,
  DpiConfig,
  DpiLists,
  DpiLogs,
  DpiStatus,
  ToolResult,
} from "../lib/types";
import { cn } from "../lib/utils";
import { useConfirm } from "../components/ConfirmProvider";
import { useToast } from "../components/ToastProvider";
import { Badge } from "../components/Badges";
import {
  Button,
  Card,
  EmptyState,
  InlineNotice,
  PageHeader,
  Toggle,
} from "../components/ui";

const defaultConfig: DpiConfig = {
  engine: "zapret2",
  strategy_id: "iss",
  filter: "hostlist",
  custom_args: [],
  use_blacklist: true,
};

const SIMPLE_STRATEGIES = ["iss", "discord", "automatic"] as const;

function engineLabel(id: string): string {
  if (id === "goodbyedpi") return "GoodbyeDPI";
  if (id === "zapret2") return "Zapret2";
  return id || "—";
}

function statusTone(running: boolean, ready: boolean): "success" | "accent" | "neutral" {
  if (running) return "success";
  if (ready) return "accent";
  return "neutral";
}

function Field({ label, value }: { label: string; value: string }) {
  return (
    <div className="min-w-0">
      <div className="text-[9.5px] font-semibold uppercase tracking-[0.08em] text-[var(--faint)]">
        {label}
      </div>
      <div className="mt-1 truncate text-[11.5px] text-[var(--text-soft)]" title={value}>
        {value || "—"}
      </div>
    </div>
  );
}

function AdvancedSection({
  title,
  description,
  icon,
  action,
  children,
  open,
}: {
  title: string;
  description?: string;
  icon: ReactNode;
  action?: ReactNode;
  children: ReactNode;
  open?: boolean;
}) {
  return (
    <details className="group rounded-[10px] border border-[var(--border)] bg-[var(--panel)]" open={open}>
      <summary className="flex cursor-pointer list-none items-center gap-3 px-4 py-3 [&::-webkit-details-marker]:hidden">
        <span className="flex h-7 w-7 flex-none items-center justify-center rounded-[7px] border border-[var(--border)] bg-[var(--bg-elevated)] text-[var(--accent)]">
          {icon}
        </span>
        <span className="min-w-0 flex-1">
          <span className="block text-[12px] font-semibold text-[var(--text)]">{title}</span>
          {description && (
            <span className="mt-0.5 block text-[10px] leading-relaxed text-[var(--muted)]">
              {description}
            </span>
          )}
        </span>
        {action && <span onClick={(event) => event.stopPropagation()}>{action}</span>}
        <ChevronRight
          size={15}
          className="flex-none text-[var(--faint)] transition-transform group-open:rotate-90"
        />
      </summary>
      <div className="border-t border-[var(--border)] p-4">{children}</div>
    </details>
  );
}

export function XecDpiPage({ section }: { section: string }) {
  const { t } = useI18n();
  const { refreshSnapshot, preferences } = useApp();
  const { confirm } = useConfirm();
  const toast = useToast();
  const showAdvanced = isFeatureAllowed(preferences.profile, "xecdi.advanced");

  const [status, setStatus] = useState<DpiStatus | null>(null);
  const [config, setConfig] = useState<DpiConfig>(defaultConfig);
  const [lists, setLists] = useState<DpiLists | null>(null);
  const [logs, setLogs] = useState<DpiLogs | null>(null);
  const [hostText, setHostText] = useState("");
  const [excludeText, setExcludeText] = useState("");
  const [customText, setCustomText] = useState("");
  const [checks, setChecks] = useState<DpiCheck[]>([]);
  const [blockResults, setBlockResults] = useState<DpiCheck[]>([]);
  const [blockTarget, setBlockTarget] = useState("general");
  const [busy, setBusy] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [loading, setLoading] = useState(true);

  const loadStatus = useCallback(async () => {
    try {
      setStatus(await api.dpiStatus());
    } catch {
      // Status polling is silent; explicit actions surface their own errors.
    }
  }, []);

  const loadLogs = useCallback(async () => {
    try {
      setLogs(await api.dpiLogs());
    } catch {
      // Log reading is best-effort.
    }
  }, []);

  const loadAll = useCallback(async () => {
    try {
      const [nextStatus, nextConfig, nextLists, nextLogs] = await Promise.all([
        api.dpiStatus(),
        api.dpiConfig(),
        api.dpiLists(),
        api.dpiLogs(),
      ]);
      setStatus(nextStatus);
      setConfig(nextConfig);
      setLists(nextLists);
      setHostText(nextLists.hostlist.join("\n"));
      setExcludeText(nextLists.excludelist.join("\n"));
      setCustomText(nextConfig.custom_args.join(" "));
      setLogs(nextLogs);
    } catch (error) {
      const normalized = normalizeError(error);
      toast.error(t("error.prefix"), normalized.detail || normalized.message || t("common.error"));
    } finally {
      setLoading(false);
    }
  }, [t, toast]);

  useEffect(() => {
    void loadAll();
    const interval = window.setInterval(() => {
      if (!document.hidden) void loadStatus();
    }, 8000);
    return () => window.clearInterval(interval);
    // The initial loader intentionally stays bound for this page instance.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const refreshAfterAction = useCallback(async () => {
    await Promise.all([loadStatus(), loadLogs()]);
    await refreshSnapshot();
  }, [loadLogs, loadStatus, refreshSnapshot]);

  const runConfirmed = useCallback(
    async (
      key: string,
      title: string,
      description: string,
      impact: string,
      action: (consent: boolean) => Promise<ToolResult>,
    ) => {
      const result = await confirm({
        title,
        description,
        impact,
        risk: "attention",
        backupSupported: false,
        requiresAdmin: true,
        confirmLabel: title,
      });
      if (!result.confirmed) return;
      setBusy(key);
      try {
        const output = await action(true);
        toast.success(title, output.output);
        await refreshAfterAction();
      } catch (error) {
        const normalized = normalizeError(error);
        toast.error(t("error.prefix"), normalized.detail || normalized.message);
        await refreshAfterAction();
      } finally {
        setBusy(null);
      }
    },
    [confirm, refreshAfterAction, t, toast],
  );

  const persistConfig = useCallback(
    async (next: DpiConfig) => {
      const previous = config;
      setConfig(next);
      setSaving(true);
      try {
        const saved = await api.saveDpiConfig(next);
        setConfig(saved);
        await loadStatus();
      } catch (error) {
        setConfig(previous);
        const normalized = normalizeError(error);
        toast.error(t("error.prefix"), normalized.detail || normalized.message);
      } finally {
        setSaving(false);
      }
    },
    [config, loadStatus, t, toast],
  );

  const changeEngine = async (engine: string) => {
    if (engine === config.engine) return;
    const result = await confirm({
      title: t("xecdi.changeEngine"),
      description: t("xecdi.changeEngineDesc", { engine: engineLabel(engine) }),
      impact: t("xecdi.changeEngineImpact"),
      risk: "attention",
      backupSupported: false,
      requiresAdmin: true,
      confirmLabel: t("xecdi.changeEngine"),
    });
    if (!result.confirmed) return;
    setBusy("engine");
    try {
      const next = await api.setDpiEngine(engine, true);
      setStatus(next);
      setConfig(await api.dpiConfig());
      toast.success(t("xecdi.changeEngine"), engineLabel(engine));
      await loadLogs();
    } catch (error) {
      const normalized = normalizeError(error);
      toast.error(t("error.prefix"), normalized.detail || normalized.message);
      await loadStatus();
    } finally {
      setBusy(null);
    }
  };

  const saveLists = async () => {
    setBusy("lists");
    try {
      const saved = await api.saveDpiLists(
        hostText.split(/\r?\n/),
        excludeText.split(/\r?\n/),
      );
      setLists(saved);
      setHostText(saved.hostlist.join("\n"));
      setExcludeText(saved.excludelist.join("\n"));
      toast.success(t("xecdi.saveLists"), t("xecdi.listsSaved"));
      await loadLogs();
    } catch (error) {
      const normalized = normalizeError(error);
      toast.error(t("error.prefix"), normalized.detail || normalized.message);
    } finally {
      setBusy(null);
    }
  };

  const saveCustomArgs = async () => {
    const args = customText.trim().split(/\s+/).filter(Boolean);
    await persistConfig({
      ...config,
      strategy_id: "custom",
      custom_args: args,
    });
    toast.success(t("xecdi.saveConfig"), t("xecdi.configSaved"));
  };

  const runConnectivity = async () => {
    setBusy("checks");
    try {
      setChecks(await api.checkDpiConnectivity());
      await loadLogs();
    } catch (error) {
      const normalized = normalizeError(error);
      toast.error(t("error.prefix"), normalized.detail || normalized.message);
    } finally {
      setBusy(null);
    }
  };

  const runBlockcheck = async () => {
    const result = await confirm({
      title: t("xecdi.blockcheck"),
      description: t("xecdi.blockcheckConfirm"),
      impact: t("xecdi.blockcheckImpact"),
      risk: "attention",
      backupSupported: false,
      requiresAdmin: true,
      confirmLabel: t("xecdi.blockcheck"),
    });
    if (!result.confirmed) return;
    setBusy("blockcheck");
    setBlockResults([]);
    try {
      setBlockResults(await api.runDpiBlockcheck(blockTarget, true));
      await refreshAfterAction();
    } catch (error) {
      const normalized = normalizeError(error);
      toast.error(t("error.prefix"), normalized.detail || normalized.message);
      await refreshAfterAction();
    } finally {
      setBusy(null);
    }
  };

  const clearLogs = async () => {
    setBusy("clearLogs");
    try {
      await api.clearDpiLogs();
      await loadLogs();
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setBusy(null);
    }
  };

  const seedHostlistAndStart = async () => {
    if (!status) return;
    setBusy("seed");
    let seeded = false;
    try {
      const saved = await api.seedDpiHostlist();
      setLists(saved);
      setHostText(saved.hostlist.join("\n"));
      await loadLogs();
      seeded = saved.effective_count > 0;
      if (seeded) {
        toast.success(t("xecdi.seedHostlist"), t("xecdi.seedHostlistDone"));
      } else {
        toast.error(t("error.prefix"), t("xecdi.emptyGoodbyeHostlist"));
      }
    } catch (error) {
      const normalized = normalizeError(error);
      toast.error(t("error.prefix"), normalized.detail || normalized.message);
    } finally {
      setBusy(null);
    }
    if (!seeded) return;
    await runConfirmed(
      "start",
      t("xecdi.start"),
      t("xecdi.startDesc"),
      t("xecdi.startImpact"),
      api.startDpi,
    );
  };

  const startStop = () => {
    if (!status) return;
    if (status.running) {
      void runConfirmed(
        "stop",
        t("xecdi.stop"),
        t("xecdi.stopDesc"),
        t("xecdi.stopImpact"),
        api.stopDpi,
      );
      return;
    }
    if (!status.engine_available) {
      toast.error(t("error.prefix"), t("xecdi.engineUnavailable"));
      return;
    }
    if (config.engine === "goodbyedpi" && config.filter === "hostlist" && (lists?.effective_count ?? 0) === 0) {
      // No manual Notepad trip: seed the defaults, then run the normal Start flow.
      void seedHostlistAndStart();
      return;
    }
    void runConfirmed(
      "start",
      t("xecdi.start"),
      t("xecdi.startDesc"),
      t("xecdi.startImpact"),
      api.startDpi,
    );
  };

  const activeEngine = status?.active_engine || config.engine;
  const activeStrategy = status?.active_strategy || config.strategy_id;
  const activeFilter = status?.active_filter || config.filter;
  const emptyGoodbyeHostlist =
    config.engine === "goodbyedpi" &&
    config.filter === "hostlist" &&
    config.strategy_id !== "discord" &&
    (lists?.effective_count ?? 0) === 0;

  const summary = useMemo(() => {
    if (!status?.running) return "";
    return [
      engineLabel(activeEngine),
      t(`xecdi.strategy.${activeStrategy}`),
      t(`xecdi.filter.${activeFilter}`),
    ].join(" · ");
  }, [activeEngine, activeFilter, activeStrategy, status?.running, t]);

  const configDirty = useMemo(() => {
    if (!status?.running) return false;
    return (
      status.active_strategy !== config.strategy_id ||
      status.active_filter !== config.filter
    );
  }, [config.filter, config.strategy_id, status]);

  const stateLabel = !status
    ? t("xecdi.title")
    : status.running
      ? t("xecdi.running")
      : status.ready
        ? t("xecdi.state.ready")
        : t("xecdi.stopped");

  const stateDescription = status?.running
    ? summary
    : status?.engine_available
      ? t("xecdi.state.readyDesc")
      : t("xecdi.engineMissingDesc");

  const engineOptions = status?.engines ?? [];
  const targetEngineAvailable =
    engineOptions.find((engine) => engine.id === config.engine)?.available ?? false;
  const driverMissing = Boolean(status?.engine_available && !status.driver_installed);
  const blockingConflicts = status?.conflicts.filter((conflict) =>
    [
      "engine_missing",
      "service_foreign",
      "bfe_stopped",
      "other_engine_service",
      "other_dpi",
      "foreign_process",
    ].includes(conflict.id),
  ) ?? [];

  const header = (
    <PageHeader
      eyebrow={t("nav.xecdi")}
      title={t("xecdi.title")}
      description={t("xecdi.subtitle")}
      action={
        <Button
          size="sm"
          variant="secondary"
          icon={<RefreshCcw size={13} />}
          onClick={() => void loadAll()}
          loading={loading}
        >
          {t("common.refresh")}
        </Button>
      }
    />
  );

  if (loading && !status) {
    return (
      <div className="reveal mx-auto w-full max-w-[980px]">
        {header}
        <div className="space-y-3">
          <div className="skeleton h-56 w-full" />
          <div className="skeleton h-24 w-full" />
        </div>
      </div>
    );
  }

  // XecDPI is intentionally a single page; the section prop is kept so the
  // router/profile visibility contract stays unchanged.
  void section;

  return (
    <div className="reveal mx-auto w-full max-w-[980px]">
      {header}

      {!status?.is_admin && (
        <div className="mb-3">
          <InlineNotice tone="info" icon={<ShieldCheck size={14} />} title={t("common.adminRequired")}>
            {t("xecdi.adminNotice")}
          </InlineNotice>
        </div>
      )}

      {status && !status.engine_available && (
        <div className="mb-3">
          <InlineNotice
            tone="danger"
            icon={<AlertTriangle size={14} />}
            title={t("xecdi.engineMissing")}
          >
            {t("xecdi.engineMissingDesc")}
          </InlineNotice>
        </div>
      )}

      {driverMissing && (
        <div className="mb-3">
          <InlineNotice
            tone="warning"
            icon={<Network size={14} />}
            title={t("xecdi.driverRequired")}
            action={
              <Button
                size="sm"
                variant="secondary"
                icon={<Download size={13} />}
                loading={busy === "installDriver"}
                disabled={status?.running}
                onClick={() =>
                  void runConfirmed(
                    "installDriver",
                    t("xecdi.installDriver"),
                    t("xecdi.installDriverDesc"),
                    t("xecdi.driverImpact"),
                    api.installDpiDriver,
                  )
                }
              >
                {t("xecdi.installDriver")}
              </Button>
            }
          >
            {t("xecdi.driverRequiredDesc")}
          </InlineNotice>
        </div>
      )}

      {!showAdvanced && blockingConflicts.length > 0 && (
        <div className="mb-3">
          <InlineNotice tone="warning" icon={<AlertTriangle size={14} />} title={t("xecdi.conflicts")}>
            {t(`xecdi.conflict.${blockingConflicts[0].id}`)}
          </InlineNotice>
        </div>
      )}

      {status && (
        <div className="space-y-4">
          <Card>
            <div className="flex flex-col items-center px-5 py-8 text-center">
              <Badge tone={statusTone(status.running, status.ready)}>
                <span
                  className={cn(
                    "status-dot !h-1.5 !w-1.5",
                    !status.running && "!bg-[var(--faint)] !shadow-none",
                  )}
                />
                {stateLabel}
              </Badge>
              <h2 className="mt-4 text-[22px] font-semibold tracking-[-0.01em] text-[var(--text)]">
                {status.running ? t("xecdi.runningTitle") : t("xecdi.readyTitle")}
              </h2>
              <p className="mt-1.5 max-w-[560px] text-[11.5px] leading-relaxed text-[var(--muted)]">
                {stateDescription}
              </p>
              {!status.running && emptyGoodbyeHostlist && (
                <div className="mt-4 max-w-[560px] text-left">
                  <InlineNotice
                    tone="warning"
                    icon={<AlertTriangle size={14} />}
                    title={t("xecdi.emptyGoodbyeHostlist")}
                    action={
                      <Button
                        size="sm"
                        variant="secondary"
                        icon={<ListChecks size={13} />}
                        loading={busy === "seed"}
                        disabled={busy !== null}
                        onClick={() => void seedHostlistAndStart()}
                      >
                        {t("xecdi.seedHostlist")}
                      </Button>
                    }
                  >
                    <span className="break-all font-mono text-[10.5px]">
                      {lists?.hostlist_path ?? ""}
                    </span>
                  </InlineNotice>
                </div>
              )}

              <div className="mt-6 flex items-center gap-3">
                <Button
                  variant={status.running ? "danger" : "primary"}
                  size="lg"
                  className="min-w-[220px] !h-12 text-[13px]"
                  icon={status.running ? <Square size={16} /> : <Play size={16} />}
                  loading={busy === "start" || busy === "stop"}
                  disabled={busy !== null || (!status.running && !status.engine_available)}
                  onClick={startStop}
                >
                  {status.running ? t("xecdi.stop") : t("xecdi.start")}
                </Button>
                {status.running && (
                  <Button
                    variant="secondary"
                    size="lg"
                    className="!h-12"
                    icon={<RotateCw size={15} />}
                    loading={busy === "restart"}
                    disabled={busy !== null}
                    onClick={() =>
                      void runConfirmed(
                        "restart",
                        t("xecdi.restart"),
                        t("xecdi.restartDesc"),
                        t("xecdi.startImpact"),
                        api.restartDpi,
                      )
                    }
                  >
                    {t("xecdi.restart")}
                  </Button>
                )}
              </div>

              <div className="mt-5 flex flex-wrap items-center justify-center gap-x-5 gap-y-2 text-[10px] text-[var(--faint)]">
                <span>
                  {t("xecdi.engineVersion")}:{" "}
                  <span className="text-[var(--text-soft)]">
                    {engineLabel(activeEngine)} {status.engine_version}
                  </span>
                </span>
                <span>
                  {t("xecdi.mode")}:{" "}
                  <span className="text-[var(--text-soft)]">{t(`xecdi.mode.${status.mode}`)}</span>
                </span>
                {status.driver_installed && (
                  <span>
                    {t("xecdi.driver")}:{" "}
                    <span className="text-[var(--text-soft)]">{status.driver_name || "WinDivert"}</span>
                  </span>
                )}
              </div>
            </div>

            <div className="grid grid-cols-1 gap-3 border-t border-[var(--border)] p-4 sm:grid-cols-3">
              <label className="block min-w-0">
                <span className="section-label mb-1.5 block">{t("xecdi.selectEngine")}</span>
                <select
                  className="input !py-2 text-[11.5px]"
                  value={config.engine}
                  disabled={busy !== null || saving}
                  onChange={(event) => void changeEngine(event.target.value)}
                >
                  {engineOptions.map((engine) => (
                    <option key={engine.id} value={engine.id} disabled={!engine.available}>
                      {engine.label}
                      {!engine.available ? ` (${t("xecdi.notInstalled")})` : ""}
                    </option>
                  ))}
                </select>
              </label>

              <label className="block min-w-0">
                <span className="section-label mb-1.5 block">{t("xecdi.selectStrategy")}</span>
                <select
                  className="input !py-2 text-[11.5px]"
                  value={config.strategy_id}
                  disabled={busy !== null || saving}
                  onChange={(event) =>
                    void persistConfig({ ...config, strategy_id: event.target.value })
                  }
                >
                  {[...SIMPLE_STRATEGIES, ...(showAdvanced ? (["custom"] as const) : [])].map(
                    (strategy) => (
                      <option key={strategy} value={strategy}>
                        {t(`xecdi.strategy.${strategy}`)}
                      </option>
                    ),
                  )}
                </select>
              </label>

              <label className="block min-w-0">
                <span className="section-label mb-1.5 block">{t("xecdi.selectFilter")}</span>
                <select
                  className="input !py-2 text-[11.5px]"
                  value={config.filter}
                  disabled={busy !== null || saving}
                  onChange={(event) =>
                    void persistConfig({ ...config, filter: event.target.value })
                  }
                >
                  <option value="hostlist">{t("xecdi.filter.hostlist")}</option>
                  <option value="all">{t("xecdi.filter.all")}</option>
                </select>
              </label>
            </div>

            {configDirty && (
              <div className="flex flex-wrap items-center justify-between gap-3 border-t border-[var(--border)] px-4 py-3">
                <span className="text-[10.5px] text-[var(--muted)]">{t("xecdi.applyHint")}</span>
                <Button
                  size="sm"
                  variant="secondary"
                  icon={<RotateCw size={13} />}
                  loading={busy === "restart"}
                  disabled={busy !== null}
                  onClick={() =>
                    void runConfirmed(
                      "restart",
                      t("xecdi.restart"),
                      t("xecdi.restartDesc"),
                      t("xecdi.startImpact"),
                      api.restartDpi,
                    )
                  }
                >
                  {t("xecdi.applyNow")}
                </Button>
              </div>
            )}

            {!targetEngineAvailable && (
              <div className="border-t border-[var(--border)] px-4 py-3">
                <span className="text-[10.5px] text-[var(--danger)]">
                  {t("xecdi.engineUnavailable")}
                </span>
              </div>
            )}
          </Card>

          {showAdvanced && (
            <>
              {status.conflicts.length > 0 && (
                <InlineNotice tone="warning" icon={<AlertTriangle size={14} />} title={t("xecdi.conflicts")}>
                  <ul className="ml-4 list-disc space-y-1">
                    {status.conflicts.map((conflict, index) => (
                      <li key={`${conflict.id}-${index}`}>
                        {t(`xecdi.conflict.${conflict.id}`)}
                        {conflict.detail && (
                          <code className="ml-1 break-all text-[10px] text-[var(--muted)]">
                            {conflict.detail}
                          </code>
                        )}
                      </li>
                    ))}
                  </ul>
                </InlineNotice>
              )}

              <AdvancedSection
                title={t("xecdi.connectivity")}
                description={t("xecdi.connectivityDesc")}
                icon={<Gauge size={14} />}
                action={
                  <Button
                    size="sm"
                    variant="secondary"
                    icon={<Activity size={13} />}
                    loading={busy === "checks"}
                    onClick={() => void runConnectivity()}
                  >
                    {t("xecdi.runChecks")}
                  </Button>
                }
              >
                {checks.length === 0 ? (
                  <EmptyState
                    icon={<Activity size={18} />}
                    title={t("xecdi.noChecks")}
                    description={t("xecdi.noChecksDesc")}
                  />
                ) : (
                  <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
                    {checks.map((check) => (
                      <div
                        key={check.id}
                        className="rounded-[9px] border border-[var(--border)] bg-[var(--bg-elevated)] p-3"
                      >
                        <div className="flex items-center justify-between gap-2">
                          <span className="text-[11.5px] font-semibold text-[var(--text)]">
                            {check.id === "general"
                              ? t("xecdi.target.general")
                              : check.id === "discord"
                                ? "Discord"
                                : "Roblox"}
                          </span>
                          {check.ok ? (
                            <CheckCircle2 size={15} className="text-[var(--success)]" />
                          ) : (
                            <XCircle size={15} className="text-[var(--danger)]" />
                          )}
                        </div>
                        <div className="mt-2 flex items-center gap-2">
                          <Badge tone={check.ok ? "success" : "danger"}>{check.status}</Badge>
                          <span className="numeric text-[10px] text-[var(--faint)]">
                            {check.latency_ms} ms
                          </span>
                        </div>
                      </div>
                    ))}
                  </div>
                )}
                <div className="mt-3">
                  <InlineNotice tone="info">{t("xecdi.checkNotice")}</InlineNotice>
                </div>
              </AdvancedSection>

              <AdvancedSection
                title={t("xecdi.blockcheck")}
                description={t("xecdi.blockcheckDesc")}
                icon={<FlaskConical size={14} />}
                action={
                  <div className="flex items-center gap-2">
                    <select
                      className="input !w-auto !py-1.5 text-[11px]"
                      value={blockTarget}
                      onChange={(event) => setBlockTarget(event.target.value)}
                    >
                      <option value="general">{t("xecdi.target.general")}</option>
                      <option value="discord">Discord</option>
                      <option value="roblox">Roblox</option>
                    </select>
                    <Button
                      size="sm"
                      variant="secondary"
                      icon={<FlaskConical size={13} />}
                      loading={busy === "blockcheck"}
                      disabled={busy !== null || Boolean(status.running)}
                      onClick={() => void runBlockcheck()}
                    >
                      {t("xecdi.runBlockcheck")}
                    </Button>
                  </div>
                }
              >
                {status.running ? (
                  <InlineNotice tone="warning">{t("xecdi.blockcheckStopFirst")}</InlineNotice>
                ) : blockResults.length === 0 ? (
                  <EmptyState
                    icon={<FlaskConical size={18} />}
                    title={t("xecdi.noBlockcheck")}
                    description={t("xecdi.noBlockcheckDesc")}
                  />
                ) : (
                  <div className="space-y-2">
                    {blockResults.map((result) => (
                      <div
                        key={result.id}
                        className="flex items-center justify-between gap-3 rounded-[8px] border border-[var(--border)] bg-[var(--bg-elevated)] px-3 py-2.5"
                      >
                        <div className="min-w-0">
                          <div className="text-[11.5px] font-semibold text-[var(--text)]">
                            {t(`xecdi.strategy.${result.id}`)}
                          </div>
                          {result.detail && (
                            <div
                              className="mt-0.5 truncate text-[10px] text-[var(--muted)]"
                              title={result.detail}
                            >
                              {result.detail}
                            </div>
                          )}
                        </div>
                        <div className="flex flex-none items-center gap-2">
                          <span className="numeric text-[10px] text-[var(--faint)]">
                            {result.latency_ms} ms
                          </span>
                          <Badge tone={result.ok ? "success" : "danger"}>{result.status}</Badge>
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </AdvancedSection>

              <AdvancedSection
                title={t("xecdi.serviceSection")}
                description={t("xecdi.serviceSectionDesc")}
                icon={<ServerCog size={14} />}
              >
                <div className="space-y-3">
                  <div className="grid grid-cols-2 gap-3">
                    <Field
                      label={t("xecdi.service")}
                      value={
                        status.service_installed
                          ? `${status.service_state || "—"} / ${status.service_start_mode || "—"}`
                          : t("xecdi.notInstalled")
                      }
                    />
                    <Field
                      label={t("xecdi.driver")}
                      value={status.driver_installed ? status.driver_state : t("xecdi.notInstalled")}
                    />
                  </div>
                  <div className="flex flex-wrap gap-2">
                    {status.service_installed && status.service_owned ? (
                      <Button
                        variant="danger"
                        size="sm"
                        icon={<Trash2 size={13} />}
                        loading={busy === "removeService"}
                        disabled={busy !== null}
                        onClick={() =>
                          void runConfirmed(
                            "removeService",
                            t("xecdi.removeService"),
                            t("xecdi.removeServiceDesc"),
                            t("xecdi.removeServiceImpact"),
                            api.removeDpiService,
                          )
                        }
                      >
                        {t("xecdi.removeService")}
                      </Button>
                    ) : (
                      <Button
                        variant="secondary"
                        size="sm"
                        icon={<ServerCog size={13} />}
                        loading={busy === "installService"}
                        disabled={busy !== null || (status.service_installed && !status.service_owned)}
                        onClick={() =>
                          void runConfirmed(
                            "installService",
                            t("xecdi.installService"),
                            t("xecdi.installServiceDesc"),
                            t("xecdi.installServiceImpact"),
                            api.installDpiService,
                          )
                        }
                      >
                        {t("xecdi.installService")}
                      </Button>
                    )}
                    <Button
                      variant="secondary"
                      size="sm"
                      icon={<RotateCw size={13} />}
                      loading={busy === "restart"}
                      disabled={busy !== null}
                      onClick={() =>
                        void runConfirmed(
                          "restart",
                          t("xecdi.restart"),
                          t("xecdi.restartDesc"),
                          t("xecdi.startImpact"),
                          api.restartDpi,
                        )
                      }
                    >
                      {t("xecdi.restart")}
                    </Button>
                  </div>
                  <div className="flex items-center justify-between gap-3 rounded-[8px] border border-[var(--border)] bg-[var(--bg-elevated)] px-3 py-2.5">
                    <div className="min-w-0">
                      <div className="text-[11.5px] font-medium text-[var(--text)]">
                        {t("xecdi.startup")}
                      </div>
                      <div className="mt-0.5 text-[10px] leading-relaxed text-[var(--muted)]">
                        {t("xecdi.startupDesc")}
                      </div>
                    </div>
                    <Toggle
                      label={t("xecdi.startup")}
                      checked={status.autostart}
                      disabled={busy !== null || !status.service_owned}
                      onChange={(enabled) =>
                        void runConfirmed(
                          "startup",
                          t("xecdi.startup"),
                          enabled ? t("xecdi.startupEnableDesc") : t("xecdi.startupDisableDesc"),
                          t("xecdi.startupImpact"),
                          (consent) => api.setDpiStartup(enabled, consent),
                        )
                      }
                    />
                  </div>
                </div>
              </AdvancedSection>

              <AdvancedSection
                title={t("xecdi.cleanupTitle")}
                description={t("xecdi.cleanupDesc")}
                icon={<Trash2 size={14} />}
              >
                <div className="space-y-3">
                  <InlineNotice tone="warning">{t("xecdi.cleanupNotice")}</InlineNotice>
                  <Button
                    variant="danger"
                    size="sm"
                    icon={<Trash2 size={13} />}
                    loading={busy === "cleanup"}
                    disabled={busy !== null}
                    onClick={() =>
                      void runConfirmed(
                        "cleanup",
                        t("xecdi.cleanupTitle"),
                        t("xecdi.cleanupConfirm"),
                        t("xecdi.cleanupImpact"),
                        api.cleanupDpi,
                      )
                    }
                  >
                    {t("xecdi.cleanupRun")}
                  </Button>
                </div>
              </AdvancedSection>

              <AdvancedSection
                title={t("xecdi.section.lists")}
                description={t("xecdi.listsSectionDesc")}
                icon={<ListChecks size={14} />}
              >
                <div className="space-y-3">
                  <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                    <label className="block">
                      <span className="section-label mb-1.5 block">Hostlist</span>
                      <textarea
                        className="input min-h-[220px] resize-y font-mono text-[10.5px] leading-relaxed"
                        value={hostText}
                        placeholder={"discord.com\nroblox.com\nexample.org"}
                        onChange={(event) => setHostText(event.target.value)}
                      />
                      <span className="mt-1.5 block text-[10px] leading-relaxed text-[var(--muted)]">
                        {t("xecdi.hostlistDesc")}
                      </span>
                    </label>
                    <label className="block">
                      <span className="section-label mb-1.5 block">Excludelist</span>
                      <textarea
                        className="input min-h-[220px] resize-y font-mono text-[10.5px] leading-relaxed"
                        value={excludeText}
                        placeholder={"cdn.discordapp.com\nwww.roblox.com"}
                        onChange={(event) => setExcludeText(event.target.value)}
                      />
                      <span className="mt-1.5 block text-[10px] leading-relaxed text-[var(--muted)]">
                        {t("xecdi.excludelistDesc")}
                      </span>
                    </label>
                  </div>
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <span className="text-[10.5px] text-[var(--muted)]">
                      {t("xecdi.effectiveList", { count: lists?.effective_count ?? 0 })}
                    </span>
                    <Button
                      variant="primary"
                      size="sm"
                      icon={<Save size={13} />}
                      loading={busy === "lists"}
                      onClick={() => void saveLists()}
                    >
                      {t("xecdi.saveLists")}
                    </Button>
                  </div>
                </div>
              </AdvancedSection>

              <AdvancedSection
                title={t("xecdi.customArgs")}
                description={t("xecdi.customArgsDesc")}
                icon={<SlidersHorizontal size={14} />}
              >
                <div className="space-y-3">
                  <textarea
                    className="input min-h-[88px] resize-y font-mono text-[10.5px] leading-relaxed"
                    value={customText}
                    placeholder={
                      config.engine === "goodbyedpi"
                        ? "-9 --frag-by-sni"
                        : "--payload=tls_client_hello --lua-desync=multidisorder:pos=2:seqovl=1"
                    }
                    onChange={(event) => setCustomText(event.target.value)}
                  />
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <span className="text-[10px] leading-relaxed text-[var(--muted)]">
                      {t("xecdi.customArgsHint")}
                    </span>
                    <Button
                      variant="primary"
                      size="sm"
                      icon={<Save size={13} />}
                      loading={saving}
                      onClick={() => void saveCustomArgs()}
                    >
                      {t("xecdi.saveConfig")}
                    </Button>
                  </div>
                  <div>
                    <div className="section-label mb-1.5">{t("xecdi.argsPreview")}</div>
                    <code className="block break-all rounded-[7px] border border-[var(--border)] bg-[var(--bg-elevated)] p-2.5 text-[10px] leading-relaxed text-[var(--accent)]">
                      {config.custom_args.join(" ") || "—"}
                    </code>
                  </div>
                </div>
              </AdvancedSection>

              <AdvancedSection
                title={t("xecdi.driverManagement")}
                description={t("xecdi.driverManagementDesc")}
                icon={<Network size={14} />}
              >
                <div className="space-y-3">
                  <Field
                    label={t("xecdi.driver")}
                    value={status.driver_installed ? status.driver_state : t("xecdi.notInstalled")}
                  />
                  <div className="flex flex-wrap gap-2">
                    <Button
                      size="sm"
                      variant="secondary"
                      icon={<Download size={13} />}
                      loading={busy === "installDriver"}
                      disabled={busy !== null || status.running || (status.service_installed && !status.service_owned)}
                      onClick={() =>
                        void runConfirmed(
                          "installDriver",
                          t("xecdi.installDriver"),
                          t("xecdi.installDriverDesc"),
                          t("xecdi.driverImpact"),
                          api.installDpiDriver,
                        )
                      }
                    >
                      {t("xecdi.installDriver")}
                    </Button>
                    <Button
                      size="sm"
                      variant="danger"
                      icon={<Trash2 size={13} />}
                      loading={busy === "removeDriver"}
                      disabled={busy !== null || status.running || !status.driver_installed || (status.service_installed && !status.service_owned)}
                      onClick={() =>
                        void runConfirmed(
                          "removeDriver",
                          t("xecdi.removeDriver"),
                          t("xecdi.removeDriverDesc"),
                          t("xecdi.removeDriverImpact"),
                          api.removeDpiDriver,
                        )
                      }
                    >
                      {t("xecdi.removeDriver")}
                    </Button>
                  </div>
                  {status.running && <InlineNotice tone="warning">{t("xecdi.driverStopFirst")}</InlineNotice>}
                </div>
              </AdvancedSection>

              <AdvancedSection
                title={t("xecdi.engineInfo")}
                description={t("xecdi.engineInfoDesc")}
                icon={<FolderCog size={14} />}
              >
                <div className="space-y-3">
                  <div className="grid grid-cols-2 gap-3">
                    <Field
                      label={t("xecdi.engine")}
                      value={`${engineLabel(status.selected_engine)} ${status.engine_version}`}
                    />
                    <Field label={t("xecdi.license")} value={status.engine_license} />
                    <Field label={t("xecdi.enginePath")} value={status.engine_dir} />
                    <Field label={t("xecdi.logPath")} value={logs?.path ?? ""} />
                  </div>
                  <div className="flex flex-wrap gap-2">
                    <Button
                      size="sm"
                      variant="secondary"
                      icon={<ExternalLink size={13} />}
                      onClick={() => void api.openExternalUrl(status.engine_source)}
                    >
                      {t("xecdi.openSource")}
                    </Button>
                    <Button
                      size="sm"
                      variant="ghost"
                      icon={<Terminal size={13} />}
                      onClick={() => void loadLogs()}
                    >
                      {t("xecdi.operationLogs")}
                    </Button>
                  </div>
                  <InlineNotice tone="info">{t("xecdi.licenseNotice")}</InlineNotice>
                </div>
              </AdvancedSection>

              <AdvancedSection
                title={t("xecdi.operationLogs")}
                description={t("xecdi.engineLogsDesc")}
                icon={<FileText size={14} />}
                action={
                  <div className="flex items-center gap-2">
                    <Button size="sm" variant="ghost" onClick={() => void loadLogs()}>
                      {t("common.refresh")}
                    </Button>
                    <Button
                      size="sm"
                      variant="ghost"
                      loading={busy === "clearLogs"}
                      onClick={() => void clearLogs()}
                    >
                      {t("xecdi.clearLogs")}
                    </Button>
                  </div>
                }
              >
                <div className="grid grid-cols-1 gap-3 lg:grid-cols-2">
                  <div>
                    <div className="section-label mb-1.5">{t("xecdi.operationLogs")}</div>
                    <pre className="scroll-area h-[300px] overflow-auto whitespace-pre-wrap break-all rounded-[8px] border border-[var(--border)] bg-[var(--bg)] p-3 font-mono text-[10px] leading-relaxed text-[var(--muted)]">
                      {logs?.lines.length ? logs.lines.join("\n") : t("xecdi.noLogs")}
                    </pre>
                  </div>
                  <div>
                    <div className="section-label mb-1.5">{t("xecdi.engineLogs")}</div>
                    <pre className="scroll-area h-[300px] overflow-auto whitespace-pre-wrap break-all rounded-[8px] border border-[var(--border)] bg-[var(--bg)] p-3 font-mono text-[10px] leading-relaxed text-[var(--muted)]">
                      {logs?.engine_lines.length ? logs.engine_lines.join("\n") : t("xecdi.noEngineLogs")}
                    </pre>
                  </div>
                </div>
              </AdvancedSection>
            </>
          )}
        </div>
      )}
    </div>
  );
}
