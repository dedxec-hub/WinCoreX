import {
  Download,
  ExternalLink,
  Sparkles,
  X,
} from "lucide-react";
import { useI18n } from "../lib/i18n";
import { useUpdater } from "../lib/updater-context";
import { formatBytes } from "../lib/updater";
import { Button } from "./ui";

/**
 * Small non-blocking update banner. It only appears after an update check has
 * found a newer version; installation always requires the user's explicit
 * confirmation through the existing confirmation dialog.
 */
export function UpdateNotice() {
  const { t } = useI18n();
  const {
    notificationOpen,
    updateInfo,
    phase,
    busy,
    progress,
    error,
    isPortable,
    installUpdate,
    openReleasePage,
    dismissNotification,
  } = useUpdater();

  if (!notificationOpen || !updateInfo || isPortable) return null;

  const working =
    phase === "downloading" || phase === "installing" || phase === "restarting";

  return (
    <aside
      className="fixed right-4 top-[54px] z-[90] w-[350px] overflow-hidden rounded-[10px] border border-[var(--border-strong)] bg-[var(--panel)] shadow-[0_18px_48px_rgba(0,0,0,0.38)]"
      role="status"
      aria-live="polite"
    >
      <div className="flex items-start gap-2.5 border-b border-[var(--border)] px-3.5 py-3">
        <div className="grid h-8 w-8 flex-none place-items-center rounded-[8px] bg-[var(--accent-soft)] text-[var(--accent)]">
          <Sparkles size={15} />
        </div>
        <div className="min-w-0 flex-1">
          <div className="text-[11.5px] font-semibold text-[var(--text)]">
            {t("update.notificationTitle")}
          </div>
          <div className="mt-0.5 text-[10px] leading-[1.5] text-[var(--muted)]">
            {t("update.notificationDesc", { version: updateInfo.version })}
          </div>
        </div>
        <button
          type="button"
          onClick={dismissNotification}
          className="mt-0.5 flex-none text-[var(--faint)] transition-colors hover:text-[var(--text)]"
          aria-label={t("update.close")}
          title={t("update.close")}
        >
          <X size={13} />
        </button>
      </div>

      <div className="px-3.5 py-3">
        {working ? (
          <div className="space-y-2">
            <div className="flex items-center justify-between text-[9.5px] text-[var(--muted)]">
              <span>
                {phase === "downloading"
                  ? t("settings.downloading")
                  : phase === "installing"
                    ? t("settings.installing")
                    : t("settings.restarting")}
              </span>
              {progress.percent !== null && (
                <span className="font-semibold text-[var(--text)]">
                  {progress.percent}%
                </span>
              )}
            </div>
            <div className="h-1.5 overflow-hidden rounded-full bg-[var(--border)]">
              <div
                className="h-full rounded-full bg-[var(--accent)] transition-[width] duration-200"
                style={{
                  width: `${
                    progress.percent ?? (phase === "downloading" ? 5 : 100)
                  }%`,
                }}
              />
            </div>
            <div className="flex items-center justify-between text-[9px] text-[var(--faint)]">
              <span>
                {formatBytes(progress.downloaded)}
                {progress.total ? ` / ${formatBytes(progress.total)}` : ""}
              </span>
              {phase === "downloading" && (
                <span>{t("settings.downloadNotCancelable")}</span>
              )}
            </div>
          </div>
        ) : (
          <div className="flex items-center justify-between gap-2">
            <div className="min-w-0">
              <div className="text-[9px] uppercase tracking-[0.08em] text-[var(--faint)]">
                {t("settings.newVersion")}
              </div>
              <div className="text-[11px] font-semibold text-[var(--text)]">
                {updateInfo.version}
              </div>
            </div>
            <Button
              size="sm"
              variant="primary"
              icon={<Download size={12} />}
              disabled={busy || phase === "error"}
              onClick={() => void installUpdate()}
            >
              {t("update.update")}
            </Button>
          </div>
        )}

        {error && (
          <div className="mt-2 rounded-[7px] border border-[var(--border)] bg-[var(--bg-elevated)] px-2.5 py-2 text-[9.5px] leading-[1.5] text-[var(--danger)]">
            {error.message}
          </div>
        )}

        {!working && (
          <div className="mt-2 flex items-center justify-between gap-2">
            <button
              type="button"
              onClick={() => void openReleasePage()}
              className="flex items-center gap-1 text-[9.5px] font-medium text-[var(--accent)] transition-colors hover:text-[var(--text)]"
            >
              <ExternalLink size={11} />
              {t("update.goToPage")}
            </button>
            <button
              type="button"
              onClick={dismissNotification}
              className="text-[9.5px] font-medium text-[var(--muted)] transition-colors hover:text-[var(--text)]"
            >
              {t("update.close")}
            </button>
          </div>
        )}
      </div>
    </aside>
  );
}
