import { useCallback, useEffect, useMemo, useState } from "react";
import { AlertTriangle, ArrowDownWideNarrow, ArrowUpNarrowWide, RefreshCw, X } from "lucide-react";
import { Button } from "../components/ui";
import { api } from "../lib/api";
import { useToast } from "../components/ToastProvider";
import { useConfirm } from "../components/ConfirmProvider";
import { useI18n } from "../lib/i18n";
import { type PageId } from "../components/Sidebar";
import type { ProcessInfo } from "../lib/types";

export interface ProcessesPageProps {
  onNavigate: (page: PageId) => void;
}

const POLL_INTERVAL_MS = 5000;

/**
 * The backend serialises `ProcessInfo` as snake_case. Older payloads used
 * camelCase for the memory fields, so both spellings are accepted here to keep
 * the list rendering no matter which build is installed.
 */
type RawProcess = Partial<ProcessInfo> & {
  memoryMb?: number;
  memoryPercent?: number;
  MemoryMB?: number;
  MemoryPercent?: number;
};

function toNumber(value: unknown): number {
  const parsed = typeof value === "number" ? value : Number(value);
  return Number.isFinite(parsed) ? parsed : 0;
}

function normalize(rows: RawProcess[]): ProcessInfo[] {
  return rows
    .map((row) => ({
      pid: toNumber(row.pid),
      name: typeof row.name === "string" ? row.name : "",
      memory_mb: toNumber(row.memory_mb ?? row.memoryMb ?? row.MemoryMB),
      memory_percent: toNumber(row.memory_percent ?? row.memoryPercent ?? row.MemoryPercent),
    }))
    .filter((row) => row.pid > 0 && row.name.trim().length > 0);
}

