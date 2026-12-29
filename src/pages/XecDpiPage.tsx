import { useCallback, useEffect, useState } from "react";
import {
  Activity,
  AlertTriangle,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  ExternalLink,
  Network,
  RefreshCcw,
  RotateCw,
  ShieldAlert,
  ShieldCheck,
  XCircle,
} from "lucide-react";
import { api, normalizeError } from "../lib/api";
import { useApp } from "../lib/app-context";
import { useI18n } from "../lib/i18n";
import { isFeatureAllowed } from "../lib/profiles";
import type { EmydpiCheck, EmydpiStatus } from "../lib/types";
import { cn } from "../lib/utils";
import { useConfirm } from "../components/ConfirmProvider";
import { useToast } from "../components/ToastProvider";
import { Badge } from "../components/Badges";
import { Button, Card, InlineNotice, PageHeader, Toggle } from "../components/ui";

const EMYDPI_RELEASES_URL = "https://github.com/yigitislamoglu/EMYDPI/releases";

const SERVICE_OPTIONS = ["discord", "roblox", "wattpad"] as const;
type ServiceOption = (typeof SERVICE_OPTIONS)[number];

export function XecDpiPage() {
  const { t } = useI18n();
  const { preferences } = useApp();
  const showAdvanced = isFeatureAllowed(preferences.profile, "xecdi.advanced");
  const { confirm } = useConfirm();
  const toast = useToast();

  const [status, setStatus] = useState<EmydpiStatus | null>(null);
  const [checks, setChecks] = useState<EmydpiCheck[]>([]);
  const [selectedServices, setSelectedServices] = useState<ServiceOption[]>([
    "discord",
    "roblox",
    "wattpad",
  ]);
  const [method, setMethod] = useState<"automatic" | "manual">("automatic");
  const [advancedOpen, setAdvancedOpen] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);

  const loadStatus = useCallback(async () => {
    try {
      const next = await api.emydpiStatus();
      setStatus(next);
      setLoadError(null);
    } catch (error) {
      const normalized = normalizeError(error);
      setLoadError(normalized.detail || normalized.message || t("common.error"));
    }
  }, [t]);

  useEffect(() => {
    void loadStatus();
  }, [loadStatus]);

  const askConsent = useCallback(async () => {
    const result = await confirm({
      title: t("emydpi.consent_title"),
      description: t("emydpi.consent_body"),
      impact: t("emydpi.consent_body"),
      risk: "attention",
      backupSupported: false,
      requiresAdmin: true,
      acknowledgeLabel: t("common.confirm"),
    });
    return result.confirmed;
  }, [confirm, t]);

  const runAction = useCallback(
    async (
      key: "start" | "stop" | "restart",
      successTitleKey: string,
      failureKey: string,
      action: () => Promise<{ output: string }>,
    ) => {
      if (!(await askConsent())) return;
      setBusy(key);
      try {
        const result = await action();
        toast.success(t(successTitleKey), result.output);
      } catch (error) {
        const normalized = normalizeError(error);
        toast.error(
          t(failureKey),
          normalized.detail || normalized.message || t("common.error"),
        );
      } finally {
        setBusy(null);
        await loadStatus();
      }
    },
    [askConsent, loadStatus, t, toast],
  );

  const toggleService = async (checked: boolean) => {
    if (!status?.installed) return;
    if (checked) {
      await runAction("start", "emydpi.started", "emydpi.start_failed", () =>
        api.emydpiStart(true),
      );
    } else {
      await runAction("stop", "emydpi.stopped_title", "emydpi.stop_failed", () =>
        api.emydpiStop(true),
      );
    }
  };

  const restart = async () => {
    if (!status?.installed) return;
    await runAction("restart", "emydpi.restarted", "emydpi.restart_failed", () =>
      api.emydpiRestart(true),
    );
  };

  const runConnectivity = async () => {
    setBusy("connectivity");
    try {
      const result = await api.emydpiConnectivity();
      setChecks(result);
      toast.success(t("emydpi.connectivity_test"), t("emydpi.connectivity_test_desc"));
    } catch (error) {
      const normalized = normalizeError(error);
      toast.error(
        t("emydpi.connectivity_failed"),
        normalized.detail || normalized.message || t("common.error"),
      );
    } finally {
      setBusy(null);
    }
  };

  const toggleServiceOption = (service: ServiceOption) => {
    setSelectedServices((current) =>
      current.includes(service)
        ? current.filter((item) => item !== service)
        : [...current, service],
    );
  };

  const installed = Boolean(status?.installed);
  const running = Boolean(status?.service_running);
  const isAdmin = Boolean(status?.is_admin);
  const port443Kind = status?.port443_kind ?? "free";
  const visibleChecks = checks.filter(
    (check) =>
      check.id === "general" ||
      selectedServices.includes(check.id as ServiceOption),
  );

  const port443Tone =
    port443Kind === "foreign"
      ? "warning"
      : port443Kind === "own"
        ? "success"
        : "info";

  const targetLabel = (id: string) => {
    switch (id) {
      case "general":
        return t("emydpi.target_general");
      case "discord":
        return t("emydpi.target_discord");
      case "roblox":
        return t("emydpi.target_roblox");
      case "wattpad":
        return t("emydpi.target_wattpad");
      default:
        return id;
    }
  };

  return (
    <div className="mx-auto w-full max-w-3xl space-y-4">
      <PageHeader
        eyebrow={t("nav.xecdi")}
        title={t("emydpi.title")}
        description={t("emydpi.description")}
        action={
          <Button
            variant="secondary"
            size="sm"
            icon={<RefreshCcw size={14} />}
            onClick={() => void loadStatus()}
            disabled={busy !== null}
          >
            {t("emydpi.refresh")}
          </Button>
        }
      />

      {loadError && (
        <InlineNotice tone="danger" icon={<AlertTriangle size={16} />} title={t("common.error")}>
          {loadError}
        </InlineNotice>
      )}

      {!isAdmin && (
        <InlineNotice tone="warning" icon={<ShieldAlert size={16} />}>
          {t("emydpi.admin_notice")}
        </InlineNotice>
      )}

      {!installed && (
        <InlineNotice tone="info" icon={<ExternalLink size={16} />} title={t("emydpi.official_guidance")}>
          <p className="text-[12px] leading-relaxed">
            {t("emydpi.official_guidance_desc")}
          </p>
          <a
            className="mt-2 inline-flex items-center gap-1.5 text-[12px] font-semibold underline"
            href={EMYDPI_RELEASES_URL}
            target="_blank"
            rel="noopener noreferrer"
          >
            <ExternalLink size={12} />
            {t("emydpi.open_releases")}
          </a>
        </InlineNotice>
      )}

      <Card className="p-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div
              className={cn(
                "grid h-9 w-9 place-items-center rounded-[9px] border",
                running
                  ? "border-[color-mix(in_srgb,var(--success)_28%,transparent)] bg-[var(--success-soft)] text-[var(--success)]"
                  : "border-[var(--border)] bg-[var(--panel-2)] text-[var(--muted)]",
              )}
            >
              {running ? <ShieldCheck size={18} /> : <ShieldAlert size={18} />}
            </div>
            <div>
              <div className="flex items-center gap-2">
                <span className="font-display text-[14px] font-semibold text-[var(--text)]">
                  {t("emydpi.service_status")}
                </span>
                <Badge tone={installed ? (running ? "success" : "neutral") : "warning"}>
                  {installed
                    ? running
                      ? t("emydpi.running")
                      : t("emydpi.stopped")
                    : t("emydpi.status_not_installed")}
                </Badge>
              </div>
              <p className="mt-0.5 text-[11.5px] text-[var(--muted)]">
                {status?.service_name || "EMYDPIProxy"} ·{" "}
                {status?.installed
                  ? status.service_state || t("emydpi.unknown")
                  : t("emydpi.status_not_installed")}
              </p>
            </div>
          </div>
          <div className="flex items-center gap-2">
            <Toggle
              checked={running}
              onChange={(checked) => void toggleService(checked)}
              disabled={!installed || busy !== null}
              label={running ? t("emydpi.disable") : t("emydpi.enable")}
            />
            <Button
              variant="secondary"
              size="sm"
              icon={<RotateCw size={14} />}
              onClick={() => void restart()}
              disabled={!installed || busy !== null}
              loading={busy === "restart"}
            >
              {t("emydpi.restart")}
            </Button>
          </div>
        </div>

        {busy && (
          <p className="mt-3 text-[11.5px] text-[var(--muted)]">{t("emydpi.busy")}</p>
        )}
      </Card>

      <InlineNotice
        tone={port443Tone}
        icon={
          port443Kind === "foreign" ? (
            <AlertTriangle size={16} />
          ) : port443Kind === "own" ? (
            <CheckCircle2 size={16} />
          ) : (
            <Network size={16} />
          )
        }
        title={`${t("emydpi.port443_status")}: ${t(`emydpi.port443_${port443Kind}`)}`}
      >
        {status?.port443_busy_by && (
          <p className="text-[12px] leading-relaxed">
            {t("emydpi.port443_busy_by")}: {status.port443_busy_by}
          </p>
        )}
        {port443Kind === "foreign" && (
          <p className="mt-1 text-[12px] leading-relaxed font-medium">
            {t("emydpi.port443_conflict_warning")}
          </p>
        )}
        {port443Kind === "own_stale" && (
          <p className="mt-1 text-[12px] leading-relaxed">
            {t("emydpi.port443_own_stale_note")}
          </p>
        )}
      </InlineNotice>

      <Card className="p-4">
        <div className="mb-3 flex items-center gap-2">
          <Activity size={15} className="text-[var(--accent)]" />
          <h3 className="font-display text-[13.5px] font-semibold text-[var(--text)]">
            {t("emydpi.services")}
          </h3>
        </div>
        <p className="mb-3 text-[11.5px] text-[var(--muted)]">
          {t("emydpi.services_desc")}
        </p>
        <div className="flex flex-wrap gap-2">
          {SERVICE_OPTIONS.map((service) => {
            const active = selectedServices.includes(service);
            return (
              <button
                key={service}
                type="button"
                aria-pressed={active}
                onClick={() => toggleServiceOption(service)}
                className={cn(
                  "btn btn-sm",
                  active ? "btn-primary" : "btn-secondary",
                )}
              >
                {t(`emydpi.service_${service}`)}
              </button>
            );
          })}
        </div>

        <div className="mt-4 grid gap-1 sm:grid-cols-[160px,1fr] sm:items-center">
          <label
            htmlFor="emydpi-method"
            className="text-[12px] font-semibold text-[var(--text)]"
          >
            {t("emydpi.method")}
          </label>
          <select
            id="emydpi-method"
            value={method}
            onChange={(event) =>
              setMethod(event.target.value === "manual" ? "manual" : "automatic")
            }
            className="rounded-[7px] border border-[var(--border)] bg-[var(--panel-2)] px-2.5 py-1.5 text-[12px] text-[var(--text)]"
          >
            <option value="automatic">{t("emydpi.method_automatic")}</option>
            <option value="manual">{t("emydpi.method_manual")}</option>
          </select>
          <p className="text-[11.5px] text-[var(--muted)] sm:col-start-2">
            {t("emydpi.method_desc")}
          </p>
        </div>
      </Card>

      <Card className="p-4">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div>
            <div className="flex items-center gap-2">
              <Network size={15} className="text-[var(--accent)]" />
              <h3 className="font-display text-[13.5px] font-semibold text-[var(--text)]">
                {t("emydpi.connectivity_test")}
              </h3>
            </div>
            <p className="mt-1 text-[11.5px] text-[var(--muted)]">
              {t("emydpi.connectivity_test_desc")}
            </p>
          </div>
          <Button
            variant="secondary"
            size="sm"
            icon={<Activity size={14} />}
            onClick={() => void runConnectivity()}
            loading={busy === "connectivity"}
            disabled={busy !== null}
          >
            {t("emydpi.connectivity_test")}
          </Button>
        </div>

        <div className="mt-3 space-y-2">
          {visibleChecks.length === 0 ? (
            <p className="text-[11.5px] text-[var(--muted)]">
              {t("emydpi.no_checks")}
            </p>
          ) : (
            visibleChecks.map((check) => (
              <div
                key={check.id}
                className="flex items-center justify-between gap-3 rounded-[8px] border border-[var(--border)] bg-[var(--panel-2)] px-3 py-2"
              >
                <div className="flex min-w-0 items-center gap-2">
                  {check.ok ? (
                    <CheckCircle2
                      size={14}
                      className="flex-none text-[var(--success)]"
                    />
                  ) : (
                    <XCircle
                      size={14}
                      className="flex-none text-[var(--danger)]"
                    />
                  )}
                  <div className="min-w-0">
                    <div className="truncate text-[12px] font-semibold text-[var(--text)]">
                      {targetLabel(check.id)}
                    </div>
                    {check.detail && (
                      <div className="truncate text-[10.5px] text-[var(--muted)]">
                        {check.detail}
                      </div>
                    )}
                  </div>
                </div>
                <div className="flex flex-none items-center gap-2">
                  <Badge tone={check.ok ? "success" : "danger"}>
                    {check.status}
                  </Badge>
                  <span className="text-[10.5px] text-[var(--muted)]">
                    {check.latency_ms} ms
                  </span>
                </div>
              </div>
            ))
          )}
        </div>
      </Card>

      {showAdvanced && (
        <Card className="p-4">
          <button
            type="button"
            onClick={() => setAdvancedOpen((value) => !value)}
            className="flex w-full items-center justify-between gap-2 text-left"
          >
            <span className="font-display text-[13px] font-semibold text-[var(--text)]">
              {t("emydpi.advanced")}
            </span>
            {advancedOpen ? (
              <ChevronDown size={15} className="text-[var(--muted)]" />
            ) : (
              <ChevronRight size={15} className="text-[var(--muted)]" />
            )}
          </button>

          {advancedOpen && (
            <div className="mt-3 space-y-1.5 border-t border-[var(--border)] pt-3 text-[11.5px]">
              <div className="flex justify-between gap-3">
                <span className="text-[var(--muted)]">{t("emydpi.service_name")}</span>
                <span className="text-right text-[var(--text)]">
                  {status?.service_name || "EMYDPIProxy"}
                </span>
              </div>
              <div className="flex justify-between gap-3">
                <span className="text-[var(--muted)]">{t("emydpi.service_state")}</span>
                <span className="text-right text-[var(--text)]">
                  {status?.service_state || t("emydpi.unknown")}
                </span>
              </div>
              <div className="flex justify-between gap-3">
                <span className="text-[var(--muted)]">{t("emydpi.service_pid")}</span>
                <span className="text-right text-[var(--text)]">
                  {status?.service_pid ?? t("emydpi.none")}
                </span>
              </div>
              <div className="flex justify-between gap-3">
                <span className="text-[var(--muted)]">{t("emydpi.install_dir")}</span>
                <span className="break-all text-right text-[var(--text)]">
                  {status?.install_dir || t("emydpi.none")}
                </span>
              </div>
              <div className="flex justify-between gap-3">
                <span className="text-[var(--muted)]">{t("emydpi.port443_busy_by")}</span>
                <span className="break-all text-right text-[var(--text)]">
                  {status?.port443_busy_by || t("emydpi.none")}
                </span>
              </div>
              <div className="flex justify-between gap-3">
                <span className="text-[var(--muted)]">{t("emydpi.port443_kind")}</span>
                <span className="text-right text-[var(--text)]">
                  {status?.port443_kind || "free"}
                </span>
              </div>
              {(status?.services ?? []).length > 0 && (
                <div className="pt-1">
                  <div className="mb-1 text-[var(--muted)]">{t("emydpi.services")}</div>
                  <ul className="space-y-1">
                    {status!.services.map((service) => (
                      <li
                        key={service.name}
                        className="rounded-[6px] border border-[var(--border)] bg-[var(--panel-2)] px-2 py-1 text-[10.5px] text-[var(--text)]"
                      >
                        {service.name} · {service.state}
                        {service.pid ? ` · PID ${service.pid}` : ""}
                        {service.path ? ` · ${service.path}` : ""}
                      </li>
                    ))}
                  </ul>
                </div>
              )}
              <div className="pt-2">
                <a
                  className="inline-flex items-center gap-1.5 text-[11.5px] font-semibold text-[var(--accent)] underline"
                  href={EMYDPI_RELEASES_URL}
                  target="_blank"
                  rel="noopener noreferrer"
                >
                  <ExternalLink size={12} />
                  {t("emydpi.official_guidance")}
                </a>
              </div>
            </div>
          )}
        </Card>
      )}
    </div>
  );
}
