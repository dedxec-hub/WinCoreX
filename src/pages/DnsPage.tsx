import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import {
  Check,
  CheckCircle2,
  Cloud,
  Globe2,
  Info,
  Network,
  RotateCcw,
  Server,
  ShieldCheck,
  Wifi,
} from "lucide-react";
import { api, normalizeError } from "../lib/api";
import { useI18n } from "../lib/i18n";
import type { DnsInfo, DnsProvider } from "../lib/types";
import { useConfirm } from "../components/ConfirmProvider";
import { useToast } from "../components/ToastProvider";
import { Badge } from "../components/Badges";
import {
  Button,
  Card,
  CardHeader,
  EmptyState,
  InlineNotice,
  PageHeader,
} from "../components/ui";
import { cn } from "../lib/utils";

const providers: {
  id: DnsProvider;
  primary: string;
  secondary: string;
  icon: ReactNode;
  tone: string;
}[] = [
  {
    id: "google",
    primary: "8.8.8.8",
    secondary: "8.8.4.4",
    icon: <Globe2 size={16} />,
    tone: "text-[#5ea8f5]",
  },
  {
    id: "cloudflare",
    primary: "1.1.1.1",
    secondary: "1.0.0.1",
    icon: <Cloud size={16} />,
    tone: "text-[#f5a623]",
  },
  {
    id: "quad9",
    primary: "9.9.9.9",
    secondary: "149.112.112.112",
    icon: <ShieldCheck size={16} />,
    tone: "text-[#a78bfa]",
  },
  {
    id: "adguard",
    primary: "94.140.14.14",
    secondary: "94.140.15.15",
    icon: <ShieldCheck size={16} />,
    tone: "text-[#34d399]",
  },
  {
    id: "comodo",
    primary: "8.26.56.26",
    secondary: "8.20.247.20",
    icon: <Server size={16} />,
    tone: "text-[#fb7185]",
  },
  {
    id: "dhcp",
    primary: "DHCP",
    secondary: "—",
    icon: <Wifi size={16} />,
    tone: "text-[var(--muted)]",
  },
];

