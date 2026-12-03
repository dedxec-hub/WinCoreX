import { useId, useMemo, useState } from "react";
import { useI18n } from "../lib/i18n";
import type { MetricPoint } from "../lib/app-context";
import { cn } from "../lib/utils";

function smoothPath(points: { x: number; y: number }[]) {
  if (points.length === 0) return "";
  if (points.length === 1) return `M ${points[0].x} ${points[0].y}`;
  let path = `M ${points[0].x.toFixed(2)} ${points[0].y.toFixed(2)}`;
  for (let i = 0; i < points.length - 1; i++) {
    const current = points[i];
    const next = points[i + 1];
    const controlX = (current.x + next.x) / 2;
    path += ` C ${controlX.toFixed(2)} ${current.y.toFixed(2)}, ${controlX.toFixed(2)} ${next.y.toFixed(2)}, ${next.x.toFixed(2)} ${next.y.toFixed(2)}`;
  }
  return path;
}

export function UsageChart({
  data,
  className,
  height = 148,
  compact = false,
}: {
  data: MetricPoint[];
  className?: string;
  height?: number;
  compact?: boolean;
}) {
  const { t } = useI18n();
  const [hover, setHover] = useState<number | null>(null);
  const gradientId = useId().replaceAll(":", "");
  const width = 640;
  const top = 10;
  const bottom = 18;
  const chartHeight = height - top - bottom;
  const values = data.length > 0 ? data : [{ time: 0, cpu: 0, ram: 0 }];
  const xFor = (index: number) =>
    values.length <= 1
      ? 0
      : (index / (values.length - 1)) * (width - 4) + 2;
  const yFor = (value: number) =>
    top + chartHeight - (Math.max(0, Math.min(100, value)) / 100) * chartHeight;

  const cpuPoints = useMemo(
    () => values.map((point, index) => ({ x: xFor(index), y: yFor(point.cpu) })),
    [values],
  );
  const ramPoints = useMemo(
    () => values.map((point, index) => ({ x: xFor(index), y: yFor(point.ram) })),
    [values],
  );
  const cpuPath = smoothPath(cpuPoints);
  const ramPath = smoothPath(ramPoints);
  const areaPath =
    cpuPoints.length > 0
      ? `${cpuPath} L ${cpuPoints[cpuPoints.length - 1].x} ${top + chartHeight} L ${cpuPoints[0].x} ${top + chartHeight} Z`
      : "";

  const activeIndex = hover ?? values.length - 1;
  const active = values[activeIndex];

  return (
    <div className={cn("relative", className)}>
      {!compact && (
        <div className="mb-2 flex items-center gap-4">
          <div className="flex items-center gap-1.5 text-[10.5px] font-medium text-[var(--muted)]">
            <span className="h-[2px] w-3 rounded bg-[var(--accent)]" />
            CPU
          </div>
          <div className="flex items-center gap-1.5 text-[10.5px] font-medium text-[var(--muted)]">
            <span className="h-[2px] w-3 rounded bg-[var(--info)]" />
            RAM
          </div>
          <div className="ml-auto text-[9.5px] text-[var(--faint)]">
            {hover !== null && active
              ? `${Math.round(active.cpu)}% · ${Math.round(active.ram)}%`
              : t("dashboard.live")}
          </div>
        </div>
      )}
      <svg
        viewBox={`0 0 ${width} ${height}`}
        preserveAspectRatio="none"
        className="block w-full"
        style={{ height }}
        role="img"
        aria-label={t("memory.liveGraph")}
        onMouseLeave={() => setHover(null)}
        onMouseMove={(event) => {
          const bounds = event.currentTarget.getBoundingClientRect();
          const relative = (event.clientX - bounds.left) / bounds.width;
          const index = Math.round(relative * (values.length - 1));
          setHover(Math.max(0, Math.min(values.length - 1, index)));
        }}
      >
        <defs>
          <linearGradient id={`area-${gradientId}`} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor="var(--accent)" stopOpacity="0.16" />
            <stop offset="100%" stopColor="var(--accent)" stopOpacity="0" />
          </linearGradient>
        </defs>
        {[0, 25, 50, 75, 100].map((line) => {
          const y = yFor(line);
          return (
            <g key={line}>
              <line
                x1="0"
                x2={width}
                y1={y}
                y2={y}
                stroke="var(--chart-grid)"
                strokeWidth="1"
                vectorEffect="non-scaling-stroke"
              />
              <text
                x="4"
                y={y - 3}
                fill="var(--faint)"
                fontSize="8"
                opacity="0.7"
              >
                {line}
              </text>
            </g>
          );
        })}
        {areaPath && <path d={areaPath} fill={`url(#area-${gradientId})`} />}
        <path
          d={ramPath}
          fill="none"
          stroke="var(--info)"
          strokeWidth="1.5"
          strokeLinecap="round"
          strokeLinejoin="round"
          vectorEffect="non-scaling-stroke"
          opacity="0.72"
        />
        <path
          d={cpuPath}
          fill="none"
          stroke="var(--accent)"
          strokeWidth="1.8"
          strokeLinecap="round"
          strokeLinejoin="round"
          vectorEffect="non-scaling-stroke"
        />
        {active && (
          <>
            <line
              x1={xFor(activeIndex)}
              x2={xFor(activeIndex)}
              y1={top}
              y2={top + chartHeight}
              stroke="var(--border-strong)"
              strokeWidth="1"
              strokeDasharray="2 3"
              vectorEffect="non-scaling-stroke"
            />
            <circle
              cx={xFor(activeIndex)}
              cy={yFor(active.ram)}
              r="2.6"
              fill="var(--info)"
              vectorEffect="non-scaling-stroke"
            />
            <circle
              cx={xFor(activeIndex)}
              cy={yFor(active.cpu)}
              r="3"
              fill="var(--accent)"
              stroke="var(--panel)"
              strokeWidth="2"
              vectorEffect="non-scaling-stroke"
            />
          </>
        )}
        {!compact && (
          <text x="4" y={height - 4} fill="var(--faint)" fontSize="8">
            -{Math.round(((values.length - 1) * 2.5) / 1)}s
          </text>
        )}
        {!compact && (
          <text
            x={width - 4}
            y={height - 4}
            fill="var(--faint)"
            fontSize="8"
            textAnchor="end"
          >
            {t("dashboard.live").toLowerCase()}
          </text>
        )}
      </svg>
    </div>
  );
}

