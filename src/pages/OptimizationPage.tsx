import { useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";
import {
  AlertTriangle,
  Check,
  ChevronRight,
  ChevronDown,
  CircleDot,
  Eraser,
  Gauge,
  Gamepad2,
  Globe2,
  HardDrive,
  ListChecks,
  MonitorCog,
  Network,
  RefreshCcw,
  Search,
  ShieldAlert,
  Sparkles,
  Trash2,
  Wifi,
  Zap,
} from "lucide-react";
import { api, normalizeError } from "../lib/api";
import { useI18n } from "../lib/i18n";
import { useApp } from "../lib/app-context";
import type {
  CleanupDryRun,
  CleanupOption,
  CleanupResult,
  AppxPackage,
  PersonalizationSetting,
  PowerPlan,
  StartupItem,
  VisualEffectMode,
  WindowsService,
} from "../lib/types";
import { cn, formatBytes } from "../lib/utils";
import { isFeatureAllowed } from "../lib/profiles";
import { useConfirm } from "../components/ConfirmProvider";
import { useToast } from "../components/ToastProvider";
import { Badge, RiskBadge } from "../components/Badges";
import { PowerModeIcon } from "../components/icons/WinCoreIcons";
import {
  Button,
  Card,
  CardHeader,
  InlineNotice,
  PageHeader,
  Progress,
} from "../components/ui";
import type { PageId } from "../components/Sidebar";
import { MemoryPage } from "./MemoryPage";

type Tab = "clean" | "gaming" | "network";

// Stage 12A Essential tweaks are applied with setPersonalization(id, false)
// per spec (target shown as Off for every Essential row). Stage 12B Advanced
// tweaks use per-id FPS-sensible targets below.
const ESSENTIAL_TWEAKS: { id: string; target: boolean }[] = [
  { id: "dark_mode_system", target: false },
  { id: "dark_mode_apps", target: false },
  { id: "show_file_extensions", target: false },
  { id: "show_hidden_files", target: false },
  { id: "enhance_pointer_precision", target: false },
  { id: "sticky_keys_shortcut", target: false },
];
const ADVANCED_TWEAKS: { id: string; target: boolean }[] = [
  { id: "taskbar_alignment", target: false },
  { id: "taskbar_autohide", target: true },
  { id: "taskbar_search", target: false },
  { id: "taskbar_widgets", target: false },
  { id: "explorer_open_this_pc", target: true },
  { id: "explorer_compact_view", target: true },
];
const ALL_TWEAKS = [...ESSENTIAL_TWEAKS, ...ADVANCED_TWEAKS];

const ULTIMATE_POWER_TEMPLATE_GUID = "e9a42b02-d5df-448d-aa00-03f14749eb61";

function isUltimatePowerPlan(plan: PowerPlan): boolean {
  const name = plan.name.toLocaleLowerCase("tr-TR");
  return (
    plan.guid.toLowerCase() === ULTIMATE_POWER_TEMPLATE_GUID ||
    name.includes("ultimate") ||
    name.includes("nihai performans")
  );
}

const CUSTOMIZE_TWEAKS: { id: string; target: boolean }[] = [
  { id: "classic_context_menu", target: false },
  { id: "start_show_recent_apps", target: true },
  { id: "start_show_most_used", target: true },
  { id: "start_show_recent_items", target: true },
  { id: "start_show_suggestions", target: true },
  { id: "fast_startup", target: true },
];

const cleanupMeta: Record<
  string,
  { icon: ReactNode; risk: "safe" | "attention" | "critical" }
> = {
  temp: { icon: <Trash2 size={14} />, risk: "safe" },
  windows_temp: { icon: <Trash2 size={14} />, risk: "safe" },
  prefetch: { icon: <Zap size={14} />, risk: "safe" },
  browser: { icon: <Globe2 size={14} />, risk: "safe" },
  thumbnail: { icon: <MonitorCog size={14} />, risk: "safe" },
  dns_cache: { icon: <Network size={14} />, risk: "safe" },
  delivery_optimization: { icon: <HardDrive size={14} />, risk: "attention" },
  windows_update_cache: { icon: <RefreshCcw size={14} />, risk: "attention" },
  recycle_bin: { icon: <Trash2 size={14} />, risk: "attention" },
  game_cache: { icon: <Gamepad2 size={14} />, risk: "safe" },
};

export function OptimizationPage({
  onNavigate,
  section,
}: {
  onNavigate: (page: PageId) => void;
  section: string;
}) {
  const { t } = useI18n();
  const { isAdmin, refreshSnapshot, preferences } = useApp();
  const { confirm } = useConfirm();
  const toast = useToast();
  const tab: Tab = section === "gaming" || section === "network" ? section : "clean";
  const [options, setOptions] = useState<CleanupOption[]>([]);
  const [selected, setSelected] = useState<string[]>([]);
  const [loading, setLoading] = useState(true);
  const [cleaning, setCleaning] = useState<string | null>(null);
  const [lastResult, setLastResult] = useState<CleanupResult | null>(null);
  const [preview, setPreview] = useState<CleanupDryRun | null>(null);
  const [previewing, setPreviewing] = useState(false);
  const [visualEffects, setVisualEffects] = useState<string>("");
  const [gameMode, setGameMode] = useState(false);
  const [gameBusy, setGameBusy] = useState(false);
  const [networkBusy, setNetworkBusy] = useState<string | null>(null);
  const [fpsBusy, setFpsBusy] = useState(false);
  const [advancedOpen, setAdvancedOpen] = useState(false);
  const [optionalOpen, setOptionalOpen] = useState(false);
  const [persById, setPersById] = useState<Record<string, PersonalizationSetting>>({});
  const [selectedTweaks, setSelectedTweaks] = useState<string[]>([]);
  const [startupItems, setStartupItems] = useState<StartupItem[]>([]);
  const [fpsServices, setFpsServices] = useState<WindowsService[]>([]);
  const [selectedStartup, setSelectedStartup] = useState<string[]>([]);
  const [selectedServices, setSelectedServices] = useState<string[]>([]);
  const [optionalLoading, setOptionalLoading] = useState(false);
  const [optionalFailed, setOptionalFailed] = useState(false);
  const [showSelectInstalled, setShowSelectInstalled] = useState(false);
  const [showAppxRemoval, setShowAppxRemoval] = useState(false);
  const [appxPackages, setAppxPackages] = useState<AppxPackage[]>([]);
  const [powerPlans, setPowerPlans] = useState<PowerPlan[]>([]);
  const [powerPlansLoading, setPowerPlansLoading] = useState(false);
  const [powerPlansFailed, setPowerPlansFailed] = useState(false);
  const [selectedPowerGuid, setSelectedPowerGuid] = useState("");
  const [powerBusy, setPowerBusy] = useState<"apply" | "create" | null>(null);

  const profile = preferences.profile;
  const fpsVisible = tab === "gaming" && profile !== "personal" && profile !== "";
  const showGameCache = isFeatureAllowed(profile, "optimization.gameCache");

  const visualOptions: {
    mode: VisualEffectMode;
    label: string;
    sublabel: string;
  }[] = [
    {
      mode: "default",
      label: t("opt.visual.default"),
      sublabel: "Windows",
    },
    {
      mode: "performance",
      label: t("opt.visual.performance"),
      sublabel: "Performance",
    },
    {
      mode: "quality",
      label: t("opt.visual.quality"),
      sublabel: "Quality",
    },
  ];

  useEffect(() => {
    let active = true;
    api
      .cleanupOptions()
      .then((items) => {
        if (!active) return;
        const visible = items.filter(
          (item) => item.id !== "game_cache" || showGameCache,
        );
        setOptions(visible);
        setSelected(
          visible.filter((item) => item.selected).map((item) => item.id),
        );
      })
      .catch((error) => {
        toast.error(t("error.prefix"), normalizeError(error).message);
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    api
      .getVisualEffects()
      .then((value) => {
        if (active) setVisualEffects(value);
      })
      .catch(() => undefined);
    api
      .getGameMode()
      .then((value) => {
        if (active) setGameMode(value);
      })
      .catch(() => undefined);
    return () => {
      active = false;
    };
  }, [showGameCache, t, toast]);

  const selectedOptions = useMemo(
    () => options.filter((option) => selected.includes(option.id)),
    [options, selected],
  );
  const attentionSelected = selectedOptions.some(
    (option) => option.risk !== "safe",
  );

  const toggleOption = (id: string) => {
    setSelected((previous) =>
      previous.includes(id)
        ? previous.filter((value) => value !== id)
        : [...previous, id],
    );
    setLastResult(null);
    setPreview(null);
  };

  const selectPreset = (preset: "quick" | "advanced" | "all") => {
    if (preset === "quick") {
      setSelected(
        options
          .filter((option) =>
            ["temp", "windows_temp", "browser", "thumbnail", "dns_cache"].includes(
              option.id,
            ),
          )
          .map((option) => option.id),
      );
    } else if (preset === "advanced") {
      setSelected(
        options
          .filter((option) => option.id !== "recycle_bin")
          .map((option) => option.id),
      );
    } else {
      setSelected(options.map((option) => option.id));
    }
    setLastResult(null);
    setPreview(null);
  };

  const clean = async (ids: string[]) => {
    if (ids.length === 0) {
      toast.warning(t("opt.noneSelected"));
      return;
    }
    const includesRecycle = ids.includes("recycle_bin");
    const includesUpdate = ids.includes("windows_update_cache");
    const includesDelivery = ids.includes("delivery_optimization");
    // Derive the admin requirement from the shared option metadata so the UI
    // stays in sync with the backend gate.
    const requiresAdmin = options.some(
      (option) => ids.includes(option.id) && option.requires_admin,
    );
    // Recycle Bin contents cannot be reconstructed, so a batch that includes it
    // is offered without a backup and requires an explicit acknowledgement.
    const result = await confirm({
      title: t("opt.cleanTitle"),
      description: t("opt.confirmClean", { count: ids.length }),
      impact: `${t("opt.cleanImpact")}${includesRecycle ? `\n${t("opt.recycleWarning")}` : ""}${includesUpdate ? `\n${t("clean.windows_update_cache.desc")}` : ""}${includesDelivery ? `\n${t("clean.delivery_optimization.desc")}` : ""}`,
      risk: includesRecycle || requiresAdmin ? "attention" : "safe",
      backupSupported: !includesRecycle,
      acknowledgeLabel: includesRecycle
        ? t("opt.recycleAcknowledge")
        : undefined,
      requiresAdmin,
      confirmLabel: t("opt.runSelected"),
    });
    if (!result.confirmed) return;
    setCleaning(ids.length > 5 ? "advanced" : "quick");
    setLastResult(null);
    try {
      const cleanup = await api.runCleanup(
        ids,
        includesRecycle ? false : result.backup,
        includesRecycle,
      );
      setLastResult(cleanup);
      toast.success(
        t("opt.cleanSuccess"),
        `${formatBytes(cleanup.freed_bytes)} ┬À ${cleanup.removed_files} ${t(cleanup.backup ? "opt.backedUp" : "opt.removed").toLowerCase()}`,
      );
      await refreshSnapshot();
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setCleaning(null);
    }
  };

  const runPreview = async (ids: string[]) => {
    if (ids.length === 0) {
      toast.warning(t("opt.noneSelected"));
      return;
    }
    setPreviewing(true);
    setPreview(null);
    try {
      setPreview(await api.cleanupDryRun(ids));
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setPreviewing(false);
    }
  };

  const applyVisual = async (mode: VisualEffectMode) => {
    const result = await confirm({
      title: t("opt.visualEffects"),
      description: t(`opt.visual.${mode}`),
      impact: t(`visual.${mode}`),
      risk: "attention",
      backupSupported: true,
      requiresAdmin: true,
      confirmLabel: t("common.apply"),
    });
    if (!result.confirmed) return;
    try {
      await api.setVisualEffects(mode, result.backup);
      toast.success(t("common.success"), t(`opt.visual.${mode}`));
      setVisualEffects(await api.getVisualEffects());
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    }
  };

  const toggleGameMode = async () => {
    const enabled = !gameMode;
    const result = await confirm({
      title: t("opt.gameMode"),
      description: enabled ? t("opt.gameModeOn") : t("opt.gameModeOff"),
      impact: t("gaming.impact"),
      risk: "attention",
      backupSupported: true,
      requiresAdmin: true,
      confirmLabel: enabled ? t("opt.enable") : t("opt.disable"),
    });
    if (!result.confirmed) return;
    setGameBusy(true);
    try {
      await api.setGameMode(enabled, result.backup);
      setGameMode(enabled);
      toast.success(
        enabled ? t("gaming.enabled") : t("gaming.disabled"),
      );
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setGameBusy(false);
    }
  };

  const networkAction = async (
    action: "optimize" | "winsock" | "dns" | "tcpip",
  ) => {
    const titles = {
      optimize: t("opt.optimizeNetwork"),
      winsock: t("opt.resetWinsock"),
      dns: t("opt.resetDns"),
      tcpip: t("opt.resetTcpip"),
    };
    const descriptions = {
      optimize: t("opt.optimizeNetworkDesc"),
      winsock: t("opt.resetWinsockDesc"),
      dns: t("opt.resetDnsDesc"),
      tcpip: t("opt.resetTcpipDesc"),
    };
    const result = await confirm({
      title: titles[action],
      description: descriptions[action],
      impact: t("network.impact"),
      risk: action === "tcpip" ? "critical" : "attention",
      backupSupported: action === "optimize" || action === "tcpip",
      requiresAdmin: true,
      confirmLabel: t("common.apply"),
    });
    if (!result.confirmed) return;
    setNetworkBusy(action);
    try {
      if (action === "optimize") {
        await api.optimizeNetwork(result.backup);
      } else {
        await api.resetNetwork(action, result.backup);
      }
      toast.success(titles[action], t("opt.restartRequired"));
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setNetworkBusy(null);
    }
  };

  const loadPersonalization = async () => {
    try {
      const state = await api.personalizationState();
      setPersById(Object.fromEntries(state.settings.map((s) => [s.id, s])));
    } catch {
      // Essential/Advanced rows still render from static definitions.
    }
  };

  const loadOptional = async () => {
    setOptionalLoading(true);
    setOptionalFailed(false);
    try {
      const [items, services] = await Promise.all([
        api.startupItems(),
        api.services(),
      ]);
      setStartupItems(items);
      setFpsServices(services);
    } catch {
      setOptionalFailed(true);
    } finally {
      setOptionalLoading(false);
    }
  };

  const loadPowerPlans = async (showLoading = true) => {
    if (showLoading) setPowerPlansLoading(true);
    setPowerPlansFailed(false);
    try {
      const plans = await api.powerPlans();
      setPowerPlans(plans);
      const active = plans.find((plan) => plan.is_active);
      setSelectedPowerGuid(active?.guid ?? "");
    } catch {
      setPowerPlansFailed(true);
    } finally {
      if (showLoading) setPowerPlansLoading(false);
    }
  };

  const powerPlanLabel = (plan: PowerPlan) => {
    const guid = plan.guid.toLowerCase();
    if (guid === "381b4222-f694-41f0-9685-ff5bb260df2e")
      return t("opt.powerPlan.balanced");
    if (guid === "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c")
      return t("opt.powerPlan.high");
    if (guid === "a1841308-3541-4fab-bc81-f71556f20b4a")
      return t("opt.powerPlan.saver");
    if (isUltimatePowerPlan(plan)) return t("opt.powerPlan.ultimate");
    return plan.name;
  };

  useEffect(() => {
    if (!fpsVisible) return;
    void loadPersonalization();
    void loadOptional();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [fpsVisible]);

  useEffect(() => {
    if (tab !== "gaming") return;
    void loadPowerPlans();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tab]);

  const eligibleStartup = startupItems.filter((i) => i.enabled);
  const eligibleServices = fpsServices.filter(
    (s) => s.startup_type === "Automatic" || s.startup_type === "AutomaticDelayedStart",
  );

  // Detect personalization settings that have an explicit (non-default) value in the current registry state.
  const detectableTweaks = Object.entries(persById)
    .filter(([, s]) => s.explicit)
    .map(([id, s]) => ({
      id,
      current_state: s.enabled ? t("common.on") : t("common.off"),
    }));

  // Presets only pre-check Essential Tweaks; they must never auto-check the
  // Advanced CAUTION items — those require an explicit user tick.
  const applyFpsPreset = (preset: "standard" | "minimal" | "advanced" | "clear") => {
    if (preset === "clear") setSelectedTweaks([]);
    else if (preset === "minimal")
      setSelectedTweaks(["dark_mode_system", "show_file_extensions"]);
    else if (preset === "standard")
      setSelectedTweaks([
        "dark_mode_system",
        "dark_mode_apps",
        "show_file_extensions",
        "show_hidden_files",
      ]);
    else setSelectedTweaks(ESSENTIAL_TWEAKS.map((x) => x.id));
  };

  const toggleTweak = (id: string) =>
    setSelectedTweaks((p) => (p.includes(id) ? p.filter((x) => x !== id) : [...p, id]));
  const toggleStartup = (key: string) =>
    setSelectedStartup((p) => (p.includes(key) ? p.filter((x) => x !== key) : [...p, key]));
  const toggleService = (name: string) =>
    setSelectedServices((p) => (p.includes(name) ? p.filter((x) => x !== name) : [...p, name]));

  const onOff = (v: boolean) => (v ? t("common.on") : t("common.off"));

  const runFpsOptimize = async () => {
    const tweaks = ALL_TWEAKS.filter((x) => selectedTweaks.includes(x.id));
    const startups = eligibleStartup
      .filter((i) => selectedStartup.includes(`${i.location}|${i.name}`))
      .sort((a, b) => `${a.location}|${a.name}`.localeCompare(`${b.location}|${b.name}`));
    const svcs = eligibleServices
      .filter((s) => selectedServices.includes(s.name))
      .sort((a, b) => a.name.localeCompare(b.name));

    const lines: string[] = [
      `1. ${t("opt.gameMode")}: ${onOff(gameMode)} -> ${onOff(true)}`,
      `2. ${t("opt.visualEffects")}: ${visualEffects || "-"} -> ${t("opt.visual.performance")}`,
      ...tweaks.map(
        (x, idx) =>
          `${idx + 3}. ${t(`personalization.setting.${x.id}.label`)}: ${onOff(persById[x.id]?.enabled ?? false)} -> ${onOff(x.target)}`,
      ),
      ...startups.map(
        (i, idx) =>
          `${idx + 3 + tweaks.length}. ${i.name}: ${onOff(i.enabled)} -> ${onOff(false)}`,
      ),
      ...svcs.map(
        (s, idx) =>
          `${idx + 3 + tweaks.length + startups.length}. ${s.display_name || s.name}: ${s.startup_type} -> Manual`,
      ),
    ];
    const total = lines.length;
    const svcAdmin = svcs.length > 0;
    const startupAdmin = startups.some(
      (i) => !(i.location === "HKCU\\Run" || i.location === "Startup (user)"),
    );
    const tweakAdmin = tweaks.some((x) => persById[x.id]?.requires_admin);
    const runningSvc = svcs.some((s) => s.status === "Running");
    const result = await confirm({
      title: t("opt.fpsTitle"),
      description: `${t("opt.fpsDesc")} (${total})\n${lines.join("\n")}`,
      impact: `${t("opt.fpsRollbackNote")}${runningSvc ? `\n${t("opt.fpsRunningNote")}` : ""}`,
      risk: "attention",
      backupSupported: true,
      requiresAdmin: svcAdmin || startupAdmin || tweakAdmin,
      confirmLabel: t("opt.fpsApply"),
    });
    if (!result.confirmed) return;
    setFpsBusy(true);
    const failed: string[] = [];
    let done = 0;
    const step = async (label: string, fn: () => Promise<unknown>) => {
      try {
        await fn();
        done += 1;
      } catch {
        failed.push(label);
      }
    };
    await step(t("opt.gameMode"), () => api.setGameMode(true, result.backup));
    await step(t("opt.visualEffects"), () =>
      api.setVisualEffects("performance", result.backup),
    );
    for (const x of tweaks) {
      const isEssential = ESSENTIAL_TWEAKS.some((e) => e.id === x.id);
      await step(t(`personalization.setting.${x.id}.label`), () =>
        isEssential
          ? api.setPersonalization(x.id, false)
          : api.setPersonalization(x.id, x.target),
      );
    }
    for (const i of startups)
      await step(i.name, () => api.setStartupItem(i.name, i.location, false));
    for (const s of svcs)
      await step(s.display_name || s.name, () =>
        api.setServiceStartup(s.name, "Manual"),
      );
    setFpsBusy(false);
    setSelectedTweaks([]);
    setSelectedStartup([]);
    setSelectedServices([]);
    try {
      setGameMode(await api.getGameMode());
      setVisualEffects(await api.getVisualEffects());
    } catch {
      // State refresh is best-effort.
    }
    void loadPersonalization();
    void loadOptional();
    if (failed.length > 0)
      toast.warning(t("opt.fpsPartial"), `${done}/${total} - ${failed.join(", ")}`);
    else toast.success(t("opt.fpsSuccess"), `${done}/${total}`);
  };

  const activePowerPlan = powerPlans.find((plan) => plan.is_active);
  const selectedPowerPlan = powerPlans.find(
    (plan) => plan.guid === selectedPowerGuid,
  );
  const hasUltimatePowerPlan = powerPlans.some(isUltimatePowerPlan);
  const powerPlanApplyDisabled =
    powerBusy !== null ||
    !activePowerPlan ||
    !selectedPowerPlan ||
    selectedPowerPlan.guid === activePowerPlan.guid;

  const applyPowerPlan = async () => {
    if (!activePowerPlan || !selectedPowerPlan) return;
    if (activePowerPlan.guid === selectedPowerPlan.guid) return;
    const result = await confirm({
      title: t("opt.powerPlanConfirmTitle"),
      description: t("opt.powerPlanConfirmDesc", {
        from: powerPlanLabel(activePowerPlan),
        to: powerPlanLabel(selectedPowerPlan),
      }),
      impact: t("opt.powerPlanRollbackNote"),
      risk: "attention",
      backupSupported: false,
      confirmLabel: t("opt.powerPlanApply"),
    });
    if (!result.confirmed) return;
    setPowerBusy("apply");
    try {
      await api.setActivePowerPlan(selectedPowerPlan.guid);
      await loadPowerPlans(false);
      toast.success(
        t("opt.powerPlanSuccessTitle"),
        t("opt.powerPlanSuccessDesc", {
          plan: powerPlanLabel(selectedPowerPlan),
        }),
      );
    } catch (error) {
      const normalized = normalizeError(error);
      const adminRequired =
        normalized.code === "admin_required" || normalized.admin_required;
      toast.error(
        t("error.prefix"),
        adminRequired
          ? t("opt.powerPlanAdminError")
          : t("opt.powerPlanError"),
      );
      void loadPowerPlans(false);
    } finally {
      setPowerBusy(null);
    }
  };

  const createUltimatePowerPlan = async () => {
    const result = await confirm({
      title: t("opt.powerPlanCreateUltimate"),
      description: t("opt.powerPlanCreateUltimateDesc"),
      impact: t("opt.powerPlanRollbackNote"),
      risk: "attention",
      backupSupported: false,
      requiresAdmin: true,
      acknowledgeLabel: t("opt.powerPlanCreateUltimateConsent"),
      confirmLabel: t("opt.powerPlanCreateUltimateConfirm"),
    });
    if (!result.confirmed) return;
    setPowerBusy("create");
    try {
      await api.ensureUltimatePlan();
      await loadPowerPlans(false);
      toast.success(t("opt.powerPlanCreateUltimateSuccess"));
    } catch (error) {
      const normalized = normalizeError(error);
      const adminRequired =
        normalized.code === "admin_required" || normalized.admin_required;
      toast.error(
        t("error.prefix"),
        adminRequired
          ? t("opt.powerPlanAdminError")
          : t("opt.powerPlanCreateUltimateError"),
      );
    } finally {
      setPowerBusy(null);
    }
  };

  const tweakRow = ({ id, target }: { id: string; target: boolean }) => {
    const st = persById[id];
    const checked = selectedTweaks.includes(id);
    return (
      <button
        key={id}
        type="button"
        onClick={() => toggleTweak(id)}
        className={cn(
          "flex w-full items-start gap-3 rounded-[9px] border p-3 text-left transition-all",
          checked
            ? "border-[var(--accent-border)] bg-[var(--accent-soft)]"
            : "border-[var(--border)] bg-[var(--bg-elevated)] hover:border-[var(--border-strong)]",
        )}
      >
        <span
          className={cn(
            "mt-0.5 grid h-4 w-4 flex-none place-items-center rounded-[4px] border",
            checked ? "border-[var(--accent)] bg-[var(--accent)] text-[#041312]" : "border-[var(--border-strong)]",
          )}
        >
          {checked && <Check size={10} strokeWidth={3} />}
        </span>
        <span className="min-w-0 flex-1">
          <span className="text-[11.5px] font-semibold text-[var(--text)]">
            {t(`personalization.setting.${id}.label`)}
          </span>
          <span className="mt-0.5 block text-[10px] leading-[1.5] text-[var(--muted)]">
            {t(`personalization.setting.${id}.desc`)}
          </span>
          <span className="mt-1 flex flex-wrap items-center gap-1.5">
            <RiskBadge level="attention" />
            {st?.requires_admin && <Badge tone="warning">{t("common.adminRequired")}</Badge>}
            <span className="text-[9.5px] text-[var(--faint)]">
              {onOff(st?.enabled ?? false)} -&gt; {onOff(target)} · {t("opt.fpsRollbackNote")}
            </span>
          </span>
        </span>
      </button>
    );
  };

  // Recovery Stage A: Memory is merged into Optimization as a section.
  if (section === "memory") return <MemoryPage />;

  return (
    <div className="reveal mx-auto w-full max-w-[1420px]">
      <PageHeader
        eyebrow={t("nav.optimization")}
        title={t("opt.title")}
        description={t("opt.subtitle")}
      />

      {tab === "clean" && (
        <div className="grid grid-cols-12 gap-4">
          <div className="col-span-8 space-y-4">
            <Card>
              <CardHeader
                title={t("opt.cleanTitle")}
                description={t("opt.cleanDesc")}
                icon={<ListChecks size={14} />}
                action={
                  <div className="flex items-center gap-1.5">
                    <Button
                      size="sm"
                      variant="ghost"
                      onClick={() => selectPreset("quick")}
                    >
                      {t("dashboard.quickClean")}
                    </Button>
                    <Button
                      size="sm"
                      variant="ghost"
                      onClick={() => selectPreset("advanced")}
                    >
                      {t("opt.tab.clean")} +
                    </Button>
                    <Button
                      size="sm"
                      variant="secondary"
                      onClick={() => selectPreset("all")}
                    >
                      {t("opt.selectAll")}
                    </Button>
                  </div>
                }
              />
              <div className="p-3">
                {loading ? (
                  <div className="space-y-2 p-1">
                    {Array.from({ length: 6 }).map((_, index) => (
                      <div key={index} className="skeleton h-12 w-full" />
                    ))}
                  </div>
                ) : (
                  <div className="grid grid-cols-2 gap-2">
                    {options.map((option) => {
                      const meta = cleanupMeta[option.id];
                      const checked = selected.includes(option.id);
                      return (
                        <button
                          key={option.id}
                          type="button"
                          onClick={() => toggleOption(option.id)}
                          className={cn(
                            "group flex items-start gap-3 rounded-[9px] border p-3 text-left transition-all",
                            checked
                              ? "border-[var(--accent-border)] bg-[var(--accent-soft)]"
                              : "border-[var(--border)] bg-[var(--bg-elevated)] hover:border-[var(--border-strong)]",
                          )}
                        >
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
                          <span className="min-w-0 flex-1">
                            <span className="flex items-center justify-between gap-2">
                              <span className="flex items-center gap-1.5 text-[11.5px] font-semibold text-[var(--text)]">
                                <span className="text-[var(--muted)]">
                                  {meta?.icon}
                                </span>
                                {t(`clean.${option.id}`)}
                              </span>
                              <span className="flex items-center gap-1.5">
                                <RiskBadge
                                  level={option.risk}
                                  showIcon={option.risk !== "safe"}
                                />
                                {option.requires_admin && (
                                  <span
                                    title={t("common.adminRequired")}
                                    className="text-[var(--warning)]"
                                  >
                                    <ShieldAlert size={13} />
                                  </span>
                                )}
                              </span>
                            </span>
                            <span className="mt-1 block text-[10px] leading-[1.5] text-[var(--muted)]">
                              {t(`clean.${option.id}.desc`)}
                            </span>
                          </span>
                        </button>
                      );
                    })}
                  </div>
                )}
                <div className="mt-3 flex flex-wrap items-center justify-between gap-3 border-t border-[var(--border)] px-1 pt-3">
                  <div className="flex items-center gap-2 text-[10.5px] text-[var(--muted)]">
                    <CircleDot size={12} className="text-[var(--accent)]" />
                    {t("opt.selected", { count: selected.length })}
                    {attentionSelected && (
                      <Badge tone="warning">{t("risk.attention")}</Badge>
                    )}
                  </div>
                  <div className="flex items-center gap-2">
                    <Button
                      size="sm"
                      variant="secondary"
                      icon={<Search size={13} />}
                      loading={previewing}
                      disabled={selected.length === 0}
                      onClick={() => void runPreview(selected)}
                    >
                      {t("opt.preview")}
                    </Button>
                    <Button
                      variant="primary"
                      size="sm"
                      icon={<Sparkles size={13} />}
                      loading={cleaning === "quick"}
                      disabled={cleaning !== null || selected.length === 0}
                      onClick={() => void clean(selected)}
                    >
                      {t("opt.runSelected")}
                    </Button>
                  </div>
                </div>
              </div>
            </Card>

            {preview && (
              <Card>
                <CardHeader
                  title={t("opt.previewTitle")}
                  description={`${t("opt.previewDesc")} ┬À ${preview.total_files} ${t("opt.previewFiles").toLowerCase()} ┬À ${formatBytes(preview.total_size)}`}
                  icon={<Search size={14} />}
                />
                <div className="divide-y divide-[var(--border)]">
                  {preview.items.map((item) => (
                    <div key={item.id} className="px-4 py-3">
                      <div className="flex flex-wrap items-center gap-1.5">
                        <span className="text-[11.5px] font-semibold text-[var(--text)]">
                          {t(`clean.${item.id}`)}
                        </span>
                        {item.missing && (
                          <Badge tone="neutral">{t("opt.previewMissing")}</Badge>
                        )}
                        {item.inaccessible && (
                          <Badge tone="warning">
                            {t("opt.previewInaccessible")}
                          </Badge>
                        )}
                        {item.id === "recycle_bin" && (
                          <Badge tone="danger">
                            {t("opt.previewIrreversible")}
                          </Badge>
                        )}
                      </div>
                      <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-0.5 text-[10px] text-[var(--muted)]">
                        <span>
                          {t("opt.previewFiles")}:{" "}
                          <span className="numeric text-[var(--text-soft)]">
                            {item.file_count}
                          </span>
                        </span>
                        {item.folder_count > 0 && (
                          <span>
                            {t("opt.previewFolders")}:{" "}
                            <span className="numeric text-[var(--text-soft)]">
                              {item.folder_count}
                            </span>
                          </span>
                        )}
                        <span>
                          {t("opt.previewSize")}:{" "}
                          <span className="numeric text-[var(--text-soft)]">
                            {formatBytes(item.total_size)}
                          </span>
                        </span>
                        {item.locked_count > 0 && (
                          <span>
                            {t("opt.previewLocked")}:{" "}
                            <span className="numeric text-[var(--warning)]">
                              {item.locked_count}
                            </span>
                          </span>
                        )}
                      </div>
                      {item.sample_paths.length > 0 && (
                        <div className="mt-1.5">
                          <div className="text-[9px] uppercase tracking-wide text-[var(--faint)]">
                            {t("opt.previewSample")}
                          </div>
                          <div className="mt-0.5 max-h-[72px] overflow-hidden rounded-[6px] border border-[var(--border)] bg-[var(--bg-elevated)] p-2 font-mono text-[9.5px] leading-relaxed text-[var(--muted)]">
                            {item.sample_paths.slice(0, 6).map((path) => (
                              <div key={path} className="truncate" title={path}>
                                {path}
                              </div>
                            ))}
                            {item.file_count > 6 && (
                              <div className="text-[var(--faint)]">
                                ÔÇĞ +{item.file_count - 6}
                              </div>
                            )}
                          </div>
                        </div>
                      )}
                      {item.locked_sample.length > 0 && (
                        <div className="mt-1.5">
                          <div className="text-[9px] uppercase tracking-wide text-[var(--faint)]">
                            {t("opt.previewLocked")}
                          </div>
                          <div className="mt-0.5 max-h-[72px] overflow-hidden rounded-[6px] border border-[var(--border)] bg-[var(--bg-elevated)] p-2 font-mono text-[9.5px] leading-relaxed text-[var(--warning)]">
                            {item.locked_sample.slice(0, 4).map((path) => (
                              <div key={path} className="truncate" title={path}>
                                {path}
                              </div>
                            ))}
                          </div>
                        </div>
                      )}
                    </div>
                  ))}
                </div>
              </Card>
            )}

            {lastResult && (
              <Card className="p-4">
                <div className="flex items-start justify-between">
                  <div className="flex items-center gap-2.5">
                    <div className="grid h-8 w-8 place-items-center rounded-[8px] bg-[var(--success-soft)] text-[var(--success)]">
                      <Check size={16} />
                    </div>
                    <div>
                      <div className="text-[12px] font-semibold text-[var(--text)]">
                        {t("opt.lastResult")}
                      </div>
                      <div className="text-[10px] text-[var(--muted)]">
                        {lastResult.summary}
                      </div>
                    </div>
                  </div>
                  <Badge tone="success">
                    {(lastResult.duration_ms / 1000).toFixed(1)} sn
                  </Badge>
                </div>
                <div className="mt-3 grid grid-cols-3 gap-2">
                  <ResultStat
                    label={lastResult.backup ? t("opt.backupSize") : t("opt.freed")}
                    value={formatBytes(lastResult.freed_bytes)}
                  />
                  <ResultStat
                    label={lastResult.backup ? t("opt.backedUp") : t("opt.removed")}
                    value={lastResult.removed_files.toLocaleString()}
                  />
                  <ResultStat
                    label={t("opt.skipped")}
                    value={lastResult.skipped_files.toLocaleString()}
                  />
                </div>
              </Card>
            )}
          </div>

          <div className="col-span-4 space-y-4">
            <Card>
              <CardHeader
                title={t("dashboard.smart")}
                description={t("dashboard.smartDesc")}
                icon={<Sparkles size={14} />}
              />
              <div className="p-4">
                <Button
                  variant="primary"
                  className="w-full"
                  onClick={() => onNavigate("dashboard")}
                  icon={<ChevronRight size={14} />}
                >
                  {t("dashboard.smartStart")}
                </Button>
                <div className="mt-3 space-y-2 text-[10.5px] leading-[1.5] text-[var(--muted)]">
                  <div className="flex items-start gap-2">
                    <Check size={12} className="mt-0.5 flex-none text-[var(--success)]" />
                    {t("opt.cleanInfo")}
                  </div>
                  <div className="flex items-start gap-2">
                    <Check size={12} className="mt-0.5 flex-none text-[var(--success)]" />
                    {t("confirm.backupHint")}
                  </div>
                </div>
              </div>
            </Card>

            <Card>
              <CardHeader
                title={t("opt.tab.clean")}
                icon={<Gauge size={14} />}
              />
              <div className="p-4">
                <div className="mb-2 flex items-center justify-between text-[11px]">
                  <span className="text-[var(--muted)]">
                    {t("opt.selected", { count: selected.length })}
                  </span>
                  <span className="numeric text-[var(--text)]">
                    {Math.round(
                      (selected.length / Math.max(1, options.length)) * 100,
                    )}
                    %
                  </span>
                </div>
                <Progress
                  value={(selected.length / Math.max(1, options.length)) * 100}
                />
                <p className="mt-3 text-[10px] leading-[1.55] text-[var(--muted)]">
                  {t("opt.cleanInfo")}
                </p>
                <InlineNotice
                  tone="warning"
                  icon={<AlertTriangle size={13} />}
                  title={t("risk.attention")}
                >
                  {t("clean.recycle_bin.desc")}
                </InlineNotice>
              </div>
            </Card>
          </div>
        </div>
      )}

      {tab === "gaming" && (
        <div className="grid grid-cols-12 gap-4">
          <Card className="col-span-6">
            <CardHeader
              title={t("opt.gameMode")}
              description={t("opt.gameModeDesc")}
              icon={<Gamepad2 size={14} />}
            />
            <div className="p-4">
              <div className="rounded-[10px] border border-[var(--border)] bg-[var(--bg-elevated)] p-4">
                <div className="flex items-center justify-between">
                  <div>
                    <div className="text-[12px] font-semibold">
                      {t("opt.gameMode")}
                    </div>
                    <div className="mt-0.5 text-[10.5px] text-[var(--muted)]">
                      {t("opt.gameModeDesc")}
                    </div>
                  </div>
                  <Badge tone={gameMode ? "success" : "neutral"}>
                    {gameMode ? t("opt.gameModeOn") : t("opt.gameModeOff")}
                  </Badge>
                </div>
                <div className="mt-4 grid grid-cols-3 gap-2">
                  {["game_dvr", "power", "network"].map((item) => (
                    <div
                      key={item}
                      className="rounded-[7px] border border-[var(--border)] bg-[var(--panel)] px-2 py-2 text-center text-[9.5px] font-medium text-[var(--muted)]"
                    >
                      {item === "game_dvr"
                        ? "Game DVR"
                        : item === "power"
                          ? "Power"
                          : "TCP"}
                      <div className="mt-1 text-[8.5px] text-[var(--faint)]">
                        {t("common.optional")}
                      </div>
                    </div>
                  ))}
                </div>
                <Button
                  variant="primary"
                  className="mt-4 w-full"
                  icon={<Zap size={14} />}
                  loading={gameBusy}
                  onClick={() => void toggleGameMode()}
                >
                  {gameMode ? t("opt.disable") : t("opt.enable")}
                </Button>
              </div>
              <InlineNotice
                tone="info"
                icon={<ShieldAlert size={13} />}
              >
                {t("gaming.impact")}
              </InlineNotice>
            </div>
          </Card>

          <Card className="col-span-6">
            <CardHeader
              title={t("opt.visualEffects")}
              description={t("opt.visualEffectsDesc")}
              icon={<MonitorCog size={14} />}
              action={
                visualEffects ? (
                  <Badge tone="accent">{visualEffects}</Badge>
                ) : undefined
              }
            />
            <div className="space-y-2 p-4">
              {visualOptions.map(({ mode, label, sublabel }) => (
                <button
                  key={mode}
                  type="button"
                  onClick={() => void applyVisual(mode)}
                  className="flex w-full items-center justify-between rounded-[9px] border border-[var(--border)] bg-[var(--bg-elevated)] p-3 text-left transition-colors hover:border-[var(--accent-border)] hover:bg-[var(--accent-soft)]"
                >
                  <div>
                    <div className="text-[11.5px] font-semibold text-[var(--text)]">
                      {label}
                    </div>
                    <div className="mt-0.5 text-[10px] text-[var(--muted)]">
                      {sublabel} ┬À {t(`visual.${mode}`)}
                    </div>
                  </div>
                  <ChevronRight size={14} className="text-[var(--faint)]" />
                </button>
              ))}
              <InlineNotice tone="info" icon={<ShieldAlert size={13} />}>
                {t("confirm.backupHint")}
              </InlineNotice>
            </div>
          </Card>

          {fpsVisible && (
            <Card className="col-span-12">
              <CardHeader
                title={t("opt.fpsTitle")}
                description={t("opt.fpsDesc")}
                icon={<Gauge size={14} />}
              />
              <div className="space-y-4 p-4">
                <div className="flex flex-wrap items-center gap-1.5">
                  <Button size="sm" variant="ghost" onClick={() => applyFpsPreset("standard")}>{t("opt.fpsPresetStandard")}</Button>
                  <Button size="sm" variant="ghost" onClick={() => applyFpsPreset("minimal")}>{t("opt.fpsPresetMinimal")}</Button>
                  <Button size="sm" variant="ghost" onClick={() => applyFpsPreset("advanced")}>{t("opt.fpsPresetAdvanced")}</Button>
                  <Button size="sm" variant="secondary" onClick={() => applyFpsPreset("clear")}>{t("opt.fpsPresetClear")}</Button>
                  <Button size="sm" onClick={() => setShowSelectInstalled((v) => !v)}>{t("opt.fpsSelectInstalled")}</Button>
                  <Button size="sm" onClick={() => setShowAppxRemoval((v) => !v)}>{t("opt.fpsAppxRemoval")}</Button>
                </div>

                <div>
                  <div className="mb-2 text-[11.5px] font-semibold text-[var(--text)]">{t("opt.fpsEssentialTitle")}</div>
                  <div className="mb-2 text-[10px] text-[var(--muted)]">{t("opt.fpsEssentialDesc")}</div>
                  <div className="grid grid-cols-2 gap-2">{ESSENTIAL_TWEAKS.map(tweakRow)}</div>
                </div>

                <div className="grid grid-cols-2 gap-2">
                  <div className="mb-2 text-[11.5px] font-semibold text-[var(--text)]">{t("opt.fpsCustomizeTitle")}</div>
                  <div className="mb-2 text-[10px] text-[var(--muted)]">{t("opt.fpsCustomizeDesc")}</div>
                  <div className="grid grid-cols-2 gap-2">
                    {CUSTOMIZE_TWEAKS.map(tweakRow)}
                  </div>
                </div>

                <div className="rounded-[9px] border border-[var(--warning)] bg-[var(--bg-elevated)]">
                  <button
                    type="button"
                    onClick={() => setAdvancedOpen((v) => !v)}
                    className="flex w-full items-center justify-between p-3 text-left"
                    aria-expanded={advancedOpen}
                    aria-controls="advanced-panel"
                  >
                    <span>
                      <span className="block text-[11.5px] font-semibold text-[var(--warning)]">{t("opt.fpsAdvancedTitle")}</span>
                      <span className="mt-0.5 block text-[10px] text-[var(--muted)]">{t("opt.fpsAdvancedDesc")}</span>
                    </span>
                    <ChevronDown size={14} className={cn("text-[var(--faint)] transition-transform", advancedOpen && "rotate-180")} />
                  </button>
                  {advancedOpen && (
                    <div id="advanced-panel" className="space-y-2 px-3 pb-3">
                      <InlineNotice tone="warning" icon={<AlertTriangle size={13} />}>
                        {t("opt.fpsCautionBanner")}
                      </InlineNotice>
                      <div className="grid grid-cols-2 gap-2">{ADVANCED_TWEAKS.map(tweakRow)}</div>
                    </div>
                  )}
                </div>

                <div className="rounded-[9px] border border-[var(--border)] bg-[var(--bg-elevated)]">
                  <button
                    type="button"
                    onClick={() => setOptionalOpen((v) => !v)}
                    className="flex w-full items-center justify-between p-3 text-left"
                    aria-expanded={optionalOpen}
                    aria-controls="optional-startup-services-panel"
                  >
                    <span>
                      <span className="block text-[11.5px] font-semibold text-[var(--warning)]">{t("opt.fpsOptionalTitle")}</span>
                      <span className="mt-0.5 block text-[10px] text-[var(--muted)]">{t("opt.fpsOptionalDesc")}</span>
                      {selectedStartup.length + selectedServices.length > 0 && (
                        <span className="text-[10px] text-[var(--muted)] ml-2">
                          {t("opt.fpsOptionalSelected", { n: selectedStartup.length + selectedServices.length })}
                        </span>
                      )}
                    </span>
                    <ChevronDown size={14} className={cn("text-[var(--faint)] transition-transform", optionalOpen && "rotate-180")} />
                  </button>
                  {optionalOpen && (
                    <div id="optional-startup-services-panel" className="space-y-2 px-3 pb-3">
                      {optionalLoading ? (
                        <div className="skeleton h-12 w-full" />
                      ) : optionalFailed ? (
                        <div className="flex items-center gap-2">
                          <span className="text-[10.5px] text-[var(--warning)]">{t("opt.fpsLoadFailed")}</span>
                          <Button size="sm" variant="secondary" onClick={() => void loadOptional()}>{t("opt.fpsRetry")}</Button>
                        </div>
                      ) : (
                        <div className="grid grid-cols-2 gap-2">
                          {eligibleStartup.map((item) => {
                            const key = `${item.location}|${item.name}`;
                            const checked = selectedStartup.includes(key);
                            const machine = !(item.location === "HKCU\\Run" || item.location === "Startup (user)");
                            return (
                              <button key={key} type="button" onClick={() => toggleStartup(key)} className={cn("flex items-start gap-3 rounded-[9px] border p-3 text-left", checked ? "border-[var(--accent-border)] bg-[var(--accent-soft)]" : "border-[var(--border)] bg-[var(--bg-elevated)]")}>
                                <span className={cn("mt-0.5 grid h-4 w-4 flex-none place-items-center rounded-[4px] border", checked ? "border-[var(--accent)] bg-[var(--accent)] text-[#041312]" : "border-[var(--border-strong)]")}>{checked && <Check size={10} strokeWidth={3} />}</span>
                                <span className="min-w-0 flex-1">
                                  <span className="text-[11.5px] font-semibold text-[var(--text)]">{item.name}</span>
                                  <span className="mt-0.5 block text-[10px] text-[var(--muted)]">{item.location}</span>
                                  <span className="mt-1 flex items-center gap-1.5"><RiskBadge level="attention" />{machine && <Badge tone="warning">{t("common.adminRequired")}</Badge>}<span className="text-[9.5px] text-[var(--faint)]">{onOff(item.enabled)} -&gt; {onOff(false)}</span></span>
                                </span>
                              </button>
                            );
                          })}
                          {eligibleServices.map((svc) => {
                            const checked = selectedServices.includes(svc.name);
                            return (
                              <button key={svc.name} type="button" onClick={() => toggleService(svc.name)} className={cn("flex items-start gap-3 rounded-[9px] border p-3 text-left", checked ? "border-[var(--accent-border)] bg-[var(--accent-soft)]" : "border-[var(--border)] bg-[var(--bg-elevated)]")}>
                                <span className={cn("mt-0.5 grid h-4 w-4 flex-none place-items-center rounded-[4px] border", checked ? "border-[var(--accent)] bg-[var(--accent)] text-[#041312]" : "border-[var(--border-strong)]")}>{checked && <Check size={10} strokeWidth={3} />}</span>
                                <span className="min-w-0 flex-1">
                                  <span className="text-[11.5px] font-semibold text-[var(--text)]">{svc.display_name || svc.name}</span>
                                  <span className="mt-0.5 block text-[10px] text-[var(--muted)]">{svc.name} · {svc.status}</span>
                                  <span className="mt-1 flex items-center gap-1.5"><RiskBadge level="attention" /><Badge tone="warning">{t("common.adminRequired")}</Badge><span className="text-[9.5px] text-[var(--faint)]">{svc.startup_type} -&gt; Manual</span></span>
                                </span>
                              </button>
                            );
                          })}
                        </div>
                      )}
                    </div>
                  )}
                </div>

                <Button variant="primary" className="w-full" icon={<Zap size={14} />} loading={fpsBusy} onClick={() => void runFpsOptimize()}>
                  {t("opt.fpsApply")}
                </Button>
              </div>
            </Card>
          )}

          <Card className="col-span-12">
            <CardHeader
              title={t("opt.powerPlanTitle")}
              description={t("opt.powerPlanDesc")}
              icon={<PowerModeIcon size={14} />}
              action={
                activePowerPlan ? (
                  <Badge tone="success">{t("opt.powerPlanActive")}</Badge>
                ) : undefined
              }
            />
            <div className="space-y-3 p-4">
              {powerPlansFailed ? (
                <div className="flex items-center gap-2">
                  <span className="text-[10.5px] text-[var(--warning)]">
                    {t("opt.powerPlanLoadFailed")}
                  </span>
                  <Button
                    size="sm"
                    variant="secondary"
                    onClick={() => void loadPowerPlans()}
                  >
                    {t("opt.fpsRetry")}
                  </Button>
                </div>
              ) : powerPlansLoading ? (
                <div className="skeleton h-12 w-full" />
              ) : (
                <>
                  <div className="grid gap-2" role="radiogroup">
                    {powerPlans.map((plan) => {
                      const checked = selectedPowerGuid === plan.guid;
                      return (
                        <button
                          key={plan.guid}
                          type="button"
                          role="radio"
                          aria-checked={checked}
                          onClick={() => setSelectedPowerGuid(plan.guid)}
                          className={cn(
                            "flex w-full items-start gap-3 rounded-[9px] border p-3 text-left transition-colors",
                            checked
                              ? "border-[var(--accent-border)] bg-[var(--accent-soft)]"
                              : "border-[var(--border)] bg-[var(--bg-elevated)]",
                          )}
                        >
                          <span
                            className={cn(
                              "mt-0.5 grid h-4 w-4 flex-none place-items-center rounded-full border",
                              checked
                                ? "border-[var(--accent)] bg-[var(--accent)] text-[#041312]"
                                : "border-[var(--border-strong)]",
                            )}
                          >
                            {checked && <Check size={10} strokeWidth={3} />}
                          </span>
                          <span className="min-w-0 flex-1">
                            <span className="flex items-center gap-2">
                              <span className="text-[11.5px] font-semibold text-[var(--text)]">
                                {powerPlanLabel(plan)}
                              </span>
                              {plan.is_active && (
                                <Badge tone="success">
                                  {t("opt.powerPlanActive")}
                                </Badge>
                              )}
                            </span>
                            <span className="mt-0.5 block text-[10px] text-[var(--muted)]">
                              {plan.guid}
                            </span>
                          </span>
                        </button>
                      );
                    })}
                  </div>

                  <Button
                    variant="primary"
                    icon={<PowerModeIcon size={14} />}
                    loading={powerBusy === "apply"}
                    disabled={powerPlanApplyDisabled}
                    onClick={() => void applyPowerPlan()}
                  >
                    {t("opt.powerPlanApply")}
                  </Button>

                  <InlineNotice tone="info" icon={<ShieldAlert size={13} />}>
                    {t("opt.powerPlanRollbackNote")}
                  </InlineNotice>

                  {!hasUltimatePowerPlan && (
                    <div className="flex flex-wrap items-center gap-2 rounded-[9px] border border-[var(--border)] bg-[var(--bg-elevated)] p-3">
                      <span className="min-w-0 flex-1 text-[10.5px] leading-snug text-[var(--muted)]">
                        {t("opt.powerPlanCreateUltimateDesc")}
                      </span>
                      <Button
                        variant="secondary"
                        icon={<PowerModeIcon size={14} />}
                        loading={powerBusy === "create"}
                        disabled={powerBusy !== null}
                        onClick={() => void createUltimatePowerPlan()}
                      >
                        {t("opt.powerPlanCreateUltimate")}
                      </Button>
                      <Badge tone="warning">{t("common.adminRequired")}</Badge>
                    </div>
                  )}
                </>
              )}
            </div>
          </Card>
        </div>
      )}

      {tab === "network" && (
        <div className="grid grid-cols-12 gap-4">
          <div className="col-span-8 space-y-3">
            <Card>
              <CardHeader
                title={t("opt.networkTitle")}
                description={t("opt.networkDesc")}
                icon={<Network size={14} />}
              />
              <div className="grid gap-2 p-4">
                <NetworkAction
                  icon={<Wifi size={16} />}
                  title={t("opt.optimizeNetwork")}
                  description={t("opt.optimizeNetworkDesc")}
                  risk="attention"
                  loading={networkBusy === "optimize"}
                  onClick={() => void networkAction("optimize")}
                />
                <NetworkAction
                  icon={<Network size={16} />}
                  title={t("opt.resetWinsock")}
                  description={t("opt.resetWinsockDesc")}
                  risk="attention"
                  loading={networkBusy === "winsock"}
                  onClick={() => void networkAction("winsock")}
                />
                <NetworkAction
                  icon={<Globe2 size={16} />}
                  title={t("opt.resetDns")}
                  description={t("opt.resetDnsDesc")}
                  risk="safe"
                  loading={networkBusy === "dns"}
                  onClick={() => void networkAction("dns")}
                />
                <NetworkAction
                  icon={<RefreshCcw size={16} />}
                  title={t("opt.resetTcpip")}
                  description={t("opt.resetTcpipDesc")}
                  risk="critical"
                  loading={networkBusy === "tcpip"}
                  onClick={() => void networkAction("tcpip")}
                />
              </div>
            </Card>
          </div>
          <div className="col-span-4 space-y-4">
            <Card>
              <CardHeader
                title={t("opt.tab.network")}
                icon={<Network size={14} />}
              />
              <div className="p-4">
                <InlineNotice
                  tone="warning"
                  icon={<AlertTriangle size={13} />}
                  title={t("risk.critical")}
                >
                  {t("network.resetImpact")}
                </InlineNotice>
                <div className="mt-3 text-[10.5px] leading-[1.55] text-[var(--muted)]">
                  {t("opt.restartRequired")}
                </div>
              </div>
            </Card>
            <Card className="p-4">
              <div className="section-label mb-2">{t("common.admin")}</div>
              <div className="flex items-center gap-2 text-[11px] text-[var(--muted)]">
                {isAdmin ? (
                  <Check size={13} className="text-[var(--success)]" />
                ) : (
                  <ShieldAlert size={13} className="text-[var(--warning)]" />
                )}
                {isAdmin ? t("common.enabled") : t("common.adminRequiredText")}
              </div>
            </Card>
          </div>
        </div>
      )}
    </div>
  );
}

function ResultStat({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-[7px] border border-[var(--border)] bg-[var(--bg-elevated)] px-2.5 py-2">
      <div className="text-[9.5px] text-[var(--faint)]">{label}</div>
      <div className="numeric mt-0.5 text-[12px] font-semibold text-[var(--text)]">
        {value}
      </div>
    </div>
  );
}

function NetworkAction({
  icon,
  title,
  description,
  risk,
  loading,
  onClick,
}: {
  icon: ReactNode;
  title: string;
  description: string;
  risk: "safe" | "attention" | "critical";
  loading: boolean;
  onClick: () => void;
}) {
  const { t } = useI18n();
  return (
    <div className="flex items-center justify-between gap-3 rounded-[9px] border border-[var(--border)] bg-[var(--bg-elevated)] p-3">
      <div className="flex min-w-0 items-start gap-2.5">
        <div className="mt-0.5 grid h-7 w-7 flex-none place-items-center rounded-[7px] border border-[var(--border)] bg-[var(--panel)] text-[var(--accent)]">
          {icon}
        </div>
        <div>
          <div className="flex items-center gap-2">
            <span className="text-[11.5px] font-semibold text-[var(--text)]">
              {title}
            </span>
            <RiskBadge level={risk} />
          </div>
          <div className="mt-0.5 text-[10px] leading-[1.5] text-[var(--muted)]">
            {description}
          </div>
        </div>
      </div>
      <Button
        size="sm"
        variant="secondary"
        loading={loading}
        onClick={onClick}
        icon={<ChevronRight size={12} />}
      >
        {t("common.apply")}
      </Button>
    </div>
  );
}
