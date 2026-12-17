import { useCallback, useEffect, useState } from "react";
import { Activity, Cpu, HardDrive, ShieldAlert } from "lucide-react";
import { api } from "../lib/api";
import type { SystemSnapshot } from "../lib/types";
import { formatBytes } from "../lib/utils";
import { useI18n } from "../lib/i18n";
import { cn } from "../lib/utils";

interface StatCardProps {
  title: string;
  icon: React.ComponentType<{ size?: number; className?: string }>;
  value: string;
  sub: string;
  detail: string;
  percent: number;
  barColor: string;
}

function StatCard({
  title,
  icon: Icon,
  value,
  sub,
  detail,
  percent,
  barColor,
}: StatCardProps) {
  const clamped = Math.min(100, Math.max(0, percent));
  return (
    <div className="flex-1 min-w-0 flex flex-col gap-1.5 px-3 py-2.5 rounded-xl border border-[var(--border)] bg-[var(--panel-2)]">
      <div className="flex items-center gap-2">
        <div className="h-5 w-5 shrink-0 rounded bg-[var(--panel-3)] flex items-center justify-center text-[9px]">
          <Icon size={14} className="text-[var(--text-soft)]" />
        </div>
        <span className="text-[10px] font-semibold text-[var(--text-soft)] uppercase tracking-wider">
          {title}
        </span>
      </div>
      <div className="text-[12px] font-semibold text-[var(--text)] leading-none">
        {value}
      </div>
      <div className="text-[9px] text-[var(--text-soft)] leading-none">
        {sub} {detail}
      </div>
      <div className="h-1 mt-1 rounded-full bg-[var(--border-strong)] overflow-hidden">
        <div className={`h-full rounded-full transition-all duration-300 ${barColor}`} style={{ width: `${clamped}%` }} />
      </div>
    </div>
  );
}

function healthBarColor(score: number) {
  if (score >= 80) return "bg-[var(--success)]";
  if (score >= 60) return "bg-[var(--warning)]";
  return "bg-[var(--danger)]";
}

function healthStatusText(score: number, t: (key: string) => string) {
  if (score >= 85) return t("dashboard.healthy");
  if (score >= 60) return t("dashboard.attention");
  return t("dashboard.critical");
}

export function SystemDashboard() {
  const { t } = useI18n();
  const [snapshot, setSnapshot] = useState<SystemSnapshot | null>(null);
  const [isLoading, setIsLoading] = useState(true);

  const load = useCallback(async () => {
    try {
      const s = await api.snapshot();
      setSnapshot(s);
    } catch {
      // Dashboard is best-effort; never block the app.
    } finally {
      // Keep the last successful snapshot mounted during background refreshes.
      setIsLoading(false);
    }
  }, []);

  useEffect(() => {
    load();
    const timer = setInterval(load, 5000);
    return () => clearInterval(timer);
  }, [load]);

  if (isLoading || !snapshot) {
    return null;
  }

  const ramPercent = snapshot.ram_total > 0 ? (snapshot.ram_used / snapshot.ram_total) * 100 : 0;
  const fixedDisks = snapshot.disks.filter((d) => !d.removable);

  const healthScore = snapshot.health.score;
  const healthColor = healthBarColor(healthScore);
  const healthLabel = healthStatusText(healthScore, t);

  return (
    <div className="flex w-full items-center justify-between gap-3 px-4 py-3 border-b border-[var(--border)] bg-[var(--panel)] z-20">
      <StatCard
        title={t("dashboard.cpu")}
        icon={Cpu}
        value={`${Math.min(100, Math.max(0, snapshot.cpu_percent)).toFixed(0)}%`}
        sub={t("dashboard.used")}
        detail=""
        percent={snapshot.cpu_percent}
        barColor="bg-[var(--warning)]"
      />
      <StatCard
        title={t("dashboard.ram")}
        icon={Activity}
        value={formatBytes(snapshot.ram_used)}
        sub={t("dashboard.used")}
        detail={formatBytes(snapshot.ram_total)}
        percent={ramPercent}
        barColor="bg-[var(--accent)]"
      />

      {fixedDisks.map((disk, idx) => {
        const diskUsed = disk.total - disk.free;
        const diskPercent = disk.total > 0 ? (diskUsed / disk.total) * 100 : 0;
        return (
          <StatCard
            key={`disk-${idx}`}
            title={disk.name || t("dashboard.disk")}
            icon={HardDrive}
            value={formatBytes(diskUsed)}
            sub={t("dashboard.used")}
            detail={formatBytes(disk.total)}
            percent={diskPercent}
            barColor="bg-[var(--info)]"
          />
        );
      })}

      <StatCard
        title={t("dashboard.health")}
        icon={ShieldAlert}
        value={healthScore.toString()}
        sub={t("dashboard.status")}
        detail={healthLabel}
        percent={healthScore}
        barColor={healthColor}
      />
    </div>
  );
}