export function GaugeRing({
  value,
  label,
  sublabel,
  size = 96,
  tone,
}: {
  value: number;
  label: string;
  sublabel?: string;
  size?: number;
  tone?: "accent" | "warning" | "danger" | "info";
}) {
  const safeValue = Math.max(0, Math.min(100, value));
  const radius = 35;
  const circumference = 2 * Math.PI * radius;
  const dash = (safeValue / 100) * circumference;
  const color =
    tone === "danger"
      ? "var(--danger)"
      : tone === "warning"
        ? "var(--warning)"
        : tone === "info"
          ? "var(--info)"
          : "var(--accent)";

  return (
    <div className="flex items-center gap-3">
      <div className="relative" style={{ width: size, height: size }}>
        <svg viewBox="0 0 80 80" className="h-full w-full -rotate-90">
          <circle
            cx="40"
            cy="40"
            r={radius}
            fill="none"
            stroke="var(--panel-3)"
            strokeWidth="6"
          />
          <circle
            cx="40"
            cy="40"
            r={radius}
            fill="none"
            stroke={color}
            strokeWidth="6"
            strokeLinecap="round"
            strokeDasharray={`${dash} ${circumference}`}
            style={{
              transition: "stroke-dasharray 600ms cubic-bezier(.2,.8,.2,1)",
            }}
          />
        </svg>
        <div className="absolute inset-0 flex flex-col items-center justify-center">
          <span className="numeric text-[19px] font-semibold leading-none text-[var(--text)]">
            {Math.round(safeValue)}
            <span className="ml-0.5 text-[10px] font-medium text-[var(--muted)]">
              %
            </span>
          </span>
        </div>
      </div>
      <div>
        <div className="text-[11.5px] font-medium text-[var(--text)]">
          {label}
        </div>
        {sublabel && (
          <div className="mt-0.5 text-[10px] text-[var(--muted)]">
            {sublabel}
          </div>
        )}
      </div>
    </div>
  );
}

export function MiniSparkline({
  data,
  color = "var(--accent)",
  height = 34,
}: {
  data: number[];
  color?: string;
  height?: number;
}) {
  const width = 160;
  const points = data.length
    ? data
    : [0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
  const max = Math.max(1, ...points);
  const coordinates = points.map((value, index) => ({
    x: (index / Math.max(1, points.length - 1)) * width,
    y: height - 3 - (value / max) * (height - 6),
  }));
  const path = smoothPath(coordinates);
  return (
    <svg
      viewBox={`0 0 ${width} ${height}`}
      preserveAspectRatio="none"
      className="w-full"
      style={{ height }}
    >
      <path
        d={path}
        fill="none"
        stroke={color}
        strokeWidth="1.5"
        strokeLinecap="round"
        vectorEffect="non-scaling-stroke"
      />
    </svg>
  );
}
