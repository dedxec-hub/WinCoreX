import { useCallback, useEffect, useState } from "react";
import { HardDrive, Monitor, Power, Zap } from "lucide-react";
import { Button } from "../components/ui";
import { api } from "../lib/api";
import { formatBytes, percentage } from "../lib/utils";
import { useToast } from "../components/ToastProvider";
import { useI18n } from "../lib/i18n";

const TEMP_OPTION_IDS = ["temp", "windows_temp", "prefetch", "thumbnail", "dns_cache"];

export function HomePage() {
  const { t } = useI18n();
  const { success, error: toastError } = useToast();
  const [ram, setRam] = useState<{ used: number; total: number; percent: number } | null>(
    null,
  );
  const [tempSize, setTempSize] = useState(0);
  const [disk, setDisk] = useState<{ used: number; total: number; percent: number } | null>(
    null,
  );
  const [appCount, setAppCount] = useState(0);
  const [lastCheck, setLastCheck] = useState<string>("");
  const [healthy, setHealthy] = useState(false);
  const [boosting, setBoosting] = useState(false);

  const load = useCallback(async () => {
    try {
      const [memory, snapshot] = await Promise.all([api.memoryInfo(), api.snapshot()]);
      setRam({
        used: memory.used,
        total: memory.total,
        percent: percentage(memory.used, memory.total),
      });
      const c = snapshot.disks.find((d) => !d.removable && /^[Cc]:/.test(d.mount));
      if (c) {
        setDisk({ used: c.total - c.free, total: c.total, percent: percentage(c.total - c.free, c.total) });
      }
      setLastCheck(formatDateish(snapshot.uptime_secs));
      setHealthy(snapshot.health.score >= 80);
    } catch {
      // best-effort home metrics
    }
    try {
      const preview = await api.cleanupDryRun(TEMP_OPTION_IDS);
      setTempSize(preview.total_size);
    } catch {
      setTempSize(0);
    }
    try {
      const procs = await api.listRunningProcesses();
      setAppCount(procs.length);
    } catch {
      setAppCount(0);
    }
  }, []);

  useEffect(() => {
    load();
    const tmr = setInterval(load, 5000);
    return () => clearInterval(tmr);
  }, [load]);

  const formatDateish = (uptimeSecs: number) => {
    const d = new Date();
    d.setSeconds(d.getSeconds() - uptimeSecs);
    return d.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
  };

  const boost = useCallback(async () => {
    if (boosting) return;
    setBoosting(true);
    try {
      const before = (await api.memoryInfo()).used;
      // Silent native RAM trim + temporary file cleanup.
      await api.cleanMemory();
      await api.runCleanup(TEMP_OPTION_IDS, false, false);
      const after = (await api.memoryInfo()).used;
      const freedMb = Math.max(0, Math.round((before - after) / (1024 * 1024)));
      success(t("home.bilgisayar_hizlandirma"), t("home.freed_toast", { mb: freedMb }));
      load();
    } catch (err) {
      const apiErr = (err as { message?: string })?.message ?? String(err);
      toastError(t("common.error"), apiErr);
    } finally {
      setBoosting(false);
    }
  }, [boosting, success, toastError, t, load]);

  if (!ram) {
    return (
      <div className="flex h-full flex-col items-center justify-center gap-2 text-[var(--text-soft)]">
        <Zap size={24} className="animate-pulse" />
        <p className="text-[11px]">{t("common.loading")}</p>
      </div>
    );
  }

  return (
    <div className="space-y-3">
      {/* Boost card */}
      <section className="rounded-2xl border border-[var(--border)] bg-[var(--panel)] p-4 shadow-sm">
        <div className="mb-3">
          <h2 className="flex items-center gap-2 text-[13px] font-semibold text-[var(--text)]">
            <Monitor size={14} className="text-[var(--accent)]" />
            {t("home.bilgisayar_hizlandirma")}
          </h2>
          <p className="text-[10px] text-[var(--text-soft)] mt-0.5">
            Bellek ve geçici dosyalar tek tikla optimize edilir.
          </p>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-12 gap-3">
          <div className="md:col-span-7 space-y-2">
            <div className="flex items-baseline gap-2">
              <span className="text-[10px] text-[var(--text-soft)] uppercase tracking-wider">
                {t("home.ram_kullanimi")}
              </span>
              <span className="text-[22px] font-mono font-bold text-[var(--text)]">
                {ram.percent.toFixed(0)}%
              </span>
            </div>
            <div className="h-2 rounded-full bg-[var(--border-strong)] overflow-hidden border border-[var(--border)]">
              <div
                className="h-full bg-gradient-to-r from-[var(--accent)] to-[var(--primary)] transition-all duration-700 ease-out"
                style={{ width: `${Math.min(100, Math.max(0, ram.percent))}%` }}
              />
            </div>
            <div className="flex justify-between text-[10px] text-[var(--text-soft)] mt-0.5">
              <span>{formatBytes(ram.used)}</span>
              <span>{formatBytes(ram.total)}</span>
            </div>
          </div>
          <div className="md:col-span-5 space-y-2">
            <div className="flex items-baseline gap-2">
              <span className="text-[10px] text-[var(--text-soft)] uppercase tracking-wider">
                {t("home.gecici_dosya")}
              </span>
              <span className="text-[20px] font-mono font-bold text-[var(--text)]">
                {formatBytes(tempSize)}
              </span>
            </div>
            <div className="h-2 rounded-full bg-[var(--border-strong)] overflow-hidden border border-[var(--border)]">
              <div
                className="h-full bg-[var(--accent-soft)] transition-all duration-700 ease-out"
                style={{ width: "35%" }}
              />
            </div>
          </div>
        </div>

        <Button
          variant="primary"
          className="w-full mt-4"
          size="lg"
          disabled={boosting}
          loading={boosting}
          type="button"
          onClick={boost}
        >
          <Zap size={14} className="mr-2" />
          {t("home.hizlandir")}
        </Button>
      </section>

      {/* 2x2 quick menu */}
      <section className="grid grid-cols-2 gap-3">
        <QuickCard
          title={t("home.sistem_durumu")}
          subtitle={t("home.saglikli")}
          icon={<ShieldCheck />}
          count={healthy ? "100%" : "—"}
          onClick={() => {}}
        />
        <QuickCard
          title={t("home.acik_uygulamalar")}
          subtitle={`${appCount} ${t("home.uygulama_sayisi")}`}
          icon={<Monitor />}
          count={String(appCount)}
          onClick={() => {}}
        />
        <QuickCard
          title={t("home.derin_temizleme")}
          subtitle={
            disk ? `${formatBytes(disk.used)} / ${formatBytes(disk.total)}` : "—"
          }
          icon={<HardDrive />}
          count={disk ? `${disk.percent.toFixed(0)}%` : "—"}
          onClick={() => {}}
        />
        <QuickCard
          title={t("home.baslangic")}
          subtitle={t("home.son_kontrol")}
          icon={<Power />}
          count={lastCheck}
          onClick={() => {}}
        />
      </section>
    </div>
  );
}