export function DnsPage() {
  const { t } = useI18n();
  const { confirm } = useConfirm();
  const toast = useToast();
  const [info, setInfo] = useState<DnsInfo | null>(null);
  const [selected, setSelected] = useState<DnsProvider>("cloudflare");
  const [loading, setLoading] = useState(true);
  const [applying, setApplying] = useState(false);
  const [restoring, setRestoring] = useState(false);

  const load = async () => {
    try {
      const data = await api.dnsInfo();
      setInfo(data);
      const servers = data.active_servers;
      const match = providers.find(
        (provider) =>
          provider.id !== "dhcp" &&
          servers.includes(provider.primary) &&
          servers.includes(provider.secondary),
      );
      if (match) setSelected(match.id);
      else if (data.interfaces.some((item) => item.dhcp)) setSelected("dhcp");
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

  const apply = async () => {
    const provider = providers.find((item) => item.id === selected);
    if (!provider) return;
    const result = await confirm({
      title: t("dns.apply"),
      description: `${t(`dns.${provider.id}`)} — ${provider.primary}${provider.secondary !== "—" ? `, ${provider.secondary}` : ""}`,
      impact: `${t("dns.impact")} ${t("dns.backupRequired")}`,
      risk: "attention",
      backupSupported: true,
      requiresAdmin: true,
      confirmLabel: t("dns.apply"),
    });
    if (!result.confirmed) return;
    setApplying(true);
    try {
      await api.setDns(selected, result.backup);
      toast.success(
        t("dns.applied", { provider: t(`dns.${selected}`) }),
        t("dns.appliedDetail"),
      );
      await load();
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setApplying(false);
    }
  };

  const restore = async () => {
    const result = await confirm({
      title: t("dns.restore"),
      description: t("dns.restoreDesc"),
      impact: t("dns.impact"),
      risk: "attention",
      backupSupported: false,
      requiresAdmin: true,
      confirmLabel: t("common.restore"),
    });
    if (!result.confirmed) return;
    setRestoring(true);
    try {
      await api.restoreDns();
      toast.success(t("dns.restore"), t("dns.appliedDetail"));
      await load();
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setRestoring(false);
    }
  };

  const currentServers = info?.active_servers ?? [];

  return (
    <div className="reveal mx-auto w-full max-w-[1420px]">
      <PageHeader
        eyebrow={t("nav.dns")}
        title={t("dns.title")}
        description={t("dns.subtitle")}
        action={
          <Button
            variant="secondary"
            size="sm"
            icon={<RotateCcw size={13} />}
            loading={restoring}
            onClick={() => void restore()}
          >
            {t("dns.restore")}
          </Button>
        }
      />

      <div className="grid grid-cols-12 gap-4">
        <div className="col-span-8 space-y-4">
          <Card>
            <CardHeader
              title={t("dns.chooseProvider")}
              description={t("dns.backupRequired")}
              icon={<Network size={14} />}
            />
            <div className="grid grid-cols-3 gap-2 p-3">
              {providers.map((provider) => {
                const active = selected === provider.id;
                return (
                  <button
                    key={provider.id}
                    type="button"
                    onClick={() => setSelected(provider.id)}
                    className={cn(
                      "relative flex flex-col items-start rounded-[9px] border p-3 text-left transition-all",
                      active
                        ? "border-[var(--accent-border)] bg-[var(--accent-soft)]"
                        : "border-[var(--border)] bg-[var(--bg-elevated)] hover:border-[var(--border-strong)]",
                    )}
                  >
                    {active && (
                      <span className="absolute right-2.5 top-2.5 grid h-4 w-4 place-items-center rounded-full bg-[var(--accent)] text-[#041312]">
                        <Check size={10} strokeWidth={3} />
                      </span>
                    )}
                    <span className={cn("mb-2", provider.tone)}>
                      {provider.icon}
                    </span>
                    <span className="text-[11.5px] font-semibold text-[var(--text)]">
                      {t(`dns.${provider.id}`)}
                    </span>
                    <span className="mt-0.5 text-[9.5px] leading-[1.45] text-[var(--muted)]">
                      {t(`dns.${provider.id}.desc`)}
                    </span>
                    <span className="numeric mt-2 text-[9px] text-[var(--faint)]">
                      {provider.primary}
                      {provider.secondary !== "—" && ` · ${provider.secondary}`}
                    </span>
                  </button>
                );
              })}
            </div>
            <div className="flex items-center justify-between border-t border-[var(--border)] px-4 py-3">
              <div className="text-[10.5px] text-[var(--muted)]">
                {t("dns.impact")}
              </div>
              <Button
                variant="primary"
                icon={<CheckCircle2 size={14} />}
                loading={applying}
                onClick={() => void apply()}
              >
                {t("dns.apply")}
              </Button>
            </div>
          </Card>

          <Card>
            <CardHeader
              title={t("dns.current")}
              icon={<Server size={14} />}
              action={<Badge tone="accent">{t("common.live")}</Badge>}
            />
            <div className="p-3">
              {loading ? (
                <div className="space-y-2">
                  <div className="skeleton h-14 w-full" />
                  <div className="skeleton h-14 w-full" />
                </div>
              ) : info?.interfaces.length ? (
                <div className="space-y-2">
                  {info.interfaces.map((adapter) => (
                    <div
                      key={adapter.name}
                      className="rounded-[8px] border border-[var(--border)] bg-[var(--bg-elevated)] px-3 py-2.5"
                    >
                      <div className="flex items-start justify-between gap-3">
                        <div className="min-w-0">
                          <div className="flex items-center gap-2">
                            <span className="text-[11.5px] font-semibold text-[var(--text)]">
                              {adapter.name}
                            </span>
                            <Badge tone={adapter.dhcp ? "neutral" : "accent"}>
                              {adapter.dhcp
                                ? t("dns.automatic")
                                : t("dns.manual")}
                            </Badge>
                          </div>
                          <div className="mt-0.5 truncate text-[10px] text-[var(--muted)]">
                            {adapter.description} · {adapter.status}
                          </div>
                        </div>
                        <div className="flex flex-wrap justify-end gap-1">
                          {adapter.dns.length > 0 ? (
                            adapter.dns.map((server) => (
                              <span
                                key={server}
                                className="numeric rounded-[5px] border border-[var(--border)] bg-[var(--panel)] px-1.5 py-0.5 text-[9.5px] text-[var(--text-soft)]"
                              >
                                {server}
                              </span>
                            ))
                          ) : (
                            <span className="text-[10px] text-[var(--faint)]">
                              DHCP
                            </span>
                          )}
                        </div>
                      </div>
                    </div>
                  ))}
                </div>
              ) : (
                <EmptyState
                  icon={<Wifi size={17} />}
                  title={t("common.noData")}
                />
              )}
            </div>
          </Card>
        </div>

        <div className="col-span-4 space-y-4">
          <Card>
            <CardHeader
              title={t("dns.current")}
              icon={<Globe2 size={14} />}
            />
            <div className="p-4">
              <div className="section-label mb-2">{t("dns.servers")}</div>
              {currentServers.length ? (
                <div className="flex flex-wrap gap-1.5">
                  {currentServers.map((server) => (
                    <span
                      key={server}
                      className="numeric rounded-[6px] border border-[var(--accent-border)] bg-[var(--accent-soft)] px-2 py-1 text-[11px] font-medium text-[var(--accent)]"
                    >
                      {server}
                    </span>
                  ))}
                </div>
              ) : (
                <div className="text-[11px] text-[var(--muted)]">
                  {t("dns.automatic")}
                </div>
              )}
              <div className="mt-4 grid grid-cols-2 gap-2">
                <div className="rounded-[7px] border border-[var(--border)] bg-[var(--bg-elevated)] px-2.5 py-2">
                  <div className="text-[9.5px] text-[var(--faint)]">
                    {t("dns.interface")}
                  </div>
                  <div className="numeric mt-0.5 text-[13px] font-semibold">
                    {info?.interfaces.length ?? 0}
                  </div>
                </div>
                <div className="rounded-[7px] border border-[var(--border)] bg-[var(--bg-elevated)] px-2.5 py-2">
                  <div className="text-[9.5px] text-[var(--faint)]">
                    {t("common.backup")}
                  </div>
                  <div className="mt-0.5 text-[11px] font-semibold text-[var(--success)]">
                    {t("common.recommended")}
                  </div>
                </div>
              </div>
            </div>
          </Card>

          <InlineNotice tone="info" icon={<Info size={14} />}>
            {t("dns.backupRequired")} {t("dns.restoreDesc")}
          </InlineNotice>

          <Card className="p-4">
            <div className="section-label mb-2.5">
              {t("common.details")}
            </div>
            <div className="space-y-2 text-[10.5px] leading-[1.55] text-[var(--muted)]">
              <div className="flex items-start gap-2">
                <CheckCircle2
                  size={13}
                  className="mt-0.5 flex-none text-[var(--success)]"
                />
                {t("dns.backupRequired")}
              </div>
              <div className="flex items-start gap-2">
                <CheckCircle2
                  size={13}
                  className="mt-0.5 flex-none text-[var(--success)]"
                />
                {t("dns.appliedDetail")}
              </div>
            </div>
          </Card>
        </div>
      </div>
    </div>
  );
}
