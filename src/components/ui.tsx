import {
  forwardRef,
  type ButtonHTMLAttributes,
  type HTMLAttributes,
  type ReactNode,
} from "react";
import { ChevronRight, LoaderCircle } from "lucide-react";
import { cn } from "../lib/utils";

type ButtonVariant = "primary" | "secondary" | "ghost" | "danger";
type ButtonSize = "sm" | "md" | "lg";

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: ButtonSize;
  loading?: boolean;
  icon?: ReactNode;
}

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(
  (
    {
      className,
      variant = "secondary",
      size = "md",
      loading,
      icon,
      children,
      disabled,
      ...props
    },
    ref,
  ) => (
    <button
      ref={ref}
      className={cn(
        "btn",
        `btn-${variant}`,
        size === "sm" && "btn-sm",
        size === "lg" && "btn-lg",
        className,
      )}
      disabled={disabled || loading}
      {...props}
    >
      {loading ? (
        <LoaderCircle size={14} className="spinner" />
      ) : (
        icon
      )}
      {children}
    </button>
  ),
);
Button.displayName = "Button";

export function IconButton({
  label,
  children,
  className,
  ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & {
  label: string;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      className={cn(
        "inline-grid h-8 w-8 place-items-center rounded-[7px] text-[var(--muted)] transition-colors hover:bg-[var(--panel-2)] hover:text-[var(--text)] disabled:opacity-50",
        className,
      )}
      {...props}
    >
      {children}
    </button>
  );
}

export function Card({
  children,
  className,
  ...props
}: HTMLAttributes<HTMLDivElement>) {
  return (
    <div className={cn("panel", className)} {...props}>
      {children}
    </div>
  );
}

export function CardHeader({
  title,
  description,
  icon,
  action,
  className,
}: {
  title: ReactNode;
  description?: ReactNode;
  icon?: ReactNode;
  action?: ReactNode;
  className?: string;
}) {
  return (
    <div
      className={cn(
        "flex items-start justify-between gap-4 border-b border-[var(--border)] px-4 py-3.5",
        className,
      )}
    >
      <div className="flex min-w-0 items-start gap-2.5">
        {icon && (
          <div className="mt-0.5 grid h-7 w-7 flex-none place-items-center rounded-[7px] border border-[var(--border)] bg-[var(--panel-2)] text-[var(--accent)]">
            {icon}
          </div>
        )}
        <div className="min-w-0">
          <h3 className="font-display text-[13.5px] font-semibold leading-5 text-[var(--text)]">
            {title}
          </h3>
          {description && (
            <p className="mt-0.5 text-[11.5px] leading-[1.5] text-[var(--muted)]">
              {description}
            </p>
          )}
        </div>
      </div>
      {action && <div className="flex flex-none items-center gap-2">{action}</div>}
    </div>
  );
}

export function Toggle({
  checked,
  onChange,
  disabled,
  label,
}: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  label: string;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className="toggle disabled:cursor-not-allowed disabled:opacity-45"
    >
      <span />
    </button>
  );
}

export function Progress({
  value,
  className,
  tone = "accent",
}: {
  value: number;
  className?: string;
  tone?: "accent" | "success" | "warning" | "danger";
}) {
  const colors = {
    accent: "var(--accent)",
    success: "var(--success)",
    warning: "var(--warning)",
    danger: "var(--danger)",
  };
  return (
    <div
      className={cn(
        "h-1.5 w-full overflow-hidden rounded-full bg-[var(--panel-3)]",
        className,
      )}
      role="progressbar"
      aria-valuenow={Math.round(value)}
      aria-valuemin={0}
      aria-valuemax={100}
    >
      <div
        className="h-full rounded-full transition-[width] duration-500 ease-out"
        style={{
          width: `${Math.max(0, Math.min(100, value))}%`,
          backgroundColor: colors[tone],
        }}
      />
    </div>
  );
}

