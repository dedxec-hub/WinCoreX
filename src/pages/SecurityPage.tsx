import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import {
  Activity,
  AlertTriangle,
  Check,
  ChevronRight,
  Cloud,
  Flame,
  Lock,
  Plus,
  RefreshCcw,
  RotateCcw,
  ScanLine,
  Shield,
  ShieldAlert,
  ShieldCheck,
  ShieldOff,
  Trash2,
  Users,
  X,
} from "lucide-react";
import { api, normalizeError } from "../lib/api";
import { useApp } from "../lib/app-context";
import { useI18n } from "../lib/i18n";
import type {
  DefenderStatus,
  FirewallRule,
  FirewallStatus,
} from "../lib/types";
import { cn } from "../lib/utils";
import { useConfirm } from "../components/ConfirmProvider";
import { useToast } from "../components/ToastProvider";
import { Badge } from "../components/Badges";
import {
  Button,
  Card,
  CardHeader,
  EmptyState,
  InlineNotice,
  PageHeader,
  Toggle,
} from "../components/ui";

type Tab = "firewall" | "defender";

export function SecurityPage({ section }: { section: string }) {
  const { t } = useI18n();
  const { isAdmin } = useApp();
  const { confirm } = useConfirm();
  const toast = useToast();
  const tab: Tab = section === "defender" ? "defender" : "firewall";
  const [firewall, setFirewall] = useState<FirewallStatus | null>(null);
  const [rules, setRules] = useState<FirewallRule[]>([]);
  const [defender, setDefender] = useState<DefenderStatus | null>(null);
  const [loadingFirewall, setLoadingFirewall] = useState(true);
  const [loadingDefender, setLoadingDefender] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);

  // Known backend busy ID patterns (must match the values setBusy() assigns in
  // each operation handler below). These are the exact identifiers the backend
  // uses for its OperationManager resource tracking.
  // - fw-${profile}: setFirewall          (profile: "personal"|"game"|"advanced")
  // - fw-reset:                         resetFirewall
  // - rule-${name}:                     addFirewallRule / removeFirewallRule
  // - def-${feature}:                   setDefender         (feature: "realtime"|"cloud"|"samples")
  // - def-reset:                        resetDefender
  // - scan-${type}:                     runDefenderScan   (type: "quick"|"full")

  // Precise busy-state checks using exact / documented prefix patterns.
  // Using exact equality where the full ID is known, and documented prefix
  // patterns for cases where the full string varies by profile/feature name.
  const firewallBusy =
    busy === "fw-reset" ||
    busy?.startsWith("rule-") ||
    // fw-${profile} covers fw-personal, fw-game, fw-advanced
    (busy?.startsWith("fw-") && busy !== "fw-reset");

  const defenderConfigBusy = Boolean(busy?.startsWith("def-"));

  const defenderScanBusy = Boolean(busy?.startsWith("scan-"));
  const [ruleForm, setRuleForm] = useState({
    name: "",
    direction: "in" as "in" | "out",
    action: "allow" as "allow" | "block",
    protocol: "tcp" as "tcp" | "udp",
    port: "",
  });

  const loadFirewall = async () => {
    setLoadingFirewall(true);
    try {
      const [status, ruleList] = await Promise.all([
        api.firewallStatus(),
        api.firewallRules(),
      ]);
      setFirewall(status);
      setRules(ruleList);
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message || t("common.error"));
    } finally {
      setLoadingFirewall(false);
    }
  };

  const loadDefender = async () => {
    setLoadingDefender(true);
    try {
      setDefender(await api.defenderStatus());
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setLoadingDefender(false);
    }
  };

  useEffect(() => {
    void loadFirewall();
    void loadDefender();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const setProfile = async (profile: string, enabled: boolean) => {
    const result = await confirm({
      title: `${profile} — ${enabled ? t("common.enable") : t("common.disable")}`,
      description: enabled
        ? t("firewall.enableWarning")
        : t("firewall.disableWarning"),
      impact: t("firewall.impact"),
      risk: enabled ? "attention" : "critical",
      backupSupported: true,
      requiresAdmin: true,
      acknowledgeLabel: enabled ? undefined : t("firewall.disableWarning"),
      confirmLabel: enabled ? t("common.enable") : t("common.disable"),
    });
    if (!result.confirmed) return;
    setBusy(`fw-${profile}`);
    try {
      await api.setFirewall(profile, enabled, result.backup);
      toast.success(
        t("common.success"),
        `${profile}: ${enabled ? t("common.enabled") : t("common.disabled")}`,
      );
      await loadFirewall();
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setBusy(null);
    }
  };

  const resetFirewall = async () => {
    const result = await confirm({
      title: t("firewall.reset"),
      description: t("firewall.resetDesc"),
      impact: t("firewall.resetImpact"),
      risk: "critical",
      backupSupported: true,
      requiresAdmin: true,
      confirmLabel: t("firewall.reset"),
    });
    if (!result.confirmed) return;
    setBusy("fw-reset");
    try {
      await api.resetFirewall(result.backup);
      toast.success(t("firewall.reset"), t("common.success"));
      await loadFirewall();
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setBusy(null);
    }
  };

  const addRule = async () => {
    const name = ruleForm.name.trim();
    const port = ruleForm.port.trim();
    if (name.length < 2 || name.length > 80) {
      toast.warning(t("error.invalidInput"), t("firewall.ruleName"));
      return;
    }
    if (!/^\d{1,5}(-\d{1,5})?(,\d{1,5}(-\d{1,5})?)*$/.test(port)) {
      toast.warning(t("error.invalidInput"), t("firewall.port"));
      return;
    }
    const result = await confirm({
      title: t("firewall.addRule"),
      description: `${name} · ${ruleForm.protocol.toUpperCase()} ${port}`,
      impact: t("firewall.ruleImpact"),
      risk: "attention",
      backupSupported: true,
      requiresAdmin: true,
      confirmLabel: t("firewall.addRule"),
    });
    if (!result.confirmed) return;
    setBusy("rule-add");
    try {
      await api.addFirewallRule(
        name,
        ruleForm.direction,
        ruleForm.action,
        ruleForm.protocol,
        port,
        result.backup,
      );
      toast.success(t("firewall.addRule"), t("common.success"));
      setRuleForm({
        name: "",
        direction: "in",
        action: "allow",
        protocol: "tcp",
        port: "",
      });
      await loadFirewall();
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setBusy(null);
    }
  };

  const removeRule = async (name: string) => {
    const result = await confirm({
      title: t("firewall.remove"),
      description: name,
      impact: t("firewall.ruleImpact"),
      risk: "attention",
      backupSupported: true,
      requiresAdmin: true,
      confirmLabel: t("firewall.remove"),
    });
    if (!result.confirmed) return;
    setBusy(`rule-${name}`);
    try {
      await api.removeFirewallRule(name, result.backup);
      toast.success(t("firewall.remove"), t("common.success"));
      await loadFirewall();
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setBusy(null);
    }
  };

  const setDefenderFeature = async (
    feature: "realtime" | "cloud" | "samples",
    enabled: boolean,
  ) => {
    const labels = {
      realtime: t("defender.realtime"),
      cloud: t("defender.cloud"),
      samples: t("defender.samples"),
    };
    const result = await confirm({
      title: `${labels[feature]} — ${enabled ? t("common.enable") : t("common.disable")}`,
      description: enabled
        ? t("defender.tamperNotice")
        : t("defender.disableWarning"),
      impact: t("defender.impact"),
      risk: !enabled && feature === "realtime" ? "critical" : "attention",
      backupSupported: true,
      requiresAdmin: true,
      acknowledgeLabel: !enabled
        ? t("defender.disableWarning")
        : undefined,
      confirmLabel: enabled ? t("common.enable") : t("common.disable"),
    });
    if (!result.confirmed) return;
    setBusy(`def-${feature}`);
    try {
      await api.setDefender(feature, enabled, result.backup);
      toast.success(t("common.success"), labels[feature]);
      await loadDefender();
    } catch (error) {
      const normalized = normalizeError(error);
      toast.error(
        t("error.prefix"),
        normalized.detail
          ? `${normalized.message}\n${normalized.detail}`
          : normalized.message,
      );
    } finally {
      setBusy(null);
    }
  };

  const scan = async (type: "quick" | "full") => {
    const result = await confirm({
      title:
        type === "quick" ? t("defender.quickScan") : t("defender.fullScan"),
      description: t("defender.scanWarning"),
      impact: t("defender.scanImpact"),
      risk: type === "full" ? "attention" : "safe",
      backupSupported: false,
      requiresAdmin: true,
      confirmLabel:
        type === "quick" ? t("defender.quickScan") : t("defender.fullScan"),
    });
    if (!result.confirmed) return;
    setBusy(`scan-${type}`);
    try {
      await api.defenderScan(type);
      toast.success(t("defender.scanStarted"), t("common.success"));
      await loadDefender();
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setBusy(null);
    }
  };

  const resetDefender = async () => {
    const result = await confirm({
      title: t("defender.resetSettings"),
      description: t("defender.resetSettings"),
      impact: t("defender.resetImpact"),
      risk: "attention",
      backupSupported: true,
      requiresAdmin: true,
      confirmLabel: t("common.restore"),
    });
    if (!result.confirmed) return;
    setBusy("def-reset");
    try {
      await api.resetDefender(result.backup);
      toast.success(t("defender.resetSettings"), t("common.success"));
      await loadDefender();
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="reveal mx-auto w-full max-w-[1420px]">
      <PageHeader
        eyebrow={t("nav.security")}
        title={t("security.title")}
        description={t("security.subtitle")}
      />

      {tab === "firewall" ? (
        <div className="grid grid-cols-12 gap-4">
          <Card className="col-span-5">
            <CardHeader
              title={t("firewall.status")}
              icon={<Flame size={14} />}
              action={
                <Button
                  size="sm"
                  variant="ghost"
                  icon={<RefreshCcw size={12} />}
                  onClick={() => void loadFirewall()}
                >
                  {t("common.refresh")}
                </Button>
              }
            />
            <div className="p-3">
              {loadingFirewall ? (
                <div className="space-y-2">
                  <div className="skeleton h-16 w-full" />
                  <div className="skeleton h-16 w-full" />
                  <div className="skeleton h-16 w-full" />
                </div>
              ) : (
                <div className="space-y-2">
                  {[
                    ["Domain", t("firewall.domain"), firewall?.domain],
                    ["Private", t("firewall.private"), firewall?.private],
                    ["Public", t("firewall.public"), firewall?.public],
                  ].map(([profile, label, enabled]) => (
                    <div
                      key={profile as string}
                      className="flex items-center justify-between rounded-[9px] border border-[var(--border)] bg-[var(--bg-elevated)] px-3 py-3"
                    >
                      <div className="flex items-center gap-2.5">
                        <div
                          className={cn(
                            "grid h-8 w-8 place-items-center rounded-[8px]",
                            enabled
                              ? "bg-[var(--success-soft)] text-[var(--success)]"
                              : "bg-[var(--danger-soft)] text-[var(--danger)]",
                          )}
                        >
                          {enabled ? (
                            <ShieldCheck size={16} />
                          ) : (
                            <ShieldOff size={16} />
                          )}
                        </div>
                        <div>
                          <div className="text-[11.5px] font-semibold text-[var(--text)]">
                            {label as string}
                          </div>
                          <div className="text-[9.5px] text-[var(--muted)]">
                            {enabled ? t("common.enabled") : t("common.disabled")}
                          </div>
                        </div>
                      </div>
                      <Toggle
                        label={label as string}
                        checked={Boolean(enabled)}
                        disabled={firewallBusy}
                        onChange={(value) =>
                          void setProfile(profile as string, value)
                        }
                      />
                    </div>
                  ))}
                  <div className="grid grid-cols-2 gap-2 pt-1">
                    <Button
                      size="sm"
                      variant="danger"
                      icon={<RotateCcw size={12} />}
                      loading={busy === "fw-reset"}
                      disabled={firewallBusy}
                      onClick={() => void resetFirewall()}
                    >
                      {t("firewall.reset")}
                    </Button>
                    <Button
                      size="sm"
                      variant="secondary"
                      icon={<ShieldAlert size={12} />}
                      onClick={() => void loadFirewall()}
                    >
                      {t("common.refresh")}
                    </Button>
                  </div>
                </div>
              )}
            </div>
          </Card>

          <Card className="col-span-7">
            <CardHeader
              title={t("firewall.addRule")}
              description={t("firewall.rulesDesc")}
              icon={<Plus size={14} />}
              action={<Badge tone="warning">{t("common.adminRequired")}</Badge>}
            />
            <div className="p-4">
              <div className="grid grid-cols-2 gap-3">
                <div className="col-span-2">
                  <label className="field-label">{t("firewall.ruleName")}</label>
                  <input
                    className="input"
                    value={ruleForm.name}
                    maxLength={80}
                    placeholder="My Game Server"
                    onChange={(event) =>
                      setRuleForm((previous) => ({
                        ...previous,
                        name: event.target.value,
                      }))
                    }
                  />
                </div>
                <div>
                  <label className="field-label">{t("firewall.direction")}</label>
                  <select
                    className="input"
                    value={ruleForm.direction}
                    onChange={(event) =>
                      setRuleForm((previous) => ({
                        ...previous,
                        direction: event.target.value as "in" | "out",
                      }))
                    }
                  >
                    <option value="in">{t("firewall.inbound")}</option>
                    <option value="out">{t("firewall.outbound")}</option>
                  </select>
                </div>
                <div>
                  <label className="field-label">{t("firewall.action")}</label>
                  <select
                    className="input"
                    value={ruleForm.action}
                    onChange={(event) =>
                      setRuleForm((previous) => ({
                        ...previous,
                        action: event.target.value as "allow" | "block",
                      }))
                    }
                  >
                    <option value="allow">{t("firewall.allow")}</option>
                    <option value="block">{t("firewall.block")}</option>
                  </select>
                </div>
                <div>
                  <label className="field-label">{t("firewall.protocol")}</label>
                  <select
                    className="input"
                    value={ruleForm.protocol}
                    onChange={(event) =>
                      setRuleForm((previous) => ({
                        ...previous,
                        protocol: event.target.value as "tcp" | "udp",
                      }))
                    }
                  >
                    <option value="tcp">TCP</option>
                    <option value="udp">UDP</option>
                  </select>
                </div>
                <div>
                  <label className="field-label">{t("firewall.port")}</label>
                  <input
                    className="input numeric"
                    value={ruleForm.port}
                    placeholder="27015"
                    onChange={(event) =>
                      setRuleForm((previous) => ({
                        ...previous,
                        port: event.target.value,
                      }))
                    }
                  />
                </div>
              </div>
              <Button
                variant="primary"
                className="mt-3 w-full"
                icon={<Plus size={14} />}
                loading={busy === "rule-add"}
                disabled={firewallBusy}
                onClick={() => void addRule()}
              >
                {t("firewall.addRule")}
              </Button>
              <div className="mt-3 flex items-start gap-2 text-[10px] leading-[1.5] text-[var(--faint)]">
                <AlertTriangle size={12} className="mt-0.5 flex-none" />
                {t("firewall.ruleImpact")}
              </div>
            </div>
          </Card>

          <Card className="col-span-12">
            <CardHeader
              title={t("firewall.rules")}
              description={t("firewall.rulesDesc")}
              icon={<Users size={14} />}
              action={<Badge tone="neutral">{rules.length}</Badge>}
            />
            <div className="p-3">
              {rules.length === 0 ? (
                <EmptyState
                  icon={<Shield size={17} />}
                  title={t("firewall.noRules")}
                />
              ) : (
                <div className="table-shell">
                  <table>
                    <thead>
                      <tr>
                        <th>{t("firewall.ruleName")}</th>
                        <th>{t("firewall.direction")}</th>
                        <th>{t("firewall.action")}</th>
                        <th>{t("firewall.protocol")}</th>
                        <th>{t("firewall.port")}</th>
                        <th>{t("firewall.profile")}</th>
                        <th className="w-12" />
                      </tr>
                    </thead>
                    <tbody>
                      {rules.map((rule) => (
                        <tr key={rule.name}>
                          <td className="!text-[var(--text)]">{rule.name}</td>
                          <td>
                            {rule.direction === "Inbound"
                              ? t("firewall.inbound")
                              : t("firewall.outbound")}
                          </td>
                          <td>
                            <Badge
                              tone={
                                rule.action === "Allow" ? "success" : "danger"
                              }
                            >
                              {rule.action === "Allow"
                                ? t("firewall.allow")
                                : t("firewall.block")}
                            </Badge>
                          </td>
                          <td className="uppercase">{rule.protocol}</td>
                          <td className="numeric">{rule.local_port || "—"}</td>
                          <td>{rule.profile}</td>
                          <td>
                            <button
                              type="button"
                              className="grid h-7 w-7 place-items-center rounded-[6px] text-[var(--muted)] hover:bg-[var(--danger-soft)] hover:text-[var(--danger)]"
                              onClick={() => void removeRule(rule.name)}
                              aria-label={t("firewall.remove")}
                              disabled={firewallBusy}
                            >
                              <Trash2 size={13} />
                            </button>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </div>
          </Card>
        </div>
      ) : (
        <div className="grid grid-cols-12 gap-4">
          <Card className="col-span-7">
            <CardHeader
              title={t("defender.status")}
              description={t("defender.tamperNotice")}
              icon={<Shield size={14} />}
              action={
                <Badge
                  tone={defender?.realtime ? "success" : "danger"}
                >
                  {defender?.realtime
                    ? t("common.enabled")
                    : t("common.disabled")}
                </Badge>
              }
            />
            <div className="p-3">
              {loadingDefender ? (
                <div className="space-y-2">
                  <div className="skeleton h-16 w-full" />
                  <div className="skeleton h-16 w-full" />
                  <div className="skeleton h-16 w-full" />
                </div>
              ) : defender ? (
                <>
                  <div className="space-y-2">
                    <DefenderRow
                      icon={<ShieldCheck size={16} />}
                      title={t("defender.realtime")}
                      description={t("defender.impact")}
                      enabled={defender.realtime}
                      busy={defenderConfigBusy}
                      onChange={(value) =>
                        void setDefenderFeature("realtime", value)
                      }
                    />
                    <DefenderRow
                      icon={<Cloud size={16} />}
                      title={t("defender.cloud")}
                      description={t("defender.impact")}
                      enabled={defender.cloud}
                      busy={defenderConfigBusy}
                      onChange={(value) =>
                        void setDefenderFeature("cloud", value)
                      }
                    />
                    <DefenderRow
                      icon={<Activity size={16} />}
                      title={t("defender.samples")}
                      description={t("defender.impact")}
                      enabled={defender.sample_submission}
                      busy={defenderConfigBusy}
                      onChange={(value) =>
                        void setDefenderFeature("samples", value)
                      }
                    />
                  </div>
                  <div className="mt-3 grid grid-cols-3 gap-2">
                    <DefenderStat
                      label={t("defender.antivirus")}
                      value={
                        defender.antivirus_enabled
                          ? t("common.enabled")
                          : t("common.disabled")
                      }
                    />
                    <DefenderStat
                      label={t("defender.tamper")}
                      value={
                        defender.tamper_protection === null
                          ? t("common.unknown")
                          : defender.tamper_protection
                            ? t("common.on")
                            : t("common.off")
                      }
                    />
                    <DefenderStat
                      label={t("defender.signatures")}
                      value={defender.signature_version || "—"}
                    />
                  </div>
                  <div className="mt-2 rounded-[8px] border border-[var(--border)] bg-[var(--bg-elevated)] px-3 py-2 text-[10px] text-[var(--muted)]">
                    {t("defender.lastScan")}:{" "}
                    <span className="text-[var(--text-soft)]">
                      {defender.last_scan || t("common.unknown")}
                    </span>
                  </div>
                  <InlineNotice
                    tone="warning"
                    icon={<AlertTriangle size={13} />}
                  >
                    {t("defender.tamperNotice")}
                  </InlineNotice>
                </>
              ) : (
                <EmptyState
                  icon={<ShieldAlert size={17} />}
                  title={t("common.notAvailable")}
                />
              )}
            </div>
          </Card>

          <div className="col-span-5 space-y-4">
            <Card>
              <CardHeader
                title={t("defender.quickScan")}
                description={t("defender.scanWarning")}
                icon={<ScanLine size={14} />}
              />
              <div className="space-y-2 p-3">
                <Button
                  variant="primary"
                  className="w-full"
                  icon={<ScanLine size={14} />}
                  loading={busy === "scan-quick"}
                  disabled={defenderScanBusy}
                  onClick={() => void scan("quick")}
                >
                  {t("defender.quickScan")}
                </Button>
                <Button
                  variant="secondary"
                  className="w-full"
                  icon={<ScanLine size={14} />}
                  loading={busy === "scan-full"}
                  disabled={defenderScanBusy}
                  onClick={() => void scan("full")}
                >
                  {t("defender.fullScan")}
                </Button>
                <Button
                  variant="ghost"
                  className="w-full"
                  icon={<ChevronRight size={14} />}
                  onClick={() => void api.openWindowsSecurity()}
                >
                  {t("defender.openSecurity")}
                </Button>
              </div>
            </Card>

            <Card>
              <CardHeader
                title={t("defender.resetSettings")}
                icon={<RefreshCcw size={14} />}
              />
              <div className="p-3">
                <Button
                  variant="secondary"
                  className="w-full"
                  icon={<RefreshCcw size={14} />}
                  loading={busy === "def-reset"}
                  disabled={defenderConfigBusy}
                  onClick={() => void resetDefender()}
                >
                  {t("common.restore")}
                </Button>
                <div className="mt-3 flex items-start gap-2 text-[10px] leading-[1.5] text-[var(--faint)]">
                  <Lock size={12} className="mt-0.5 flex-none" />
                  {t("defender.tamperNotice")}
                </div>
              </div>
            </Card>

            <Card className="p-3.5">
              <div className="flex items-start gap-2">
                <div
                  className={cn(
                    "mt-0.5 grid h-7 w-7 flex-none place-items-center rounded-[7px]",
                    isAdmin
                      ? "bg-[var(--success-soft)] text-[var(--success)]"
                      : "bg-[var(--warning-soft)] text-[var(--warning)]",
                  )}
                >
                  {isAdmin ? <Check size={14} /> : <ShieldAlert size={14} />}
                </div>
                <div>
                  <div className="text-[11px] font-semibold text-[var(--text)]">
                    {isAdmin ? t("common.admin") : t("common.standardUser")}
                  </div>
                  <div className="mt-0.5 text-[10px] leading-[1.5] text-[var(--muted)]">
                    {isAdmin
                      ? t("settings.privilegesDesc")
                      : t("common.adminRequiredText")}
                  </div>
                </div>
              </div>
            </Card>
          </div>
        </div>
      )}
    </div>
  );
}

function DefenderRow({
  icon,
  title,
  description,
  enabled,
  busy,
  onChange,
}: {
  icon: ReactNode;
  title: string;
  description: string;
  enabled: boolean;
  busy: boolean;
  onChange: (value: boolean) => void;
}) {
  return (
    <div className="flex items-center justify-between rounded-[9px] border border-[var(--border)] bg-[var(--bg-elevated)] px-3 py-3">
      <div className="flex min-w-0 items-center gap-2.5">
        <div
          className={cn(
            "grid h-8 w-8 flex-none place-items-center rounded-[8px]",
            enabled
              ? "bg-[var(--success-soft)] text-[var(--success)]"
              : "bg-[var(--danger-soft)] text-[var(--danger)]",
          )}
        >
          {icon}
        </div>
        <div className="min-w-0">
          <div className="text-[11.5px] font-semibold text-[var(--text)]">
            {title}
          </div>
          <div className="line-clamp-1 text-[9.5px] text-[var(--muted)]">
            {description}
          </div>
        </div>
      </div>
      <Toggle
        label={title}
        checked={enabled}
        disabled={busy}
        onChange={onChange}
      />
    </div>
  );
}

function DefenderStat({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-[8px] border border-[var(--border)] bg-[var(--bg-elevated)] px-2.5 py-2">
      <div className="text-[9px] text-[var(--faint)]">{label}</div>
      <div className="mt-0.5 truncate text-[10.5px] font-semibold text-[var(--text-soft)]">
        {value}
      </div>
    </div>
  );
}
