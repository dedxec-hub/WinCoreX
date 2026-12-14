import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import {
  AlertTriangle,
  Check,
  Download,
  ExternalLink,
  Package,
  RefreshCcw,
  ShieldAlert,
  ShieldCheck,
  Sparkles,
  Terminal,
  Wrench,
} from "lucide-react";
import { api, normalizeError } from "../lib/api";
import { useApp } from "../lib/app-context";
import { useI18n } from "../lib/i18n";
import type { WingetUpdate, WingetUpdates } from "../lib/types";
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
} from "../components/ui";
import { cn, formatDate } from "../lib/utils";

export function AppsPage() {
  const { t, language } = useI18n();
  const { snapshot } = useApp();
  const { confirm } = useConfirm();
  const toast = useToast();
  const [updates, setUpdates] = useState<WingetUpdates | null>(null);
  const [selected, setSelected] = useState<string[]>([]);
  const [checking, setChecking] = useState(false);
  const [upgrading, setUpgrading] = useState(false);
  const [toolBusy, setToolBusy] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    api
      .wingetUpdates()
      .then((result) => {
        if (!active) return;
        setUpdates(result);
        setSelected(result.updates.map((item) => item.id));
      })
      .catch(() => undefined);
    return () => {
      active = false;
    };
  }, []);

  const check = async () => {
    setChecking(true);
    try {
      const result = await api.wingetUpdates();
      setUpdates(result);
      setSelected(result.updates.map((item) => item.id));
      if (result.error) {
        toast.warning(t("common.warning"), result.error);
      } else if (result.updates.length === 0) {
        toast.info(t("apps.noUpdates"));
      } else {
        toast.success(
          t("apps.updatesFound", { count: result.updates.length }),
        );
      }
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setChecking(false);
    }
  };

  const upgrade = async (ids: string[]) => {
    if (ids.length === 0) return;
    const result = await confirm({
      title: t("apps.upgradeSelected"),
      description: t("apps.updatesFound", { count: ids.length }),
      impact: t("apps.updateImpact"),
      risk: "attention",
      backupSupported: false,
      requiresAdmin: true,
      confirmLabel: t("apps.upgradeSelected"),
    });
    if (!result.confirmed) return;
    setUpgrading(true);
    try {
      await api.wingetUpgrade(ids);
      toast.success(t("apps.upgradeSelected"), t("common.success"));
      const checked = await api.wingetUpdates();
      setUpdates(checked);
      setSelected(checked.updates.map((item) => item.id));
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setUpgrading(false);
    }
  };

  const launchExternal = async (id: "revo" | "winutil") => {
    const title = id === "revo" ? t("apps.revo") : t("apps.winutil");
    const description =
      id === "revo" ? t("apps.revoDesc") : t("apps.winutilDesc");
    const result = await confirm({
      title,
      description,
      impact: t("apps.externalImpact"),
      risk: "critical",
      backupSupported: false,
      requiresAdmin: false,
      acknowledgeLabel:
        id === "winutil"
          ? `${t("apps.externalWarning")} ${t("apps.consentExternal")}`
          : t("apps.consentExternal"),
      confirmLabel: t("apps.download"),
    });
    if (!result.confirmed) return;
    setToolBusy(id);
    try {
      await api.externalTool(id);
      toast.success(t("apps.launched"), title);
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setToolBusy(null);
    }
  };

  const toggle = (id: string) => {
    setSelected((previous) =>
      previous.includes(id)
        ? previous.filter((value) => value !== id)
        : [...previous, id],
    );
  };

  return (
    <div className="reveal mx-auto w-full max-w-[1420px]">
      <PageHeader
        eyebrow={t("nav.apps")}
        title={t("apps.title")}
        description={t("apps.subtitle")}
        action={
          <Badge tone="neutral">
            {t("apps.installedVersion")}: {snapshot?.app_version ?? "1.0.0"}
          </Badge>
        }
      />

      <div className="grid grid-cols-12 gap-4">
        <Card className="col-span-8">
          <CardHeader
            title={t("apps.updates")}
            description={t("apps.updatesDesc")}
            icon={<Package size={14} />}
            action={
              <Button
                size="sm"
                variant="secondary"
                icon={<RefreshCcw size={12} />}
                loading={checking}
                onClick={() => void check()}
              >
                {t("apps.checkUpdates")}
              </Button>
            }
          />
          <div className="p-3">
            {!updates && !checking ? (
              <EmptyState
                icon={<Package size={18} />}
                title={t("apps.checkUpdates")}
                description={t("apps.updatesDesc")}
                action={
                  <Button
                    size="sm"
                    variant="primary"
                    icon={<RefreshCcw size={12} />}
                    onClick={() => void check()}
                  >
                    {t("apps.checkUpdates")}
                  </Button>
                }
              />
            ) : checking ? (
              <div className="space-y-2 p-1">
                <div className="skeleton h-10 w-full" />
                <div className="skeleton h-10 w-full" />
                <div className="skeleton h-10 w-full" />
              </div>
            ) : updates?.error ? (
              <InlineNotice
                tone="warning"
                icon={<AlertTriangle size={14} />}
                title={t("error.prefix")}
              >
                {updates.error}
              </InlineNotice>
            ) : updates && updates.updates.length === 0 ? (
              <EmptyState
                icon={<ShieldCheck size={18} />}
                title={t("apps.noUpdates")}
                description={
                  updates.checked_at
                    ? `${t("dashboard.smartLast")}: ${formatDate(updates.checked_at, language)}`
                    : undefined
                }
              />
            ) : (
              <>
                <div className="mb-2 flex items-center justify-between">
                  <div className="flex items-center gap-2 text-[10.5px] text-[var(--muted)]">
                    <ShieldCheck size={12} className="text-[var(--success)]" />
                    {t("apps.updatesFound", {
                      count: updates?.updates.length ?? 0,
                    })}
                  </div>
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      className="text-[10px] text-[var(--accent)]"
                      onClick={() =>
                        setSelected(
                          updates?.updates.map((item) => item.id) ?? [],
                        )
                      }
                    >
                      {t("opt.selectAll")}
                    </button>
                    <Button
                      size="sm"
                      variant="primary"
                      icon={<Download size={12} />}
                      disabled={selected.length === 0}
                      loading={upgrading}
                      onClick={() => void upgrade(selected)}
                    >
                      {t("apps.upgradeSelected")}
                    </Button>
                  </div>
                </div>
                <div className="table-shell">
                  <table>
                    <thead>
                      <tr>
                        <th className="w-8" />
                        <th>{t("common.actions")}</th>
                        <th>{t("apps.current")}</th>
                        <th>{t("apps.available")}</th>
                        <th>{t("apps.source")}</th>
                      </tr>
                    </thead>
                    <tbody>
                      {updates?.updates.map((item: WingetUpdate) => {
                        const checked = selected.includes(item.id);
                        return (
                          <tr
                            key={item.id}
                            className="cursor-pointer"
                            onClick={() => toggle(item.id)}
                          >
                            <td>
                              <span
                                className={cn(
                                  "grid h-4 w-4 place-items-center rounded-[4px] border",
                                  checked
                                    ? "border-[var(--accent)] bg-[var(--accent)] text-[#041312]"
                                    : "border-[var(--border-strong)]",
                                )}
                              >
                                {checked && (
                                  <Check size={9} strokeWidth={3} />
                                )}
                              </span>
                            </td>
                            <td>
                              <div className="font-medium !text-[var(--text)]">
                                {item.name}
                              </div>
                              <div className="text-[9px] text-[var(--faint)]">
                                {item.id}
                              </div>
                            </td>
                            <td className="numeric">{item.current}</td>
                            <td className="numeric !font-semibold !text-[var(--accent)]">
                              {item.available}
                            </td>
                            <td>{item.source}</td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>
                <div className="mt-3 flex items-center justify-between">
                  <div className="text-[9.5px] text-[var(--faint)]">
                    {updates?.checked_at
                      ? `${t("dashboard.smartLast")}: ${formatDate(updates.checked_at, language)}`
                      : ""}
                  </div>
                  <Button
                    size="sm"
                    variant="ghost"
                    icon={<Download size={12} />}
                    loading={upgrading}
                    onClick={() =>
                      void upgrade(updates?.updates.map((item) => item.id) ?? [])
                    }
                  >
                    {t("apps.upgradeAll")}
                  </Button>
                </div>
              </>
            )}
          </div>
        </Card>

        <div className="col-span-4 space-y-4">
          <Card>
            <CardHeader
              title={t("apps.external")}
              description={t("apps.externalDesc")}
              icon={<Wrench size={14} />}
            />
            <div className="space-y-2 p-3">
              <ExternalTool
                title={t("apps.revo")}
                description={t("apps.revoDesc")}
                icon={<Wrench size={15} />}
                source="revouninstaller.com"
                loading={toolBusy === "revo"}
                onClick={() => void launchExternal("revo")}
              />
              <ExternalTool
                title={t("apps.winutil")}
                description={t("apps.winutilDesc")}
                icon={<Terminal size={15} />}
                source="github.com/ChrisTitusTech/winutil"
                loading={toolBusy === "winutil"}
                onClick={() => void launchExternal("winutil")}
              />
            </div>
          </Card>

          <Card className="p-3.5">
            <div className="flex items-start gap-2.5">
              <div className="grid h-8 w-8 flex-none place-items-center rounded-[8px] bg-[var(--warning-soft)] text-[var(--warning)]">
                <ShieldAlert size={15} />
              </div>
              <div>
                <div className="text-[11.5px] font-semibold text-[var(--text)]">
                  {t("apps.external")}
                </div>
                <div className="mt-1 text-[10px] leading-[1.55] text-[var(--muted)]">
                  {t("apps.externalWarning")}
                </div>
              </div>
            </div>
          </Card>

          <Card className="p-3.5">
            <div className="section-label mb-2">{t("apps.distribution")}</div>
            <div className="flex items-center justify-between text-[11px]">
              <span className="text-[var(--muted)]">
                {t("apps.installedVersion")}
              </span>
              <span className="numeric font-semibold">1.0.0</span>
            </div>
            <div className="mt-2 flex items-center justify-between text-[11px]">
              <span className="text-[var(--muted)]">{t("common.status")}</span>
              <span className="flex items-center gap-1.5 text-[var(--success)]">
                <Sparkles size={11} />
                {t("apps.installed")}
              </span>
            </div>
          </Card>
        </div>
      </div>
    </div>
  );
}

function ExternalTool({
  title,
  description,
  icon,
  source,
  loading,
  onClick,
}: {
  title: string;
  description: string;
  icon: ReactNode;
  source: string;
  loading: boolean;
  onClick: () => void;
}) {
  const { t } = useI18n();
  return (
    <div className="rounded-[9px] border border-[var(--border)] bg-[var(--bg-elevated)] p-3">
      <div className="flex items-start gap-2.5">
        <div className="grid h-8 w-8 flex-none place-items-center rounded-[8px] border border-[var(--border)] bg-[var(--panel)] text-[var(--accent)]">
          {icon}
        </div>
        <div className="min-w-0 flex-1">
          <div className="text-[11.5px] font-semibold text-[var(--text)]">
            {title}
          </div>
          <div className="mt-0.5 text-[10px] leading-[1.5] text-[var(--muted)]">
            {description}
          </div>
          <div className="mt-1.5 flex items-center gap-1 text-[9px] text-[var(--faint)]">
            <ExternalLink size={9} />
            {t("apps.officialSource")}: {source}
          </div>
        </div>
      </div>
      <Button
        size="sm"
        variant="secondary"
        className="mt-2.5 w-full"
        icon={<Download size={12} />}
        loading={loading}
        onClick={onClick}
      >
        {loading ? t("apps.downloading") : t("apps.download")}
      </Button>
    </div>
  );
}
