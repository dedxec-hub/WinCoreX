import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import {
  Activity,
  ArrowDownRight,
  CheckCircle2,
  Gauge,
  Info,
  MemoryStick,
  RotateCcw,
  Sparkles,
} from "lucide-react";
import { api, normalizeError } from "../lib/api";
import { useApp } from "../lib/app-context";
import { useI18n } from "../lib/i18n";
import type { MemoryInfo } from "../lib/types";
import { cn, formatBytes, percentage } from "../lib/utils";
import { useConfirm } from "../components/ConfirmProvider";
import { useToast } from "../components/ToastProvider";
import { Badge } from "../components/Badges";
import { GaugeRing, UsageChart } from "../components/charts";
import {
  Button,
  Card,
  CardHeader,
  InlineNotice,
  PageHeader,
  Progress,
} from "../components/ui";

export function MemoryPage() {
  const { t, language } = useI18n();
  const { snapshot, metrics, refreshSnapshot } = useApp();
  const { confirm } = useConfirm();
  const toast = useToast();
  const [info, setInfo] = useState<MemoryInfo | null>(null);
  const [cleaning, setCleaning] = useState(false);
  const [before, setBefore] = useState<MemoryInfo | null>(null);
  const [after, setAfter] = useState<MemoryInfo | null>(null);

  useEffect(() => {
    let active = true;
    const load = async () => {
      try {
        const value = await api.memoryInfo();
        if (active) setInfo(value);
      } catch {
        // Snapshot data remains available if extended counters fail.
      }
    };
    void load();
    const interval = window.setInterval(() => void load(), 5000);
    return () => {
      active = false;
      window.clearInterval(interval);
    };
  }, []);

  const used = info?.used ?? snapshot?.ram_used ?? 0;
  const total = info?.total ?? snapshot?.ram_total ?? 0;
  const free = info?.free ?? snapshot?.ram_free ?? 0;
  const usedPercent = percentage(used, total);
  const recovered = before && after ? Math.max(0, before.used - after.used) : 0;

  const clean = async () => {
    const result = await confirm({
      title: t("memory.cleanTitle"),
      description: t("memory.cleanDesc"),
      impact: t("memory.note"),
      risk: "safe",
      backupSupported: false,
      confirmLabel: t("memory.clean"),
    });
    if (!result.confirmed) return;
    setCleaning(true);
    try {
      const current = await api.memoryInfo();
      setBefore(current);
      const next = await api.cleanMemory();
      setAfter(next);
      setInfo(next);
      toast.success(
        t("memory.cleanTitle"),
        `${t("memory.recovered")}: ${formatBytes(Math.max(0, current.used - next.used))}`,
      );
      await refreshSnapshot();
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setCleaning(false);
    }
  };

  return (
    <div className="reveal mx-auto w-full max-w-[1420px]">
      <PageHeader
        eyebrow={t("nav.memory")}
        title={t("memory.title")}
        description={t("memory.subtitle")}
        action={
          <Button
            variant="primary"
            icon={<Sparkles size={14} />}
            loading={cleaning}
            onClick={() => void clean()}
          >
            {t("memory.clean")}
          </Button>
        }
      />

      <div className="grid grid-cols-12 gap-4">
        <Card className="col-span-4 p-4">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              <div className="grid h-8 w-8 place-items-center rounded-[8px] border border-[var(--border)] bg-[var(--panel-2)] text-[var(--accent)]">
                <MemoryStick size={15} />
              </div>
              <div>
                <div className="text-[12px] font-semibold">
                  {t("memory.used")}
                </div>
                <div className="text-[9.5px] text-[var(--faint)]">
                  {formatBytes(used)} / {formatBytes(total)}
                </div>
              </div>
            </div>
            <Badge tone={usedPercent > 85 ? "warning" : "accent"}>
              {Math.round(usedPercent)}%
            </Badge>
          </div>
          <div className="mt-5 flex justify-center">
            <GaugeRing
              value={usedPercent}
              label={t("memory.usage")}
              sublabel={`${formatBytes(free)} ${t("memory.free").toLowerCase()}`}
              size={132}
              tone={
                usedPercent > 90
                  ? "danger"
                  : usedPercent > 78
                    ? "warning"
                    : "accent"
              }
            />
          </div>
          <Progress
            value={usedPercent}
            className="mt-3"
            tone={
              usedPercent > 90
                ? "danger"
                : usedPercent > 78
                  ? "warning"
                  : "accent"
            }
          />
        </Card>

        <Card className="col-span-8">
          <CardHeader
            title={t("memory.liveGraph")}
            description={t("memory.subtitle")}
            icon={<Activity size={14} />}
            action={
              <div className="flex items-center gap-2 text-[10px] text-[var(--muted)]">
                <span className="status-dot pulse-soft" />
                {t("dashboard.live")}
              </div>
            }
          />
          <div className="px-4 pb-3 pt-3">
            <UsageChart data={metrics} height={205} />
          </div>
        </Card>

        <div className="col-span-12 grid grid-cols-4 gap-4">
          <StatCard
            label={t("memory.total")}
            value={formatBytes(total)}
            sub={`${info?.commit_total ? formatBytes(info.commit_total) : "—"} ${t("memory.commit").toLowerCase()}`}
            icon={<MemoryStick size={14} />}
          />
          <StatCard
            label={t("memory.free")}
            value={formatBytes(free)}
            sub={`${Math.round(100 - usedPercent)}% ${t("dashboard.free").toLowerCase()}`}
            icon={<ArrowDownRight size={14} />}
            accent
          />
          <StatCard
            label={t("memory.cached")}
            value={formatBytes(info?.cached ?? 0)}
            sub={t("memory.note")}
            icon={<Gauge size={14} />}
          />
          <StatCard
            label={t("memory.commit")}
            value={formatBytes(info?.commit_used ?? 0)}
            sub={
              info?.commit_total
                ? `/ ${formatBytes(info.commit_total)}`
                : "—"
            }
            icon={<Activity size={14} />}
          />
        </div>

        <Card className="col-span-7">
          <CardHeader
            title={t("memory.cleanTitle")}
            description={t("memory.cleanDesc")}
            icon={<Sparkles size={14} />}
            action={<Badge tone="success">{t("risk.safe")}</Badge>}
          />
          <div className="p-4">
            <div className="grid grid-cols-[1fr_auto_1fr] items-center gap-4">
              <div className="rounded-[9px] border border-[var(--border)] bg-[var(--bg-elevated)] p-3 text-center">
                <div className="text-[9.5px] font-medium text-[var(--faint)]">
                  {t("memory.before")}
                </div>
                <div className="numeric mt-1 text-[17px] font-semibold text-[var(--text)]">
                  {before ? formatBytes(before.used) : "—"}
                </div>
                <div className="mt-0.5 text-[9px] text-[var(--faint)]">
                  {before ? `${t("memory.free")}: ${formatBytes(before.free)}` : t("memory.noClean")}
                </div>
              </div>
              <div className="grid h-8 w-8 place-items-center rounded-full border border-[var(--border)] bg-[var(--panel-2)] text-[var(--accent)]">
                <ArrowDownRight size={15} />
              </div>
              <div className="rounded-[9px] border border-[var(--accent-border)] bg-[var(--accent-soft)] p-3 text-center">
                <div className="text-[9.5px] font-medium text-[var(--accent)]">
                  {t("memory.after")}
                </div>
                <div className="numeric mt-1 text-[17px] font-semibold text-[var(--text)]">
                  {after ? formatBytes(after.used) : "—"}
                </div>
                <div className="mt-0.5 text-[9px] text-[var(--faint)]">
                  {after ? `${t("memory.free")}: ${formatBytes(after.free)}` : t("memory.noClean")}
                </div>
              </div>
            </div>
            {before && after && (
              <div className="mt-3 flex items-center justify-between rounded-[8px] border border-[var(--border)] bg-[var(--panel-2)] px-3 py-2">
                <span className="text-[10.5px] text-[var(--muted)]">
                  {t("memory.recovered")}
                </span>
                <span className="numeric text-[12px] font-semibold text-[var(--success)]">
                  {formatBytes(recovered)}
                </span>
              </div>
            )}
            <Button
              variant="primary"
              className="mt-3 w-full"
              icon={<Sparkles size={14} />}
              loading={cleaning}
              onClick={() => void clean()}
            >
              {t("memory.clean")}
            </Button>
            <div className="mt-3 flex items-start gap-2 text-[10px] leading-[1.5] text-[var(--faint)]">
              <Info size={12} className="mt-0.5 flex-none" />
              {t("memory.note")}
            </div>
          </div>
        </Card>

        <Card className="col-span-5">
          <CardHeader
            title={t("memory.cleanTitle")}
            icon={<CheckCircle2 size={14} />}
          />
          <div className="space-y-2 p-4">
            {[
              t("memory.cleanDesc"),
              t("memory.note"),
              t("confirm.backupHint"),
            ].map((text, index) => (
              <div
                key={index}
                className="flex items-start gap-2 rounded-[8px] border border-[var(--border)] bg-[var(--bg-elevated)] px-3 py-2.5 text-[10.5px] leading-[1.5] text-[var(--muted)]"
              >
                <CheckCircle2
                  size={13}
                  className="mt-0.5 flex-none text-[var(--success)]"
                />
                {text}
              </div>
            ))}
            <InlineNotice tone="info" icon={<RotateCcw size={13} />}>
              {t("memory.subtitle")}
            </InlineNotice>
          </div>
        </Card>
      </div>
    </div>
  );
}

function StatCard({
  label,
  value,
  sub,
  icon,
  accent,
}: {
  label: string;
  value: string;
  sub?: string;
  icon: ReactNode;
  accent?: boolean;
}) {
  return (
    <Card className="p-3.5">
      <div className="flex items-center justify-between">
        <span className="text-[10.5px] font-medium text-[var(--muted)]">
          {label}
        </span>
        <span
          className={cn(
            "grid h-6 w-6 place-items-center rounded-[6px] border border-[var(--border)] bg-[var(--panel-2)]",
            accent ? "text-[var(--accent)]" : "text-[var(--muted)]",
          )}
        >
          {icon}
        </span>
      </div>
      <div className="numeric mt-1.5 text-[18px] font-semibold text-[var(--text)]">
        {value}
      </div>
      {sub && (
        <div className="mt-0.5 line-clamp-2 text-[9.5px] leading-[1.4] text-[var(--faint)]">
          {sub}
        </div>
      )}
    </Card>
  );
}
