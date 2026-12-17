import { useCallback, useEffect, useMemo, useState } from "react";
import { AlertTriangle, Package, RefreshCw } from "lucide-react";
import { Button } from "../components/ui";
import { useConfirm } from "../components/ConfirmProvider";
import { useToast } from "../components/ToastProvider";
import { useI18n } from "../lib/i18n";
import { api } from "../lib/api";
import type { StartupEntry } from "../lib/types";

/**
 * Pulls the executable path out of a startup command line.
 * Handles quoted paths with spaces, unquoted paths with arguments
 * ("C:\Program Files\App\app.exe --minimized"), and environment variables.
 */
function extractExecutablePath(command: string): string | null {
  let value = command.trim();
  if (!value) return null;

  if (value.startsWith('"')) {
    const closing = value.indexOf('"', 1);
    value = closing > 0 ? value.slice(1, closing) : value.slice(1);
  } else {
    const exeMatch = value.match(/^(.+?\.exe)\b/i);
    if (exeMatch) value = exeMatch[1];
  }

  const expanded = value
    .replace(/%SystemRoot%/gi, "C:\\Windows")
    .replace(/%windir%/gi, "C:\\Windows")
    .replace(/%ProgramFiles%/gi, "C:\\Program Files")
    .replace(/%ProgramFiles\(x86\)%/gi, "C:\\Program Files (x86)")
    .replace(/%LOCALAPPDATA%/gi, "")
    .replace(/%APPDATA%/gi, "")
    .replace(/%USERPROFILE%/gi, "")
    .trim();

  if (!expanded) return null;
  const lastSep = Math.max(expanded.lastIndexOf("\\"), expanded.lastIndexOf("/"));
  const filename = lastSep >= 0 ? expanded.slice(lastSep + 1) : expanded;
  if (!/\.(exe|com|bat|cmd)$/i.test(filename)) return null;
  return expanded;
}

/** Inline vector badge used whenever no real icon can be extracted. */
function IconBadge({ name }: { name: string }) {
  const initials = name.replace(/[^A-Za-z0-9]/g, "").slice(0, 2).toUpperCase() || "AP";
  return (
    <span
      aria-hidden="true"
      className="relative flex h-6 w-6 shrink-0 items-center justify-center rounded-md border border-[var(--border-strong)] bg-[var(--panel-2)] text-[9px] font-bold text-[var(--accent)]"
    >
      <Package size={11} className="absolute opacity-30" />
      <span className="relative">{initials}</span>
    </span>
  );
}

