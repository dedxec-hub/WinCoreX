import { useState } from "react";
import {
  Minus,
  Settings,
  Square,
  X,
  Copy,
  ShieldCheck,
  ShieldAlert,
} from "lucide-react";
import { api } from "../lib/api";
import { useApp } from "../lib/app-context";
import { useI18n } from "../lib/i18n";
import { BrandWordmark } from "./Brand";
import { cn } from "../lib/utils";

export function TitleBar({
  onOpenSettings,
  onMaximizeChange,
}: {
  onOpenSettings?: () => void;
  onMaximizeChange?: (value: boolean) => void;
}) {
  const { t } = useI18n();
  const { snapshot, isAdmin } = useApp();
  const [maximized, setMaximized] = useState(false);
  const [busy, setBusy] = useState(false);

  const toggleMaximize = async () => {
    if (busy) return;
    setBusy(true);
    try {
      const value = await api.windowToggleMaximize();
      setMaximized(value);
      onMaximizeChange?.(value);
    } finally {
      setBusy(false);
    }
  };

  const status = snapshot?.health.status ?? "healthy";
  const statusLabel =
    status === "critical"
      ? t("dashboard.healthCritical")
      : status === "attention"
        ? t("dashboard.healthAttention")
        : t("dashboard.healthHealthy");

  return (
    <header
      data-tauri-drag-region
      className="drag-region flex h-[42px] flex-none items-stretch border-b border-[var(--border)] bg-[var(--titlebar)] select-none"
      onDoubleClick={(event) => {
        if ((event.target as HTMLElement).closest(".no-drag")) return;
        void toggleMaximize();
      }}
    >
      <div className="flex w-[232px] flex-none items-center border-r border-[var(--border)] px-3.5">
        <BrandWordmark compact />
      </div>

      <div
        data-tauri-drag-region
        className="flex min-w-0 flex-1 items-center justify-between pl-4"
      >
        <div className="flex items-center gap-2.5">
          <div className="flex items-center gap-1.5 rounded-full border border-[var(--border)] bg-[var(--panel)] px-2.5 py-1">
            <span
              className={cn(
                "status-dot",
                status === "attention" && "warning",
                status === "critical" && "critical",
              )}
            />
            <span className="text-[10.5px] font-medium text-[var(--text-soft)]">
              {statusLabel}
            </span>
          </div>
          {snapshot && (
            <span className="hidden text-[10.5px] text-[var(--faint)] xl:block">
              {snapshot.hostname} · {snapshot.os_name}
            </span>
          )}
        </div>

        <div className="no-drag flex h-full items-stretch">
          <div className="flex items-center pr-1.5">
            {onOpenSettings && (
              <button
                type="button"
                onClick={onOpenSettings}
                className="mr-1 grid h-7 w-7 place-items-center rounded-[6px] text-[var(--muted)] transition-colors hover:bg-[var(--panel-2)] hover:text-[var(--text)]"
                aria-label={t("nav.settings")}
                title={t("nav.settings")}
              >
                <Settings size={14} />
              </button>
            )}
            <div className="flex items-center gap-1.5 px-2 text-[10px] font-medium text-[var(--muted)]">
              {isAdmin ? (
                <ShieldCheck size={12} className="text-[var(--success)]" />
              ) : (
                <ShieldAlert size={12} className="text-[var(--warning)]" />
              )}
              <span className="hidden 2xl:block">
                {isAdmin ? t("common.admin") : t("common.standardUser")}
              </span>
            </div>
            <div className="divider-vertical mx-1" />
          </div>
          <button
            type="button"
            className="window-control"
            onClick={() => void api.windowMinimize()}
            aria-label={t("titlebar.minimize")}
            title={t("titlebar.minimize")}
          >
            <Minus size={14} strokeWidth={1.8} />
          </button>
          <button
            type="button"
            className="window-control"
            onClick={() => void toggleMaximize()}
            aria-label={
              maximized ? t("titlebar.restore") : t("titlebar.maximize")
            }
            title={maximized ? t("titlebar.restore") : t("titlebar.maximize")}
          >
            {maximized ? (
              <Copy size={12} strokeWidth={1.8} />
            ) : (
              <Square size={11} strokeWidth={1.8} />
            )}
          </button>
          <button
            type="button"
            className="window-control close"
            onClick={() => void api.windowClose()}
            aria-label={t("titlebar.close")}
            title={t("titlebar.close")}
          >
            <X size={15} strokeWidth={1.8} />
          </button>
        </div>
      </div>
    </header>
  );
}