function ShieldCheck() {
  return (
    <svg
      width="18"
      height="18"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z" />
    </svg>
  );
}

interface QuickCardProps {
  title: string;
  subtitle: string;
  icon: React.ReactElement;
  count: string;
  onClick: () => void;
}

function QuickCard({ title, subtitle, icon, count, onClick }: QuickCardProps) {
  return (
    <button
      onClick={onClick}
      className="flex flex-col gap-1.5 rounded-xl border border-[var(--border)] bg-[var(--panel-2)] p-3 hover:border-[var(--accent)]/50 hover:bg-[var(--panel-3)] active:scale-[0.98] transition-all duration-150"
      type="button"
      aria-label={title}
    >
      <div className="flex items-center justify-between">
        <div className="shrink-0 h-6 w-6 rounded bg-[var(--panel-3)] flex items-center justify-center text-[var(--accent)]">
          {icon}
        </div>
        <span className="shrink-0 text-[11px] font-mono font-bold text-[var(--text-soft)]">
          {count}
        </span>
      </div>
      <div className="mt-0.5 min-w-0">
        <div className="truncate text-[11px] font-semibold text-[var(--text)]">
          {title}
        </div>
        <div className="truncate text-[9px] text-[var(--text-soft)]">
          {subtitle}
        </div>
      </div>
    </button>
  );
}