export function StartupPage() {
  const { t } = useI18n();
  const { confirm } = useConfirm();
  const { error: toastError, success } = useToast();
  const [entries, setEntries] = useState<StartupEntry[]>([]);
  const [icons, setIcons] = useState<Record<string, string | null>>({});
  const [isLoading, setIsLoading] = useState(true);
  const [busyName, setBusyName] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    setIsLoading(true);
    setError(null);
    try {
      setEntries(await api.startupEntries());
    } catch (cause) {
      const message = (cause as { message?: string })?.message ?? String(cause);
      setError(message);
      toastError(t("startup.title"), message);
    } finally {
      setIsLoading(false);
    }
  }, [t, toastError]);

  useEffect(() => {
    void load();
  }, [load]);

  const iconPaths = useMemo(() => {
    const map: Record<string, string> = {};
    for (const entry of entries) {
      const path = extractExecutablePath(entry.command);
      if (path) map[entry.name] = path;
    }
    return map;
  }, [entries]);

  useEffect(() => {
    let cancelled = false;
    const pending = Object.entries(iconPaths).filter(([name]) => !(name in icons));
    if (pending.length === 0) return;

    void Promise.all(
      pending.map(async ([name, path]) => {
        try {
          const data = await api.getExecutableIcon(path);
          return [name, data ?? null] as const;
        } catch {
          return [name, null] as const;
        }
      }),
    ).then((results) => {
      if (cancelled) return;
      setIcons((prev) => {
        const next = { ...prev };
        for (const [name, data] of results) next[name] = data;
        return next;
      });
    });

    return () => {
      cancelled = true;
    };
    // `icons` intentionally excluded: only newly-arrived entries should trigger extraction.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [iconPaths]);

  const toggle = useCallback(async (entry: StartupEntry) => {
    if (!entry.manageable || busyName) return;
    setBusyName(entry.name);
    try {
      const action = entry.enabled ? "devre dışı bırak" : "yeniden etkinleştir";
      const confirmation = await confirm({
        title: `Başlangıç uygulamasını ${action}`,
        description: `${entry.name}\n${entry.command}\n\nBu değişiklik yalnızca mevcut Windows kullanıcısının başlangıç kaydını etkiler. Devre dışı bırakılırsa kayıt, uygulamanın geri alma alanında saklanır ve buradan yeniden etkinleştirilebilir.`,
        risk: "attention",
        confirmLabel: entry.enabled ? "Yedekle ve devre dışı bırak" : "Yeniden etkinleştir",
      });
      if (!confirmation.confirmed) return;
      setEntries(await api.setStartupEntryEnabled(entry.name, !entry.enabled));
      success(t("startup.title"), entry.enabled ? "Başlangıç girdisi yedeklendi ve devre dışı bırakıldı." : "Başlangıç girdisi geri yüklendi.");
    } catch (cause) {
      const message = (cause as { message?: string })?.message ?? String(cause);
      setError(message);
      toastError(t("startup.title"), message);
    } finally {
      setBusyName(null);
    }
  }, [busyName, confirm, success, toastError, t]);

  return (
    <div className="space-y-3">
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-[13px] font-semibold text-[var(--text)]">{t("startup.title")}</h2>
          <p className="mt-1 text-[10px] text-[var(--text-soft)]">{t("startup.description")}</p>
        </div>
        <Button size="sm" variant="ghost" onClick={() => void load()} disabled={isLoading || busyName !== null}>
          <RefreshCw size={12} className={isLoading ? "animate-spin" : ""} />
        </Button>
      </div>

      {error && (
        <div className="rounded-lg border border-[var(--border-strong)] bg-[var(--danger-soft)] p-2 text-[11px] text-[var(--text-soft)]" role="alert">
          <AlertTriangle size={12} className="mr-1 inline text-[var(--danger)]" />{error}
        </div>
      )}

      {isLoading && entries.length === 0 ? (
        <div className="flex items-center justify-center gap-2 py-6 text-[11px] text-[var(--text-soft)]">
          <RefreshCw size={14} className="animate-spin" />{t("common.loading")}
        </div>
      ) : entries.length === 0 ? (
        <div className="rounded-xl border border-[var(--border)] bg-[var(--panel)] p-4 text-center text-[11px] text-[var(--text-soft)]">
          {t("startup.empty")}
        </div>
      ) : (
        <div className="space-y-2">
          {entries.map((entry) => {
            const icon = icons[entry.name];
            const filename = extractExecutablePath(entry.command)?.split(/[\\/]/).pop() ?? entry.command;
            return (
              <div key={`${entry.enabled ? "on" : "off"}-${entry.name}`} className="rounded-xl border border-[var(--border)] bg-[var(--panel)] p-2.5">
                <div className="flex items-start justify-between gap-2">
                  <div className="flex min-w-0 items-start gap-2">
                    {icon ? (
                      <img src={icon} alt="" className="mt-0.5 h-6 w-6 shrink-0 rounded-md object-contain" />
                    ) : (
                      <span className="mt-0.5">
                        <IconBadge name={entry.name} />
                      </span>
                    )}
                    <div className="min-w-0">
                      <div className="flex items-center gap-1.5 text-[11px] font-semibold text-[var(--text)]">
                        <span className="truncate">{entry.name}</span>
                        <span className="shrink-0 text-[9px] font-medium text-[var(--text-soft)]">
                          {entry.enabled ? t("startup.enabled") : t("startup.disabled")}
                        </span>
                      </div>
                      <p className="mt-0.5 truncate text-[9px] text-[var(--text-soft)]">{filename}</p>
                      {entry.reason && <p className="mt-1 text-[9px] text-[var(--warning)]">{entry.reason}</p>}
                    </div>
                  </div>
                  <Button size="sm" variant={entry.enabled ? "ghost" : "secondary"} onClick={() => void toggle(entry)} disabled={!entry.manageable || busyName !== null}>
                    {busyName === entry.name ? <RefreshCw size={11} className="animate-spin" /> : entry.enabled ? t("startup.disable") : t("startup.enable")}
                  </Button>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
