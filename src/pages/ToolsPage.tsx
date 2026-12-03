import { useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Cpu,
  FileCheck2,
  KeyRound,
  ListTree,
  Play,
  Power,
  RefreshCcw,
  RotateCcw,
  Search,
  ShieldCheck,
  Square,
  TerminalSquare,
  Wrench,
} from "lucide-react";
import { api, normalizeError } from "../lib/api";
import { useI18n } from "../lib/i18n";
import type {
  StartupItem,
  ToolResult,
  WindowsService,
} from "../lib/types";
import { cn } from "../lib/utils";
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
  Toggle,
} from "../components/ui";

type ToolId = "activation" | "sfc" | "dism" | "update";
type Tab = "repair" | "startup" | "services";

const toolMeta: Record<
  ToolId,
  { icon: ReactNode; risk: "safe" | "attention" | "critical" }
> = {
  activation: { icon: <KeyRound size={17} />, risk: "safe" },
  sfc: { icon: <FileCheck2 size={17} />, risk: "attention" },
  dism: { icon: <Wrench size={17} />, risk: "attention" },
  update: { icon: <RefreshCcw size={17} />, risk: "safe" },
};

export function ToolsPage() {
  const { t } = useI18n();
  const { confirm } = useConfirm();
  const toast = useToast();
  const [tab, setTab] = useState<Tab>("repair");
  const [running, setRunning] = useState<ToolId | null>(null);
  const [result, setResult] = useState<ToolResult | null>(null);
  const [startup, setStartup] = useState<StartupItem[]>([]);
  const [startupLoading, setStartupLoading] = useState(false);
  const [startupBusy, setStartupBusy] = useState<string | null>(null);
  const [services, setServices] = useState<WindowsService[]>([]);
  const [servicesLoading, setServicesLoading] = useState(false);
  const [serviceBusy, setServiceBusy] = useState<string | null>(null);
  const [serviceSearch, setServiceSearch] = useState("");

  const loadStartup = async () => {
    setStartupLoading(true);
    try {
      setStartup(await api.startupItems());
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setStartupLoading(false);
    }
  };

  const loadServices = async () => {
    setServicesLoading(true);
    try {
      setServices(await api.services());
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setServicesLoading(false);
    }
  };

  useEffect(() => {
    if (tab === "startup" && startup.length === 0) void loadStartup();
    if (tab === "services" && services.length === 0) void loadServices();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tab]);

  const filteredServices = useMemo(() => {
    const query = serviceSearch.trim().toLowerCase();
    const list = query
      ? services.filter(
          (service) =>
            service.display_name.toLowerCase().includes(query) ||
            service.name.toLowerCase().includes(query),
        )
      : services;
    return list.slice(0, 120);
  }, [services, serviceSearch]);

  const runTool = async (id: ToolId) => {
    const titles: Record<ToolId, string> = {
      activation: t("tools.activation"),
      sfc: t("tools.sfc"),
      dism: t("tools.dism"),
      update: t("tools.update"),
    };
    const result = await confirm({
      title: titles[id],
      description: t(`tools.${id}Desc`),
      impact:
        id === "activation"
          ? t("tools.activationImpact")
          : t("tools.toolImpact"),
      risk: toolMeta[id].risk,
      backupSupported: false,
      requiresAdmin: id !== "activation" && id !== "update",
      confirmLabel: t("tools.run"),
    });
    if (!result.confirmed) return;
    setRunning(id);
    setResult(null);
    try {
      const output = await api.runTool(id);
      setResult(output);
      toast.success(titles[id], t("common.success"));
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setRunning(null);
    }
  };

  const toggleStartup = async (item: StartupItem, enabled: boolean) => {
    const result = await confirm({
      title: item.name,
      description: t("tools.startupWarning"),
      impact: t("tools.startupImpact"),
      risk: "attention",
      backupSupported: false,
      requiresAdmin: item.location.toLowerCase().includes("hklm"),
      confirmLabel: enabled ? t("opt.enable") : t("opt.disable"),
    });
    if (!result.confirmed) return;
    setStartupBusy(`${item.name}-${item.location}`);
    try {
      await api.setStartupItem(item.name, item.location, enabled);
      toast.success(item.name, t("common.success"));
      await loadStartup();
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setStartupBusy(null);
    }
  };

  const controlService = async (
    service: WindowsService,
    action: "start" | "stop" | "restart",
  ) => {
    const labels = {
      start: t("tools.serviceStart"),
      stop: t("tools.serviceStop"),
      restart: t("tools.serviceRestart"),
    };
    const result = await confirm({
      title: `${labels[action]} — ${service.display_name}`,
      description: service.description || service.name,
      impact: t("tools.serviceWarning"),
      risk: action === "stop" ? "attention" : "safe",
      backupSupported: false,
      requiresAdmin: true,
      confirmLabel: labels[action],
    });
    if (!result.confirmed) return;
    setServiceBusy(`${service.name}-${action}`);
    try {
      await api.setService(service.name, action);
      toast.success(labels[action], t("common.success"));
      await loadServices();
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setServiceBusy(null);
    }
  };

  const setServiceStartup = async (
    service: WindowsService,
    startupType: string,
  ) => {
    const result = await confirm({
      title: `${service.display_name} — ${startupType}`,
      description: t("tools.serviceWarning"),
      impact: t("tools.serviceImpact"),
      risk: startupType === "Disabled" ? "attention" : "safe",
      backupSupported: false,
      requiresAdmin: true,
      confirmLabel: t("common.apply"),
    });
    if (!result.confirmed) return;
    setServiceBusy(`${service.name}-startup`);
    try {
      await api.setServiceStartup(service.name, startupType);
      toast.success(t("common.success"), service.display_name);
      await loadServices();
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setServiceBusy(null);
    }
  };

  const tools: ToolId[] = ["activation", "sfc", "dism", "update"];

  return (
    <div className="reveal mx-auto w-full max-w-[1420px]">
      <PageHeader
        eyebrow={t("nav.tools")}
        title={t("tools.title")}
        description={t("tools.subtitle")}
        action={
          <div className="flex items-center gap-1 rounded-[9px] border border-[var(--border)] bg-[var(--panel)] p-1">
            <button
              type="button"
              className="tab"
              data-active={tab === "repair"}
              onClick={() => setTab("repair")}
            >
              <TerminalSquare size={13} />
              {t("nav.tools")}
            </button>
            <button
              type="button"
              className="tab"
              data-active={tab === "startup"}
              onClick={() => setTab("startup")}
            >
              <ListTree size={13} />
              {t("tools.startup")}
            </button>
            <button
              type="button"
              className="tab"
              data-active={tab === "services"}
              onClick={() => setTab("services")}
            >
              <Cpu size={13} />
              {t("tools.services")}
            </button>
          </div>
        }
      />

      {tab === "repair" && (
        <div className="grid grid-cols-12 gap-4">
          <div className="col-span-8 space-y-4">
            <div className="grid grid-cols-2 gap-3">
              {tools.map((id) => (
                <Card key={id} className="p-4">
                  <div className="flex items-start justify-between">
                    <div className="flex items-start gap-2.5">
                      <div className="grid h-9 w-9 place-items-center rounded-[9px] border border-[var(--border)] bg-[var(--panel-2)] text-[var(--accent)]">
                        {toolMeta[id].icon}
                      </div>
                      <div>
                        <div className="flex items-center gap-2">
                          <span className="text-[12px] font-semibold text-[var(--text)]">
                            {t(`tools.${id}`)}
                          </span>
                          {toolMeta[id].risk !== "safe" && (
                            <Badge tone="warning">{t("risk.attention")}</Badge>
                          )}
                        </div>
                        <p className="mt-1 max-w-[270px] text-[10.5px] leading-[1.5] text-[var(--muted)]">
                          {t(`tools.${id}Desc`)}
                        </p>
                      </div>
                    </div>
                  </div>
                  <Button
                    variant="secondary"
                    size="sm"
                    className="mt-3 w-full"
                    icon={<Play size={12} />}
                    loading={running === id}
                    disabled={running !== null}
                    onClick={() => void runTool(id)}
                  >
                    {running === id ? t("tools.running") : t("tools.run")}
                  </Button>
                </Card>
              ))}
            </div>

            {result && (
              <Card>
                <CardHeader
                  title={result.title}
                  description={`${t("common.duration")}: ${(result.duration_ms / 1000).toFixed(1)} sn`}
                  icon={<CheckCircle2 size={14} />}
                  action={
                    <Badge tone={result.success ? "success" : "danger"}>
                      {result.success ? t("common.success") : t("common.error")}
                    </Badge>
                  }
                />
                <pre className="scroll-area max-h-[310px] whitespace-pre-wrap break-words px-4 py-3 font-mono text-[10.5px] leading-[1.6] text-[var(--text-soft)]">
                  {result.output || t("common.noData")}
                </pre>
              </Card>
            )}
          </div>

          <div className="col-span-4 space-y-4">
            <Card>
              <CardHeader
                title={t("risk.attention")}
                icon={<AlertTriangle size={14} />}
              />
              <div className="space-y-2 p-3">
                <InlineNotice
                  tone="warning"
                  icon={<ShieldCheck size={13} />}
                >
                  {t("tools.toolImpact")}
                </InlineNotice>
                <InlineNotice tone="info" icon={<RefreshCcw size={13} />}>
                  {t("tools.updateDesc")}
                </InlineNotice>
              </div>
            </Card>
            <Card className="p-3.5">
              <div className="section-label mb-2">{t("common.details")}</div>
              <div className="space-y-2 text-[10.5px] leading-[1.55] text-[var(--muted)]">
                <InfoLine label="SFC" value="sfc /scannow" />
                <InfoLine label="DISM" value="DISM /Online /Cleanup-Image /RestoreHealth" />
                <InfoLine label="Activation" value="Software Licensing Service" />
              </div>
            </Card>
          </div>
        </div>
      )}

      {tab === "startup" && (
        <Card>
          <CardHeader
            title={t("tools.startupTitle")}
            description={t("tools.startupDesc")}
            icon={<ListTree size={14} />}
            action={
              <div className="flex items-center gap-2">
                <Badge tone="neutral">{startup.length}</Badge>
                <Button
                  size="sm"
                  variant="ghost"
                  icon={<RefreshCcw size={12} />}
                  onClick={() => void loadStartup()}
                >
                  {t("common.refresh")}
                </Button>
              </div>
            }
          />
          <div className="p-3">
            {startupLoading ? (
              <div className="space-y-2">
                <div className="skeleton h-11 w-full" />
                <div className="skeleton h-11 w-full" />
                <div className="skeleton h-11 w-full" />
              </div>
            ) : startup.length === 0 ? (
              <EmptyState
                icon={<ListTree size={17} />}
                title={t("common.noData")}
              />
            ) : (
              <div className="table-shell">
                <table>
                  <thead>
                    <tr>
                      <th>{t("tools.startup")}</th>
                      <th>{t("tools.command")}</th>
                      <th>{t("tools.location")}</th>
                      <th>{t("common.status")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {startup.map((item) => (
                      <tr key={`${item.name}-${item.location}`}>
                        <td>
                          <div className="font-medium !text-[var(--text)]">
                            {item.name}
                          </div>
                          <div className="text-[9px] text-[var(--faint)]">
                            {item.scope === "user"
                              ? t("tools.user")
                              : t("tools.machine")}
                          </div>
                        </td>
                        <td>
                          <div className="max-w-[330px] truncate font-mono text-[9.5px] text-[var(--muted)]">
                            {item.command}
                          </div>
                        </td>
                        <td>{item.location}</td>
                        <td>
                          <Toggle
                            label={item.name}
                            checked={item.enabled}
                            disabled={startupBusy === `${item.name}-${item.location}`}
                            onChange={(value) =>
                              void toggleStartup(item, value)
                            }
                          />
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        </Card>
      )}

      {tab === "services" && (
        <Card>
          <CardHeader
            title={t("tools.servicesTitle")}
            description={t("tools.servicesDesc")}
            icon={<Cpu size={14} />}
            action={
              <div className="flex items-center gap-2">
                <div className="relative">
                  <Search
                    size={12}
                    className="absolute left-2.5 top-1/2 -translate-y-1/2 text-[var(--faint)]"
                  />
                  <input
                    className="input !h-8 w-[220px] !pl-8 text-[11px]"
                    placeholder={t("common.search")}
                    value={serviceSearch}
                    onChange={(event) => setServiceSearch(event.target.value)}
                  />
                </div>
                <Button
                  size="sm"
                  variant="ghost"
                  icon={<RefreshCcw size={12} />}
                  onClick={() => void loadServices()}
                >
                  {t("common.refresh")}
                </Button>
              </div>
            }
          />
          <div className="p-3">
            {servicesLoading ? (
              <div className="space-y-2">
                <div className="skeleton h-11 w-full" />
                <div className="skeleton h-11 w-full" />
                <div className="skeleton h-11 w-full" />
              </div>
            ) : filteredServices.length === 0 ? (
              <EmptyState icon={<Cpu size={17} />} title={t("common.noData")} />
            ) : (
              <div className="table-shell">
                <table>
                  <thead>
                    <tr>
                      <th>{t("tools.services")}</th>
                      <th>{t("common.status")}</th>
                      <th>{t("tools.startupType")}</th>
                      <th className="w-[160px]">{t("common.actions")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {filteredServices.map((service) => (
                      <tr key={service.name}>
                        <td>
                          <div className="font-medium !text-[var(--text)]">
                            {service.display_name}
                          </div>
                          <div className="font-mono text-[9px] text-[var(--faint)]">
                            {service.name}
                          </div>
                        </td>
                        <td>
                          <Badge
                            tone={
                              service.status === "Running" ? "success" : "neutral"
                            }
                          >
                            {service.status}
                          </Badge>
                        </td>
                        <td>
                          <select
                            className="input !h-7 !w-[130px] text-[10px]"
                            value={service.startup_type}
                            disabled={serviceBusy !== null}
                            onChange={(event) =>
                              void setServiceStartup(
                                service,
                                event.target.value,
                              )
                            }
                          >
                            <option value="Automatic">Automatic</option>
                            <option value="Manual">Manual</option>
                            <option value="Disabled">Disabled</option>
                            <option value="AutomaticDelayedStart">
                              Delayed
                            </option>
                          </select>
                        </td>
                        <td>
                          <div className="flex items-center gap-1">
                            {service.status === "Running" ? (
                              <button
                                type="button"
                                title={t("tools.serviceStop")}
                                disabled={serviceBusy !== null}
                                className="grid h-7 w-7 place-items-center rounded-[6px] text-[var(--muted)] hover:bg-[var(--danger-soft)] hover:text-[var(--danger)] disabled:opacity-40"
                                onClick={() =>
                                  void controlService(service, "stop")
                                }
                              >
                                {serviceBusy === `${service.name}-stop` ? (
                                  <span className="spinner" />
                                ) : (
                                  <Square size={11} />
                                )}
                              </button>
                            ) : (
                              <button
                                type="button"
                                title={t("tools.serviceStart")}
                                disabled={serviceBusy !== null}
                                className="grid h-7 w-7 place-items-center rounded-[6px] text-[var(--muted)] hover:bg-[var(--success-soft)] hover:text-[var(--success)] disabled:opacity-40"
                                onClick={() =>
                                  void controlService(service, "start")
                                }
                              >
                                {serviceBusy === `${service.name}-start` ? (
                                  <span className="spinner" />
                                ) : (
                                  <Play size={11} />
                                )}
                              </button>
                            )}
                            <button
                              type="button"
                              title={t("tools.serviceRestart")}
                              disabled={serviceBusy !== null}
                              className="grid h-7 w-7 place-items-center rounded-[6px] text-[var(--muted)] hover:bg-[var(--panel-3)] hover:text-[var(--text)] disabled:opacity-40"
                              onClick={() =>
                                void controlService(service, "restart")
                              }
                            >
                              {serviceBusy === `${service.name}-restart` ? (
                                <span className="spinner" />
                              ) : (
                                <RotateCcw size={11} />
                              )}
                            </button>
                          </div>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        </Card>
      )}
    </div>
  );
}

function InfoLine({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex items-start justify-between gap-3">
      <span className="text-[var(--faint)]">{label}</span>
      <span className="max-w-[200px] truncate text-right font-mono text-[9px] text-[var(--text-soft)]">
        {value}
      </span>
    </div>
  );
}
