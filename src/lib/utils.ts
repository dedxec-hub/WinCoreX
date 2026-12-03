export function cn(...values: Array<string | false | null | undefined>) {
  return values.filter(Boolean).join(" ");
}

export function formatBytes(bytes: number, precision = 1, perSecond = false) {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB", "PB"];
  const index = Math.min(
    Math.floor(Math.log(bytes) / Math.log(1024)),
    units.length - 1,
  );
  const value = bytes / Math.pow(1024, index);
  const formatted = value.toFixed(index === 0 ? 0 : precision);
  return `${formatted} ${units[index]}${perSecond ? "/s" : ""}`;
}

export function formatUptime(seconds: number, locale: string) {
  const days = Math.floor(seconds / 86400);
  const hours = Math.floor((seconds % 86400) / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  if (locale === "tr") {
    if (days > 0) return `${days} gün ${hours} sa`;
    if (hours > 0) return `${hours} sa ${minutes} dk`;
    return `${minutes} dk`;
  }
  if (days > 0) return `${days}d ${hours}h`;
  if (hours > 0) return `${hours}h ${minutes}m`;
  return `${minutes}m`;
}

export function formatDate(value: string, locale: string) {
  try {
    return new Intl.DateTimeFormat(locale === "tr" ? "tr-TR" : "en-US", {
      dateStyle: "medium",
      timeStyle: "short",
    }).format(new Date(value));
  } catch {
    return value;
  }
}

export function percentage(part: number, total: number) {
  if (!total) return 0;
  return Math.min(100, Math.max(0, (part / total) * 100));
}

export function classForUsage(value: number) {
  if (value >= 90) return "critical";
  if (value >= 72) return "warning";
  return "normal";
}

export function sleep(ms: number) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}