export function ProcessesPage({ onNavigate: _onNavigate }: ProcessesPageProps) {
  const { t } = useI18n();
  const { success, error: toastError } = useToast();
  const { confirm } = useConfirm();
  const [processes, setProcesses] = useState<ProcessInfo[]>([]);
  const [isLoading, setIsLoading] = useState(true);
  const [busyPid, setBusyPid] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [descending, setDescending] = useState(true);

  const loadProcesses = useCallback(
    async (showSpinner = true) => {
      if (showSpinner) setIsLoading(true);
      try {
        const data = await api.listRunningProcesses();
        setProcesses(normalize((data ?? []) as RawProcess[]));
        setError(null);
      } catch (err) {
        const message = (err as { message?: string })?.message ?? String(err);
        setError(message);
        toastError(t("processes.title"), message);
      } finally {
        setIsLoading(false);
      }
    },
    [t, toastError],
  );

  useEffect(() => {
    void loadProcesses();
    const timer = setInterval(() => void loadProcesses(false), POLL_INTERVAL_MS);
    return () => clearInterval(timer);
  }, [loadProcesses]);

  const endProcess = useCallback(
    async (process: ProcessInfo) => {
      const confirmation = await confirm({
        title: t("processes.title"),
        description: `${process.name} (PID ${process.pid})\n${t("processes.kill_confirm")}`,
        risk: "attention",
        confirmLabel: t("processes.end_task"),
      });
      if (!confirmation.confirmed) return;
      setBusyPid(process.pid);
      try {
        await api.killProcess(process.pid);
        success(
          t("processes.killed"),
          `${t("processes.process")} ${process.name} ${t("processes.ended")}`,
        );
        await loadProcesses(false);
      } catch (err) {
        const message = (err as { message?: string })?.message ?? String(err);
        setError(message);
        toastError(t("common.error"), message);
      } finally {
        setBusyPid(null);
      }
    },
    [t, confirm, success, toastError, loadProcesses],
  );

  const sorted = useMemo(() => {
    const copy = [...processes];
    copy.sort((left, right) =>
      descending ? right.memory_mb - left.memory_mb : left.memory_mb - right.memory_mb,
    );
    return copy;
  }, [processes, descending]);

  const totalMemory = useMemo(
    () => processes.reduce((sum, process) => sum + process.memory_mb, 0),
    [processes],
  );

  return (
    <div className="space-y-3">
      <div className="flex items-start justify-between gap-2">
        <div className="min-w-0">
          <h2 className="text-[13px] font-semibold text-[var(--text)]">{t("processes.title")}</h2>
          <p className="mt-0.5 text-[10px] leading-snug text-[var(--text-soft)]">
            {t("processes.subtitle")}
          </p>
        </div>
        <div className="flex shrink-0 items-center gap-1">
          <Button
            size="sm"
            variant="ghost"
            onClick={() => setDescending((value) => !value)}
            aria-label={descending ? t("processes.sort_asc") : t("processes.sort_desc")}
            title={descending ? t("processes.sort_asc") : t("processes.sort_desc")}
          >
            {descending ? <ArrowDownWideNarrow size={12} /> : <ArrowUpNarrowWide size={12} />}
          </Button>
          <Button size="sm" variant="ghost" onClick={() => void loadProcesses()} disabled={isLoading}>
            <RefreshCw size={12} className={isLoading ? "animate-spin" : ""} />
          </Button>
        </div>
      </div>

      {error && (
        <div className="rounded-lg border border-[var(--border-strong)] bg-[var(--danger-soft)] p-2">
          <div className="flex items-start gap-2">
            <AlertTriangle size={12} className="mt-0.5 shrink-0 text-[var(--danger)]" />
            <p className="text-[11px] leading-tight text-[var(--text-soft)]">{error}</p>
          </div>
        </div>
      )}

      {isLoading && processes.length === 0 ? (
        <div className="flex items-center justify-center gap-2 py-6 text-[11px] text-[var(--text-soft)]">
          <RefreshCw size={14} className="animate-spin" />
          {t("common.loading")}
        </div>
      ) : sorted.length === 0 ? (
        <div className="rounded-xl border border-[var(--border)] bg-[var(--panel)] p-4 text-center text-[11px] text-[var(--text-soft)]">
          {t("processes.no_processes")}
        </div>
      ) : (
        <>
          <div className="space-y-1.5">
            {sorted.map((process) => {
              const percent = process.memory_percent > 0 ? process.memory_percent : null;
              return (
                <div
                  key={process.pid}
                  className="flex items-center gap-2 rounded-xl border border-[var(--border)] bg-[var(--panel)] px-2.5 py-2"
                >
                  <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg border border-[var(--border-strong)] bg-[var(--panel-2)] text-[10px] font-bold text-[var(--accent)]">
                    {process.name.replace(/[^A-Za-z0-9]/g, "").slice(0, 2).toUpperCase() || "AP"}
                  </span>
                  <div className="min-w-0 flex-1">
                    <div className="truncate text-[11px] font-semibold text-[var(--text)]">
                      {process.name}
                    </div>
                    <div className="text-[9px] text-[var(--text-soft)]">
                      PID {process.pid}
                      {percent !== null ? ` · ${percent.toFixed(1)}%` : ""}
                    </div>
                  </div>
                  <span className="shrink-0 rounded-md bg-[var(--panel-2)] px-1.5 py-0.5 text-[10px] font-semibold text-[var(--text)]">
                    {process.memory_mb >= 1024
                      ? `${(process.memory_mb / 1024).toFixed(1)} GB`
                      : `${process.memory_mb.toFixed(0)} MB`}
                  </span>
                  <Button
                    size="sm"
                    variant="danger"
                    onClick={() => void endProcess(process)}
                    disabled={busyPid !== null}
                    className="shrink-0"
                  >
                    {busyPid === process.pid ? (
                      <RefreshCw size={10} className="animate-spin" />
                    ) : (
                      <>
                        <X size={10} /> {t("processes.end_task")}
                      </>
                    )}
                  </Button>
                </div>
              );
            })}
          </div>

          <div className="flex items-center justify-between rounded-lg border border-[var(--border)] bg-[var(--panel-2)] px-2.5 py-1.5 text-[10px] text-[var(--text-soft)]">
            <span>
              {t("processes.shown")} {sorted.length} {t("processes.of")} {processes.length}
            </span>
            <span>
              {t("processes.total")}:{" "}
              {totalMemory >= 1024
                ? `${(totalMemory / 1024).toFixed(1)} GB`
                : `${totalMemory.toFixed(0)} MB`}
            </span>
          </div>
        </>
      )}
    </div>
  );
}
