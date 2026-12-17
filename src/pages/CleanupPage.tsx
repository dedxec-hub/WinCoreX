import { useCallback, useEffect, useState } from "react";
import { Trash2, RefreshCw, AlertTriangle, Check, Save } from "lucide-react";
import { Button } from "../components/ui";
import { api } from "../lib/api";
import type { CleanupOption, CleanupResult } from "../lib/types";
import { type PageId } from "../components/Sidebar";
import { formatBytes } from "../lib/utils";
import { useToast } from "../components/ToastProvider";
import { useConfirm } from "../components/ConfirmProvider";
import { useI18n } from "../lib/i18n";
import { cn } from "../lib/utils";

export interface CleanupPageProps {
  onNavigate: (page: PageId) => void;
}

const RISK_BADGE: Record<string, string> = {
  safe: "bg-[var(--success-soft)] text-[var(--success)]",
  attention: "bg-[var(--warning-soft)] text-[var(--warning)]",
  critical: "bg-[var(--danger-soft)] text-[var(--danger)]",
};

export function CleanupPage({ onNavigate }: CleanupPageProps) {
  const { t } = useI18n();
  const { success, error: toastError } = useToast();
  const { confirm } = useConfirm();
  const [options, setOptions] = useState<CleanupOption[]>([]);
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [cleanResult, setCleanResult] = useState<CleanupResult | null>(null);
  const [isChecking, setIsChecking] = useState(false);
  const [isCleaning, setIsCleaning] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [backupEnabled, setBackupEnabled] = useState(false);

  const loadOptions = useCallback(async () => {
    setIsChecking(true);
    setError(null);
    try {
      const opts = await api.cleanupOptions();
      setOptions(opts);
      setSelectedIds(opts.filter((o) => o.selected).map((o) => o.id));
    } catch (err) {
      const apiErr = (err as { message?: string })?.message ?? String(err);
      setError(apiErr);
      toastError(t("common.loading"), apiErr);
    } finally {
      setIsChecking(false);
    }
  }, [toastError]);

  const toggleSelect = useCallback((id: string) => {
    setSelectedIds((prev) => (prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]));
  }, []);

  const selectAll = useCallback(() => {
    setSelectedIds(options.map((o) => o.id));
  }, [options]);

  const selectNone = useCallback(() => {
    setSelectedIds([]);
  }, []);

  const runCleanup = useCallback(async () => {
    if (selectedIds.length === 0) return;

    const includesRecycleBin = selectedIds.includes("recycle_bin");
    if (includesRecycleBin && backupEnabled) {
      const message = t("cleanup.recycle_backup_error");
      setError(message);
      toastError(t("cleanup.clean"), message);
      return;
    }

    setIsCleaning(true);
    setError(null);

    try {
      const preview = await api.cleanupDryRun(selectedIds);
      const selectedLabels = options
        .filter((option) => selectedIds.includes(option.id))
        .map((option) => option.label)
        .join(", ");
      const lockedCount = preview.items.reduce((sum, item) => sum + item.locked_count, 0);
      const impact = `${selectedLabels}\n\n${t("cleanup.impact", {
        files: preview.total_files,
        size: formatBytes(preview.total_size),
        locked: lockedCount,
      })} ${backupEnabled ? t("cleanup.impact_backup") : t("cleanup.impact_permanent")}`;
      const confirmed = await confirm({
        title: t("cleanup.confirm"),
        description: impact,
        risk: includesRecycleBin ? "critical" : backupEnabled ? "safe" : "attention",
        confirmLabel: t("common.ok"),
      });

      if (!confirmed.confirmed) {
        return;
      }

      let acknowledgeIrreversible = false;
      if (includesRecycleBin) {
        const recycleConfirmed = await confirm({
          title: t("cleanup.recycle_title"),
          description: t("cleanup.recycle_description"),
          risk: "critical",
          confirmLabel: t("cleanup.recycle_confirm"),
        });
        if (!recycleConfirmed.confirmed) return;
        acknowledgeIrreversible = true;
      }

      const result = await api.runCleanup(selectedIds, backupEnabled, acknowledgeIrreversible);
      setCleanResult(result);
      setSelectedIds([]);
      success(
        t("cleanup.clean"),
        result.summary ||
          t("cleanup.reclaimed", {
            size: formatBytes(result.freed_bytes),
            files: result.removed_files,
          }),
      );
      await loadOptions();
    } catch (err) {
      const apiErr = (err as { message?: string })?.message ?? String(err);
      setError(apiErr);
      toastError(t("cleanup.clean"), apiErr);
    } finally {
      setIsCleaning(false);
    }
  }, [selectedIds, options, confirm, success, toastError, loadOptions, backupEnabled, t]);

  useEffect(() => {
    loadOptions();
  }, [loadOptions]);

  const selectedOptions = options.filter((o) => selectedIds.includes(o.id));

  return (
    <div className="space-y-3">
      <div className="flex items-center justify-between">
        <h2 className="text-[13px] font-semibold text-[var(--text)]">{t("cleanup.title")}</h2>
        <div className="flex items-center gap-2">
          {isChecking ? (
            <RefreshCw size={14} className="text-[var(--text-soft)] animate-spin" />
          ) : (
            <>
              <Button size="sm" onClick={runCleanup} variant="primary" disabled={selectedIds.length === 0 || isCleaning}>
                <Trash2 size={12} /> {t("cleanup.clean")}
              </Button>
            </>
          )}
        </div>
      </div>

      <div className="flex items-center gap-2 text-[11px]">
        <input
          type="checkbox"
          checked={backupEnabled}
          onChange={() => setBackupEnabled((b) => !b)}
          className="h-4 w-4 shrink-0 rounded border-[var(--border)] text-accent accent-accent focus:ring-0"
        />
        <label className="cursor-select-none text-[var(--text-soft)]">
          {t("cleanup.backup_enabled")}
        </label>
        {backupEnabled && (
          <span className="text-[var(--success)] text-[10px]">
            <Save size={10} className="mr-0.5" /> {t("cleanup.backup_tooltip")}
          </span>
        )}
      </div>

      {error && (
        <div className="rounded-lg border border-[var(--border-strong)] bg-[var(--danger-soft)] p-2">
          <div className="flex items-start gap-2">
            <AlertTriangle size={12} className="text-[var(--danger)] mt-0.5 shrink-0" />
            <p className="text-[11px] text-[var(--text-soft)] leading-none">{error}</p>
          </div>
        </div>
      )}

      <div className="rounded-xl border border-[var(--border)] bg-[var(--panel)] p-2">
        <div className="flex items-center justify-between mb-2">
          <span className="text-[11px] font-semibold text-[var(--text-soft)] uppercase">
            {t("cleanup.selected_count", { count: selectedOptions.length, total: options.length })}
          </span>
          <div className="flex gap-1">
            <Button size="sm" onClick={selectAll} variant="ghost">
              {t("cleanup.select_all")}
            </Button>
            <Button size="sm" onClick={selectNone} variant="ghost">
              {t("cleanup.select_none")}
            </Button>
          </div>
        </div>
        <div className="space-y-1.5">
          {options.map((option) => (
            <div
              key={option.id}
              className={cn(
                "flex items-center gap-2 px-2.5 py-2 rounded-lg border transition-colors",
                selectedIds.includes(option.id)
                  ? "border-[var(--accent)] bg-[var(--accent-soft)]"
                  : "border-[var(--border)] hover:bg-[var(--panel-2)] hover:border-[var(--border-strong)]",
              )}
            >
              <input
                type="checkbox"
                checked={selectedIds.includes(option.id)}
                onChange={() => toggleSelect(option.id)}
                className="h-4 w-4 shrink-0 rounded border-[var(--border)] text-accent accent-accent focus:ring-0"
              />
              <div className="flex-1 min-w-0">
                <div className="flex items-center justify-between">
                  <span className="text-[12px] font-semibold text-[var(--text)] truncate">
                    {option.label}
                  </span>
                  <span
                    className={cn(
                      "text-[9px] font-bold px-1.5 py-0.5 rounded border",
                      RISK_BADGE[option.risk],
                    )}
                  >
                    {t(`cleanup.risk_${option.risk}`)}
                  </span>
                </div>
                <div className="text-[10px] text-[var(--text-soft)] truncate">{option.description}</div>
                {option.requires_admin && (
                  <span className="text-[9px] text-[var(--text-soft)] flex items-center gap-1 mt-0.5">
                    <AlertTriangle size={10} className="text-[var(--warning)]" />
                    {t("cleanup.admin_required")}
                  </span>
                )}
              </div>
            </div>
          ))}
          {options.length === 0 && (
            <p className="text-[11px] text-[var(--text-soft)] px-2.5 py-2 text-center">
              {t("cleanup.empty")}
            </p>
          )}
        </div>
      </div>

      {cleanResult && (
        <div className="rounded-lg border border-[var(--success)]/30 bg-[var(--success-soft)] p-2">
          <div className="flex items-start gap-2">
            <Check size={14} className="text-[var(--success)] mt-0.5 shrink-0" />
            <div>
              <div className="text-[11px] font-semibold text-[var(--success)]">{t("cleanup.clean")}</div>
              <div className="text-[11px] text-[var(--text-soft)] leading-none">
                {t("cleanup.reclaimed", {
                  size: formatBytes(cleanResult.freed_bytes),
                  files: cleanResult.removed_files,
                })}
              </div>
            </div>
          </div>
          {!!cleanResult.warnings?.length && (
            <div className="mt-2 border-t border-[var(--warning)]/30 pt-2 text-[10px] text-[var(--warning)]" role="status">
              {cleanResult.warnings.join(" · ")}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
