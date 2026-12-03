import { useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Clock3,
  History,
  RotateCcw,
  ShieldCheck,
  Undo2,
} from "lucide-react";
import { api, normalizeError } from "../lib/api";
import { useI18n } from "../lib/i18n";
import type { HistoryEntry } from "../lib/types";
import { cn, formatDate } from "../lib/utils";
import { useConfirm } from "../components/ConfirmProvider";
import { useToast } from "../components/ToastProvider";
import { Badge, RiskBadge } from "../components/Badges";
import {
  Button,
  Card,
  CardHeader,
  EmptyState,
  InlineNotice,
  PageHeader,
} from "../components/ui";

type Filter = "all" | "undoable" | "cleanup" | "network" | "security" | "system";

export function HistoryPage() {
  const { t, language } = useI18n();
  const { confirm } = useConfirm();
  const toast = useToast();
  const [entries, setEntries] = useState<HistoryEntry[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const [filter, setFilter] = useState<Filter>("all");

  const load = async () => {
    try {
      setEntries(await api.history());
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const filtered = useMemo(() => {
    if (filter === "all") return entries;
    if (filter === "undoable")
      return entries.filter((item) => item.undoable && !item.undone);
    return entries.filter((item) => item.category === filter);
  }, [entries, filter]);

  const rollback = async (entry: HistoryEntry) => {
    const result = await confirm({
      title: `${t("history.undo")} — ${t(entry.operation)}`,
      description: t("history.confirmUndo"),
      impact: t("history.rollbackImpact"),
      risk: entry.risk === "critical" ? "attention" : "safe",
      backupSupported: false,
      requiresAdmin: true,
      confirmLabel: t("history.undo"),
    });
    if (!result.confirmed) return;
    setBusy(entry.id);
    try {
      await api.rollback(entry.id);
      toast.success(t("history.undone"), t(entry.operation));
      await load();
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setBusy(null);
    }
  };

  const rollbackAll = async () => {
    const undoable = entries.filter((item) => item.undoable && !item.undone);
    if (undoable.length === 0) return;
    const result = await confirm({
      title: t("history.undoAll"),
      description: `${undoable.length} ${t("common.actions").toLowerCase()}`,
      impact: t("history.rollbackAllImpact"),
      risk: "attention",
      backupSupported: false,
      requiresAdmin: true,
      confirmLabel: t("history.undoAll"),
    });
    if (!result.confirmed) return;
    setBusy("all");
    try {
      await api.rollbackAll();
      toast.success(t("history.undoAll"), t("common.success"));
      await load();
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setBusy(null);
    }
  };

  const createRestorePoint = async () => {
    const result = await confirm({
      title: t("history.restorePoint"),
      description: t("history.restorePointDesc"),
      impact: t("history.restoreImpact"),
      risk: "attention",
      backupSupported: false,
      requiresAdmin: true,
      confirmLabel: t("history.restorePoint"),
    });
    if (!result.confirmed) return;
    setBusy("restore");
    try {
      const output = await api.createRestorePoint(t("history.restoreLabel"));
      toast.success(t("history.restorePoint"), output.output);
      await load();
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setBusy(null);
    }
  };

  const filters: Filter[] = ["all", "undoable", "system", "security", "cleanup", "network"];

  return (
    <div className="reveal mx-auto w-full max-w-[1420px]">
      <PageHeader
        eyebrow={t("nav.history")}
        title={t("history.title")}
        description={t("history.subtitle")}
        action={
          <div className="flex items-center gap-2">
            <Button
              variant="secondary"
              size="sm"
              icon={<RotateCcw size={13} />}
              onClick={() => void rollbackAll()}
              loading={busy === "all"}
              disabled={!entries.some((item) => item.undoable && !item.undone)}
            >
              {t("history.undoAll")}
            </Button>
            <Button
              variant="primary"
              size="sm"
              icon={<ShieldCheck size={13} />}
              loading={busy === "restore"}
              onClick={() => void createRestorePoint()}
            >
              {t("history.restorePoint")}
            </Button>
          </div>
        }
      />

      <div className="grid grid-cols-12 gap-4">
        <Card className="col-span-9">
          <CardHeader
            title={t("history.title")}
            icon={<History size={14} />}
            action={<Badge tone="neutral">{filtered.length}</Badge>}
          />
          <div className="flex items-center gap-1 border-b border-[var(--border)] px-3 py-2">
            {filters.map((item) => (
              <button
                key={item}
                type="button"
                className="tab"
                data-active={filter === item}
                onClick={() => setFilter(item)}
              >
                {t(`history.filter.${item}`)}
              </button>
            ))}
          </div>
          <div className="p-3">
            {loading ? (
              <div className="space-y-2">
                <div className="skeleton h-16 w-full" />
                <div className="skeleton h-16 w-full" />
                <div className="skeleton h-16 w-full" />
              </div>
            ) : filtered.length === 0 ? (
              <EmptyState icon={<Clock3 size={18} />} title={t("history.empty")} />
            ) : (
              <div className="space-y-2">
                {filtered.map((entry) => (
                  <div
                    key={entry.id}
                    className={cn(
                      "rounded-[9px] border p-3",
                      entry.undone
                        ? "border-[var(--border)] bg-[var(--bg-elevated)] opacity-60"
                        : "border-[var(--border)] bg-[var(--bg-elevated)]",
                    )}
                  >
                    <div className="flex items-start justify-between gap-3">
                      <div className="flex min-w-0 items-start gap-2.5">
                        <div
                          className={cn(
                            "mt-0.5 grid h-7 w-7 flex-none place-items-center rounded-[7px]",
                            entry.undone
                              ? "bg-[var(--panel-3)] text-[var(--faint)]"
                              : "bg-[var(--panel-2)] text-[var(--accent)]",
                          )}
                        >
                          {entry.undone ? (
                            <Undo2 size={13} />
                          ) : (
                            <History size={13} />
                          )}
                        </div>
                        <div className="min-w-0">
                          <div className="flex flex-wrap items-center gap-2">
                            <span className="text-[12px] font-semibold text-[var(--text)]">
                              {t(entry.operation)}
                            </span>
                            <RiskBadge level={entry.risk} />
                            {entry.undone && (
                              <Badge tone="neutral">{t("history.undone")}</Badge>
                            )}
                          </div>
                          <div className="mt-0.5 text-[10px] text-[var(--muted)]">
                            {formatDate(entry.timestamp, language)} ·{" "}
                            {entry.category}
                          </div>
                          {entry.details.length > 0 && (
                            <div className="mt-1.5 flex flex-wrap gap-1">
                              {entry.details.map((detail) => (
                                <span
                                  key={detail}
                                  className="rounded-[4px] border border-[var(--border)] bg-[var(--panel)] px-1.5 py-0.5 text-[9px] text-[var(--faint)]"
                                >
                                  {detail}
                                </span>
                              ))}
                            </div>
                          )}
                        </div>
                      </div>
                      <div className="flex flex-none items-center gap-2">
                        {entry.undoable && !entry.undone ? (
                          <Button
                            size="sm"
                            variant="secondary"
                            icon={<Undo2 size={12} />}
                            loading={busy === entry.id}
                            disabled={busy !== null}
                            onClick={() => void rollback(entry)}
                          >
                            {t("history.undo")}
                          </Button>
                        ) : (
                          <span className="text-[9.5px] text-[var(--faint)]">
                            {entry.undone
                              ? t("history.undone")
                              : t("history.notUndoable")}
                          </span>
                        )}
                      </div>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        </Card>

        <div className="col-span-3 space-y-4">
          <Card>
            <CardHeader
              title={t("history.undoAll")}
              icon={<Undo2 size={14} />}
            />
            <div className="p-4">
              <div className="section-label mb-2">
                {t("history.filter.undoable")}
              </div>
              <div className="numeric text-[26px] font-semibold">
                {entries.filter((item) => item.undoable && !item.undone).length}
              </div>
              <p className="mt-1 text-[10.5px] leading-[1.55] text-[var(--muted)]">
                {t("history.rollbackAllImpact")}
              </p>
              <Button
                variant="secondary"
                className="mt-3 w-full"
                icon={<Undo2 size={13} />}
                onClick={() => void rollbackAll()}
                loading={busy === "all"}
                disabled={!entries.some((item) => item.undoable && !item.undone)}
              >
                {t("history.undoAll")}
              </Button>
            </div>
          </Card>

          <InlineNotice
            tone="warning"
            icon={<AlertTriangle size={14} />}
            title={t("history.notUndoable")}
          >
            {t("opt.cleanImpact")}
          </InlineNotice>

          <Card className="p-4">
            <div className="flex items-start gap-2">
              <CheckCircle2
                size={14}
                className="mt-0.5 flex-none text-[var(--success)]"
              />
              <div className="text-[10.5px] leading-[1.55] text-[var(--muted)]">
                {t("history.rollbackImpact")}
              </div>
            </div>
          </Card>
        </div>
      </div>
    </div>
  );
}
