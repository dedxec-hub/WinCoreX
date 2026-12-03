import {
  createContext,
  useCallback,
  useContext,
  useRef,
  useState,
  type ReactNode,
} from "react";
import {
  AlertTriangle,
  Check,
  HardDriveDownload,
  ShieldAlert,
  ShieldCheck,
  X,
} from "lucide-react";
import { useI18n } from "../lib/i18n";
import type { ConfirmResult, OperationSpec } from "../lib/types";
import { Button } from "./ui";
import { RiskBadge } from "./Badges";

interface ConfirmOptions extends OperationSpec {
  acknowledgeLabel?: string;
  requiresAdmin?: boolean;
  destructive?: boolean;
}

interface ConfirmContextValue {
  confirm: (options: ConfirmOptions) => Promise<ConfirmResult>;
}

const ConfirmContext = createContext<ConfirmContextValue | null>(null);

export function ConfirmProvider({ children }: { children: ReactNode }) {
  const { t } = useI18n();
  const [options, setOptions] = useState<ConfirmOptions | null>(null);
  const [backup, setBackup] = useState(true);
  const [acknowledged, setAcknowledged] = useState(false);
  const resolver = useRef<((result: ConfirmResult) => void) | null>(null);

  const confirm = useCallback((next: ConfirmOptions) => {
    setOptions(next);
    setBackup(next.backupSupported !== false);
    setAcknowledged(
      next.risk === "safe" && !next.acknowledgeLabel ? true : false,
    );
    return new Promise<ConfirmResult>((resolve) => {
      resolver.current = resolve;
    });
  }, []);

  const finish = (result: ConfirmResult) => {
    resolver.current?.(result);
    resolver.current = null;
    setOptions(null);
  };

  const riskIcon =
    options?.risk === "critical" ? (
      <ShieldAlert size={18} />
    ) : options?.risk === "attention" ? (
      <AlertTriangle size={18} />
    ) : (
      <ShieldCheck size={18} />
    );

  const riskTone =
    options?.risk === "critical"
      ? "text-[var(--danger)] bg-[var(--danger-soft)]"
      : options?.risk === "attention"
        ? "text-[var(--warning)] bg-[var(--warning-soft)]"
        : "text-[var(--success)] bg-[var(--success-soft)]";

  const needsAck =
    options?.risk === "critical" || Boolean(options?.acknowledgeLabel);

  const canContinue = !needsAck || acknowledged;

  return (
    <ConfirmContext.Provider value={{ confirm }}>
      {children}
      {options && (
        <div
          className="modal-backdrop"
          role="presentation"
          onMouseDown={(event) => {
            if (event.target === event.currentTarget) finish({ confirmed: false, backup: false });
          }}
        >
          <div
            className="modal-card"
            role="dialog"
            aria-modal="true"
            aria-labelledby="confirm-title"
          >
            <div className="flex items-start gap-3 border-b border-[var(--border)] px-5 py-4">
              <div
                className={`grid h-9 w-9 flex-none place-items-center rounded-[9px] ${riskTone}`}
              >
                {riskIcon}
              </div>
              <div className="min-w-0 flex-1">
                <div className="mb-1 flex items-center gap-2">
                  <h2
                    id="confirm-title"
                    className="font-display text-[15px] font-semibold text-[var(--text)]"
                  >
                    {options.title}
                  </h2>
                  <RiskBadge level={options.risk} />
                </div>
                <p className="text-[12px] leading-[1.55] text-[var(--muted)]">
                  {options.description}
                </p>
              </div>
              <button
                type="button"
                className="text-[var(--faint)] transition-colors hover:text-[var(--text)]"
                onClick={() => finish({ confirmed: false, backup: false })}
                aria-label={t("common.close")}
              >
                <X size={17} />
              </button>
            </div>

            <div className="space-y-4 px-5 py-4">
              <div className="rounded-[9px] border border-[var(--border)] bg-[var(--panel-2)] px-3 py-2.5">
                <div className="section-label mb-1.5">
                  {t("confirm.impact")}
                </div>
                <p className="text-[11.5px] leading-[1.55] text-[var(--text-soft)]">
                  {options.impact}
                </p>
              </div>

              {options.backupSupported !== false && (
                <div>
                  <div className="mb-2 flex items-center gap-2 text-[12px] font-semibold text-[var(--text)]">
                    <HardDriveDownload size={14} className="text-[var(--accent)]" />
                    {t("confirm.backupQuestion")}
                  </div>
                  <div className="grid grid-cols-2 gap-2">
                    <button
                      type="button"
                      onClick={() => setBackup(true)}
                      className={`rounded-[8px] border px-3 py-2.5 text-left transition-colors ${
                        backup
                          ? "border-[var(--accent-border)] bg-[var(--accent-soft)]"
                          : "border-[var(--border)] bg-[var(--bg-elevated)] hover:border-[var(--border-strong)]"
                      }`}
                    >
                      <div className="flex items-center gap-2 text-[11.5px] font-semibold text-[var(--text)]">
                        <span
                          className={`grid h-4 w-4 place-items-center rounded-full border ${
                            backup
                              ? "border-[var(--accent)] bg-[var(--accent)] text-[#041312]"
                              : "border-[var(--border-strong)]"
                          }`}
                        >
                          {backup && <Check size={10} strokeWidth={3} />}
                        </span>
                        {t("confirm.backup")}
                      </div>
                      <div className="mt-1 pl-6 text-[10.5px] leading-snug text-[var(--muted)]">
                        {t("confirm.backupHint")}
                      </div>
                    </button>
                    <button
                      type="button"
                      onClick={() => setBackup(false)}
                      className={`rounded-[8px] border px-3 py-2.5 text-left transition-colors ${
                        !backup
                          ? "border-[var(--warning)] bg-[var(--warning-soft)]"
                          : "border-[var(--border)] bg-[var(--bg-elevated)] hover:border-[var(--border-strong)]"
                      }`}
                    >
                      <div className="flex items-center gap-2 text-[11.5px] font-semibold text-[var(--text)]">
                        <span
                          className={`grid h-4 w-4 place-items-center rounded-full border ${
                            !backup
                              ? "border-[var(--warning)] bg-[var(--warning)] text-[#171006]"
                              : "border-[var(--border-strong)]"
                          }`}
                        >
                          {!backup && <Check size={10} strokeWidth={3} />}
                        </span>
                        {t("common.continue")}
                      </div>
                      <div className="mt-1 pl-6 text-[10.5px] leading-snug text-[var(--muted)]">
                        {t("confirm.noBackupHint")}
                      </div>
                    </button>
                  </div>
                </div>
              )}

              {options.requiresAdmin && (
                <div className="flex items-start gap-2.5 rounded-[8px] border border-[var(--border)] bg-[var(--bg-elevated)] px-3 py-2.5">
                  <ShieldAlert
                    size={14}
                    className="mt-[1px] flex-none text-[var(--warning)]"
                  />
                  <span className="text-[11px] leading-[1.5] text-[var(--text-soft)]">
                    <strong className="font-semibold text-[var(--text)]">
                      {t("common.adminRequired")}.
                    </strong>{" "}
                    {t("common.adminRequiredText")}
                  </span>
                </div>
              )}

              {needsAck && (
                <label className="flex cursor-pointer items-start gap-2.5">
                  <input
                    type="checkbox"
                    className="checkbox mt-[1px]"
                    checked={acknowledged}
                    onChange={(event) => setAcknowledged(event.target.checked)}
                  />
                  <span className="text-[11px] leading-[1.5] text-[var(--text-soft)]">
                    {options.acknowledgeLabel || t("confirm.criticalCheck")}
                  </span>
                </label>
              )}
            </div>

            <div className="flex items-center justify-end gap-2 border-t border-[var(--border)] px-5 py-3.5">
              <Button
                variant="ghost"
                onClick={() => finish({ confirmed: false, backup: false })}
              >
                {t("common.cancel")}
              </Button>
              <Button
                variant={options.risk === "critical" ? "danger" : "primary"}
                disabled={!canContinue}
                onClick={() => finish({ confirmed: true, backup })}
              >
                {options.confirmLabel || t("common.confirm")}
              </Button>
            </div>
          </div>
        </div>
      )}
    </ConfirmContext.Provider>
  );
}

export function useConfirm() {
  const value = useContext(ConfirmContext);
  if (!value) throw new Error("useConfirm must be used inside ConfirmProvider");
  return value;
}
