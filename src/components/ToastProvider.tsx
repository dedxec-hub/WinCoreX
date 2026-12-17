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
  CheckCircle2,
  Info,
  ShieldAlert,
  X,
} from "lucide-react";
import { cn } from "../lib/utils";

type ToastTone = "success" | "error" | "info" | "warning";

interface ToastItem {
  id: number;
  tone: ToastTone;
  title: string;
  message?: string;
}

interface ToastContextValue {
  toast: (tone: ToastTone, title: string, message?: string) => void;
  success: (title: string, message?: string) => void;
  error: (title: string, message?: string) => void;
  info: (title: string, message?: string) => void;
  warning: (title: string, message?: string) => void;
}

const ToastContext = createContext<ToastContextValue | null>(null);

export function ToastProvider({ children }: { children: ReactNode }) {
  const [items, setItems] = useState<ToastItem[]>([]);
  const counter = useRef(0);
  const timers = useRef<Map<number, ReturnType<typeof setTimeout>>>(new Map());

  const dismiss = useCallback((id: number) => {
    setItems((previous) => previous.filter((item) => item.id !== id));
    const timer = timers.current.get(id);
    if (timer) clearTimeout(timer);
    timers.current.delete(id);
  }, []);

  const toast = useCallback(
    (tone: ToastTone, title: string, message?: string) => {
      const id = ++counter.current;
      setItems((previous) => [...previous.slice(-3), { id, tone, title, message }]);
      const timer = setTimeout(() => dismiss(id), tone === "error" ? 8000 : 4500);
      timers.current.set(id, timer);
    },
    [dismiss],
  );

  const icons = {
    success: <CheckCircle2 size={16} />,
    error: <ShieldAlert size={16} />,
    info: <Info size={16} />,
    warning: <AlertTriangle size={16} />,
  };

  const tones = {
    success: "text-[var(--success)]",
    error: "text-[var(--danger)]",
    info: "text-[var(--info)]",
    warning: "text-[var(--warning)]",
  };

  return (
    <ToastContext.Provider
      value={{
        toast,
        success: (title, message) => toast("success", title, message),
        error: (title, message) => toast("error", title, message),
        info: (title, message) => toast("info", title, message),
        warning: (title, message) => toast("warning", title, message),
      }}
    >
      {children}
      <div className="pointer-events-none fixed bottom-4 right-4 z-[100] flex flex-col gap-2">
        {items.map((item) => (
          <div key={item.id} className="toast" role="status">
            <span className={cn("mt-[1px] flex-none", tones[item.tone])}>
              {icons[item.tone]}
            </span>
            <div className="min-w-0 flex-1">
              <div className="text-[12px] font-semibold text-[var(--text)]">
                {item.title}
              </div>
              {item.message && (
                <div className="mt-0.5 whitespace-pre-wrap text-[11px] leading-[1.5] text-[var(--muted)]">
                  {item.message}
                </div>
              )}
            </div>
            <button
              type="button"
              onClick={() => dismiss(item.id)}
              className="mt-[1px] flex-none text-[var(--faint)] hover:text-[var(--text)]"
              aria-label="Close"
            >
              <X size={13} />
            </button>
          </div>
        ))}
      </div>
    </ToastContext.Provider>
  );
}

export function useToast() {
  const value = useContext(ToastContext);
  if (!value) throw new Error("useToast must be used inside ToastProvider");
  return value;
}
