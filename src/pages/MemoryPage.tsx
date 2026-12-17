import { useCallback, useEffect, useState } from "react";
import { Activity, AlertTriangle, RefreshCw, Play } from "lucide-react";
import { Button } from "../components/ui";
import { api } from "../lib/api";
import type { MemoryInfo } from "../lib/types";
import { formatBytes } from "../lib/utils";
import { useToast } from "../components/ToastProvider";
import { useI18n } from "../lib/i18n";
import { type PageId } from "../components/Sidebar";

export interface MemoryPageProps {
  onNavigate: (page: PageId) => void;
}

const POLL_INTERVAL_MS = 4000;

export function MemoryPage({ onNavigate }: MemoryPageProps) {
  const { t } = useI18n();
  const { success, error: toastError } = useToast();
  const [memory, setMemory] = useState<MemoryInfo | null>(null);
  const [isChecking, setIsChecking] = useState(false);
  const [isCleaning, setIsCleaning] = useState(false);
  const [realtime, setRealtime] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadMemory = useCallback(async () => {
    setIsChecking(true);
    setError(null);
    try {
      const info = await api.memoryInfo();
      setMemory(info);
    } catch (err) {
      const apiErr = (err as { message?: string })?.message ?? String(err);
      setError(apiErr);
      toastError(t("common.loading"), apiErr);
    } finally {
      setIsChecking(false);
    }
  }, [toastError]);

  const cleanMemory = useCallback(async () => {
    if (isCleaning) return;
    setIsCleaning(true);
    setError(null);
    try {
      const before = memory?.used ?? 0;
      // `clean_memory` trims working sets natively and returns the fresh
      // snapshot, so a second round-trip is unnecessary.
      const after = await api.cleanMemory();
      setMemory(after);
      const freedMb = Math.max(0, Math.round((before - after.used) / (1024 * 1024)));
      success(t("memory.clean"), t("memory.freed_toast", { mb: freedMb }));
    } catch (err) {
      const apiErr = (err as { message?: string })?.message ?? String(err);
      setError(apiErr);
      toastError(t("memory.clean"), apiErr);
    } finally {
      setIsCleaning(false);
    }
  }, [memory, isCleaning, success, toastError, t]);

  useEffect(() => {
    loadMemory();
    if (!realtime) return;
    const timer = setInterval(loadMemory, POLL_INTERVAL_MS);
    return () => clearInterval(timer);
  }, [loadMemory, realtime]);

  if (!memory) {
    return (
      <div className="flex flex-col items-center justify-center gap-2">
        {isChecking ? (
          <div className="flex flex-col items-center gap-2">
            <RefreshCw size={26} className="text-[var(--text-soft)] animate-spin" />
            <p className="text-[11px] text-[var(--text-soft)]">{t("common.loading")}</p>
          </div>
        ) : (
          <div className="flex flex-col items-center gap-2">
            <AlertTriangle size={24} className="text-[var(--text-soft)]" />
            <p className="text-[11px] text-[var(--text-soft)]">{error ?? t("common.loading")}</p>
            <Button size="sm" onClick={loadMemory} variant="ghost">
              {t("common.retry")}
            </Button>
          </div>
        )}
      </div>
    );
  }

  const ramPercent = memory.total > 0 ? (memory.used / memory.total) * 100 : 0;

  return (
    <div className="space-y-3">
      <div className="rounded-xl border border-[var(--border)] bg-[var(--panel)] p-4 shadow-sm">
        {/* PC Manager Hero Card - Boost Section */}
        <div className="mb-3">
          <div className="flex items-center justify-between mb-2">
            <h2 className="text-[13px] font-semibold text-[var(--text)]">{t("memory.title")}</h2>
            <Button
              size="sm"
              variant="ghost"
              onClick={() => setRealtime((r) => !r)}
              aria-pressed={realtime}
            >
              {realtime ? (
                <>
                  <RefreshCw size={11} className="animate-spin" /> {t("memory.realtime")}
                </>
              ) : (
                <>
                  <Play size={11} /> {t("memory.realtime")}
                </>
              )}
            </Button>
          </div>

          {/* Boost Card */}
          <div className="rounded-2xl bg-[var(--panel-2)] border border-[var(--border)] p-3 shadow-inner">
            <div className="flex items-center justify-between mb-3">
              <div className="flex items-center gap-2">
                <Activity size={16} className="text-[var(--accent)]" />
                <span className="text-[11px] font-medium text-[var(--text-soft)]">{t("dashboard.boost")}</span>
              </div>
              <span className="text-[10px] text-[var(--text-soft)]">{t("memory.usage")}</span>
            </div>

            <div className="flex items-center gap-3">
              <div className="flex-1">
                <div className="text-[20px] font-mono font-bold text-[var(--text)]">{ramPercent.toFixed(0)}%</div>
                <div className="text-[10px] text-[var(--text-soft)]">/ 100%</div>
              </div>
              <div className="w-24 h-2 rounded-full bg-[var(--border-strong)] overflow-hidden border border-[var(--border)]">
                <div
                  className="h-full bg-gradient-to-r from-[var(--accent)] to-[var(--primary)] transition-all duration-700 ease-out"
                  style={{ width: `${Math.min(100, Math.max(0, ramPercent))}%` }}
                />
              </div>
            </div>
          </div>

          <div className="flex gap-2 mt-3">
            <Button
              variant="primary"
              size="sm"
              onClick={cleanMemory}
              disabled={isCleaning}
              className="flex-1"
            >
              {t("memory.clean")}
            </Button>
            <Button
              variant="secondary"
              size="sm"
              onClick={() => {
                // The CPU-side boost is a rebranded working-set trim; run the
                // same native path instead of showing a fake success toast.
                void cleanMemory();
              }}
            >
              {t("dashboard.boost")}
            </Button>
          </div>
        </div>

        <div className="mt-3">
          <div className="flex items-baseline gap-2">
            <span className="text-[11px] text-[var(--text-soft)] uppercase tracking-wider">{t("memory.used")}</span>
            <span className="text-[12px] font-semibold text-[var(--text)]">{formatBytes(memory.used)}</span>
            <span className="text-[11px] text-[var(--text-soft)]">/</span>
            <span className="text-[12px] font-semibold text-[var(--text)]">{formatBytes(memory.total)}</span>
          </div>
          <div className="h-2 mt-1.5 rounded-full bg-[var(--border-strong)] overflow-hidden border border-[var(--border)]">
            <div
              className="h-full bg-[var(--accent)] transition-all duration-500 ease-out"
              style={{ width: `${Math.min(100, Math.max(0, ramPercent))}%` }}
            />
          </div>
        </div>
      </div>

      <div className="flex gap-2">
        <div className="flex-1 rounded-lg border border-[var(--border)] bg-[var(--panel-2)] p-2">
          <div className="text-[10px] text-[var(--text-soft)] uppercase tracking-wider">{t("memory.available")}</div>
          <div className="text-[12px] font-semibold text-[var(--text)]">{formatBytes(memory.free)}</div>
        </div>
        <div className="flex-1 rounded-lg border border-[var(--border)] bg-[var(--panel-2)] p-2">
          <div className="text-[10px] text-[var(--text-soft)] uppercase tracking-wider">{t("memory.commit")}</div>
          <div className="text-[12px] font-semibold text-[var(--text)]">
            {formatBytes(memory.commit_used)} / {formatBytes(memory.commit_total)}
          </div>
        </div>
      </div>

      <Button
        variant="primary"
        className="w-full"
        onClick={cleanMemory}
        loading={isCleaning}
        disabled={isCleaning}
      >
        {t("memory.clean")}
      </Button>

      {error && (
        <div className="rounded-lg border border-[var(--border-strong)] bg-[var(--danger-soft)] p-2">
          <div className="flex items-start gap-2">
            <AlertTriangle size={12} className="text-[var(--danger)] mt-0.5 shrink-0" />
            <p className="text-[11px] text-[var(--text-soft)] leading-none">{error}</p>
          </div>
        </div>
      )}
    </div>
  );
}