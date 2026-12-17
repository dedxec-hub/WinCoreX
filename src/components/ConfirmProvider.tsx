import { createContext, useContext, useState, useCallback, useRef, type ReactNode } from "react";
import { Button } from "./ui";
import { useI18n } from "../lib/i18n";

export interface ConfirmOptions {
  title: string;
  description: string;
  impact?: "safe" | "attention" | "critical";
  confirmLabel?: string;
  backupSupported?: boolean;
  risk?: "safe" | "attention" | "critical";
}

export interface ConfirmResult {
  confirmed: boolean;
  backup: boolean;
}

interface ConfirmContextValue {
  confirm: (options: ConfirmOptions) => Promise<ConfirmResult>;
}

const ConfirmContext = createContext<ConfirmContextValue | null>(null);

export function ConfirmProvider({ children }: { children: ReactNode }) {
  const { t } = useI18n();
  const [confirming, setConfirming] = useState<ConfirmOptions | null>(null);
  const pendingConfirm = useRef<{
    resolve: (value: ConfirmResult) => void;
    timeoutId: ReturnType<typeof setTimeout>;
  } | null>(null);

  const finishConfirm = useCallback((result: ConfirmResult) => {
    const pending = pendingConfirm.current;
    if (!pending) return;

    clearTimeout(pending.timeoutId);
    pendingConfirm.current = null;
    setConfirming(null);
    pending.resolve(result);
  }, []);

  const confirm = useCallback(async (options: ConfirmOptions): Promise<ConfirmResult> => {
    return new Promise<ConfirmResult>((resolve) => {
      // Never replace the resolver for a dialog that is already visible.
      if (pendingConfirm.current) {
        resolve({ confirmed: false, backup: false });
        return;
      }

      // Timeout after 30 seconds if no user interaction
      const timeoutId = setTimeout(() => {
        finishConfirm({ confirmed: false, backup: false });
      }, 30000);

      pendingConfirm.current = { resolve, timeoutId };
      setConfirming(options);
    });
  }, [finishConfirm]);

  const handleConfirm = (backup: boolean) => {
    finishConfirm({ confirmed: true, backup });
  };

  const handleCancel = () => {
    finishConfirm({ confirmed: false, backup: false });
  };

  const confirmDialog = confirming ? (
    <div className="fixed inset-0 z-[100] flex items-center justify-center">
      <div
        className="fixed inset-0 bg-black/40 backdrop-blur-sm cursor-pointer"
        onClick={handleCancel}
      />
      <div className="relative z-[101] max-w-md rounded-lg border border-[var(--border)] bg-[var(--panel)] p-6 shadow-xl">
        <h3 className="text-[13px] font-semibold text-[var(--text)]">{confirming.title}</h3>
        {confirming.risk && (
          <p className={`mt-2 text-[10px] font-semibold ${confirming.risk === "critical" ? "text-[var(--danger)]" : confirming.risk === "attention" ? "text-[var(--warning)]" : "text-[var(--success)]"}`}>
            {confirming.risk === "critical" ? t("confirm.risk_high") : confirming.risk === "attention" ? t("confirm.risk_attention") : t("confirm.risk_low")}
          </p>
        )}
        <p className="mt-2 whitespace-pre-line text-[11px] text-[var(--muted-foreground)]">{confirming.description}</p>
        <div className="mt-4 flex flex-row gap-2">
          <Button
            onClick={handleCancel}
            variant="ghost"
          >
            İptal
          </Button>
          <Button
            onClick={() => handleConfirm(false)}
            variant={confirming.risk === "critical" ? "danger" : "secondary"}
          >
            {confirming.confirmLabel || "Tamam"}
          </Button>
        </div>
      </div>
    </div>
  ) : null;

  return (
    <ConfirmContext.Provider value={{ confirm }}>
      {children}
      {confirmDialog}
    </ConfirmContext.Provider>
  );
}

export function useConfirm() {
  const context = useContext(ConfirmContext);
  if (!context) throw new Error("useConfirm must be used within ConfirmProvider");
  return context;
}