export function PageHeader({
  eyebrow,
  title,
  description,
  action,
}: {
  eyebrow?: string;
  title: string;
  description?: ReactNode;
  action?: ReactNode;
}) {
  return (
    <div className="mb-5 flex flex-wrap items-end justify-between gap-4">
      <div>
        {eyebrow && <div className="section-label mb-2">{eyebrow}</div>}
        <h1 className="font-display text-[24px] font-semibold leading-tight tracking-[-0.025em] text-[var(--text)]">
          {title}
        </h1>
        {description && (
          <p className="mt-1.5 max-w-[680px] text-[12.5px] leading-[1.6] text-[var(--muted)]">
            {description}
          </p>
        )}
      </div>
      {action && <div className="flex items-center gap-2">{action}</div>}
    </div>
  );
}

export function EmptyState({
  icon,
  title,
  description,
  action,
}: {
  icon?: ReactNode;
  title: string;
  description?: string;
  action?: ReactNode;
}) {
  return (
    <div className="empty-state">
      {icon && <div className="empty-icon">{icon}</div>}
      <div>
        <div className="text-[12.5px] font-semibold text-[var(--text-soft)]">
          {title}
        </div>
        {description && (
          <div className="mt-1 text-[11.5px] leading-relaxed">{description}</div>
        )}
      </div>
      {action}
    </div>
  );
}

export function InlineNotice({
  tone = "info",
  icon,
  title,
  action,
  children,
}: {
  tone?: "info" | "warning" | "danger" | "success";
  icon?: ReactNode;
  title?: string;
  action?: ReactNode;
  children: ReactNode;
}) {
  const toneClasses = {
    info: "border-[color-mix(in_srgb,var(--info)_24%,transparent)] bg-[color-mix(in_srgb,var(--info)_7%,transparent)] text-[var(--info)]",
    warning:
      "border-[color-mix(in_srgb,var(--warning)_24%,transparent)] bg-[var(--warning-soft)] text-[var(--warning)]",
    danger:
      "border-[color-mix(in_srgb,var(--danger)_24%,transparent)] bg-[var(--danger-soft)] text-[var(--danger)]",
    success:
      "border-[color-mix(in_srgb,var(--success)_24%,transparent)] bg-[var(--success-soft)] text-[var(--success)]",
  };
  return (
    <div
      className={cn(
        "flex items-start gap-2.5 rounded-[9px] border px-3 py-2.5",
        toneClasses[tone],
      )}
    >
      {icon && <span className="mt-0.5 flex-none">{icon}</span>}
      <div className="min-w-0 text-[11.5px] leading-[1.55]">
        {title && <div className="mb-0.5 font-semibold">{title}</div>}
        <div className="text-[var(--text-soft)]">{children}</div>
      </div>
      {action && <div className="ml-auto flex flex-none items-center">{action}</div>}
    </div>
  );
}

export function SettingsRow({
  title,
  description,
  children,
  className,
}: {
  title: string;
  description?: string;
  children: ReactNode;
  className?: string;
}) {
  return (
    <div
      className={cn(
        "flex items-center justify-between gap-6 border-b border-[var(--border)] px-4 py-3.5 last:border-b-0",
        className,
      )}
    >
      <div className="min-w-0">
        <div className="text-[12.5px] font-medium text-[var(--text)]">
          {title}
        </div>
        {description && (
          <div className="mt-0.5 text-[11px] leading-[1.5] text-[var(--muted)]">
            {description}
          </div>
        )}
      </div>
      <div className="flex flex-none items-center gap-3">{children}</div>
    </div>
  );
}

export function LinkButton({
  children,
  onClick,
}: {
  children: ReactNode;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className="inline-flex items-center gap-0.5 text-[11.5px] font-semibold text-[var(--accent)] transition-opacity hover:opacity-80"
    >
      {children}
      <ChevronRight size={12} />
    </button>
  );
}
