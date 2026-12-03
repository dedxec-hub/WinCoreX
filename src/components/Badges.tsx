import type { ReactNode } from "react";
import { AlertTriangle, ShieldAlert, ShieldCheck } from "lucide-react";
import { cn } from "../lib/utils";
import { useI18n } from "../lib/i18n";
import type { RiskLevel } from "../lib/types";

export function RiskBadge({
  level,
  showIcon = true,
}: {
  level: RiskLevel;
  showIcon?: boolean;
}) {
  const { t } = useI18n();
  const Icon =
    level === "critical"
      ? ShieldAlert
      : level === "attention"
        ? AlertTriangle
        : ShieldCheck;
  return (
    <span className={cn("risk-badge", `risk-${level}`)}>
      {showIcon && <Icon size={11} strokeWidth={2.2} />}
      {t(`risk.${level}`)}
    </span>
  );
}

export function Badge({
  children,
  tone = "neutral",
  className,
}: {
  children: ReactNode;
  tone?: "neutral" | "accent" | "success" | "warning" | "danger" | "info";
  className?: string;
}) {
  const tones: Record<string, string> = {
    neutral: "bg-[var(--panel-3)] text-[var(--muted)] border-[var(--border)]",
    accent:
      "bg-[var(--accent-soft)] text-[var(--accent)] border-[var(--accent-border)]",
    success:
      "bg-[var(--success-soft)] text-[var(--success)] border-[color-mix(in_srgb,var(--success)_22%,transparent)]",
    warning:
      "bg-[var(--warning-soft)] text-[var(--warning)] border-[color-mix(in_srgb,var(--warning)_22%,transparent)]",
    danger:
      "bg-[var(--danger-soft)] text-[var(--danger)] border-[color-mix(in_srgb,var(--danger)_24%,transparent)]",
    info: "bg-[color-mix(in_srgb,var(--info)_10%,transparent)] text-[var(--info)] border-[color-mix(in_srgb,var(--info)_22%,transparent)]",
  };
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1.5 rounded-[5px] border px-1.5 py-[2px] text-[10.5px] font-semibold leading-4 whitespace-nowrap",
        tones[tone],
        className,
      )}
    >
      {children}
    </span>
  );
}

export function StatusDot({
  status,
}: {
  status: "normal" | "warning" | "critical" | "healthy" | "attention";
}) {
  return (
    <span
      className={cn(
        "status-dot",
        (status === "warning" || status === "attention") && "warning",
        status === "critical" && "critical",
      )}
    />
  );
}
