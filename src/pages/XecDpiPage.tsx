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
  RotateCcw,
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

const EMYDPI_DOWNLOAD_URL =
  "https://github.com/yigitislamoglu/EMYDPI/releases/download/v2.9.0/EMYDPI.zip";

const SERVICE_OPTIONS = ["discord", "roblox", "wattpad"] as const;
type ServiceOption = (typeof SERVICE_OPTIONS)[number];

export function XecDpiPage() {
  const { t } = useI18n();
  const { preferences, isAdmin } = useApp();
  const { confirm } = useConfirm();
  const toast = useToast();

  const [status, setStatus] = useState<EmydpiStatus | null>(null);
  const [checks, setChecks] = useState<EmydpiCheck[]>([]);
  const [showAdvanced, setShowAdvanced] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [selectedServices, setSelectedServices] = useState<Record<ServiceOption, boolean>>({
    discord: true,
    roblox: true,
    wattpad: true,
  });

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

  const port443Tone =
    status?.port443_kind === "foreign"
      ? "warning"
      : status?.port443_kind === "own"
        ? "success"
        : "info";

  const port443Kind = status?.port443_kind;

  const enabledServices = SERVICE_OPTIONS.filter((service) => selectedServices[service]);

  const toggleService = async (checked: boolean) => {
    if (!status?.installed) return;
    if (checked) {
      if (enabledServices.length === 0) {
        toast.error(t("emydpi.applyServicesError"), t("emydpi.selectAtLeastOne"));
        return;
      }
      const output = await api.emydpiStart(true, enabledServices);
      toast.success(t("emydpi.started"), output.output);
    } else {
      const output = await api.emydpiStop(true);
      toast.success(t("emydpi.stopped_title"), output.output);
    }
    await loadStatus();
  };

  const restart = async () => {
    if (!status?.installed) return;
    if (enabledServices.length === 0) {
      toast.error(t("emydpi.applyServicesError"), t("emydpi.selectAtLeastOne"));
      return;
    }
    const output = await api.emydpiRestart(true, enabledServices);
    toast.success(t("emydpi.restarted"), output.output);
    await loadStatus();
  };

  const applyServices = async () => {
    if (!status?.installed) return;
    if (enabledServices.length === 0) {
      toast.error(t("emydpi.applyServicesError"), t("emydpi.selectAtLeastOne"));
      return;
    }
    if (running) {
      const result = await confirm({
        title: t("emydpi.applyServices"),
        description: t("emydpi.applyServicesConfirm"),
        impact: t("emydpi.applyServicesConfirm"),
        risk: "attention",
        backupSupported: false,
        requiresAdmin: true,
        acknowledgeLabel: t("common.confirm"),
      });
      if (!result.confirmed) return;
    }
    setBusy("apply-services");
    try {
      const result = await api.setEmydpiServices(enabledServices);
      toast.success(
        t("emydpi.applyServicesSuccess"),
        `${t("emydpi.servicesApplied")}: ${result.services.join(", ")}`,
      );
      await loadStatus();
    } catch (error) {
      const normalized = normalizeError(error);
      toast.error(
        t("emydpi.applyServicesError"),
        normalized.detail || normalized.message || t("common.error"),
      );
    } finally {
      setBusy(null);
    }
  };

  const runConnectivity = async () => {
    if (!status?.installed) return;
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

  const installed = Boolean(status?.installed);
  const running = installed && Boolean(status?.service_running);

  // Title based on EMYDPI state
  const titleEmydpi = !installed
    ? t("emydpi.status_not_installed")
    : running
      ? t("emydpi.running")
      : t("emydpi.stopped");

  return (
    <div className="mx-auto w-full max-w-3xl space-y-4">
      <PageHeader
        eyebrow={t("nav.xecdi")}
        title={titleEmydpi}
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
        <InlineNotice tone="warning" icon={<AlertTriangle size={16} />} title={t("emydpi.not_installed_title")}>
          <p className="text-[12px] leading-relaxed">
            {t("emydpi.not_installed_desc")}
          </p>
          <a
            className="mt-2 inline-flex items-center gap-1.5 rounded-[7px] bg-[var(--accent)] px-3 py-1.5 text-[12px] font-semibold text-[#041312] transition-opacity hover:opacity-90"
            href={EMYDPI_DOWNLOAD_URL}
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

      {installed && (
      <InlineNotice
        tone={port443Tone}
        icon={
          port443Kind === "foreign"
            ? <AlertTriangle size={16} />
            : port443Kind === "own"
              ? <CheckCircle2 size={16} />
              : <Network size={16} />
        }
        title={`${t("emydpi.port443_status")}: ${t(`emydpi.port443_${status?.port443_kind ?? "free}"}`)}`}
      >
        {status?.port443_busy_by && (
          <p className="text-[12px] leading-relaxed">
            {t("emydpi.port443_busy_by")}: {status.port443_busy_by}
          </p>
        )}
        {status?.port443_kind === "foreign" && (
          <p className="mt-1 text-[12px] leading-relaxed font-medium">
            {t("emydpi.port443_conflict_warning")}
          </p>
        )}
        {status?.port443_kind === "own_stale" && (
          <p className="mt-1 text-[12px] leading-relaxed">
            {t("emydpi.port443_own_stale_note")}
          </p>
        )}
      </InlineNotice>
      )}

      <Card className="p-4">
        <div className="flex flex-wrap items-center gap-2">
          <Activity size={15} className="text-[var(--accent)]" />
          <h3 className="font-display text-[13.5px] font-semibold text-[var(--text)]">
            {t("emydpi.services")}
          </h3>
        </div>
        <p className="mb-3 text-[11.5px] text-[var(--muted)]">
          {t("emydpi.services_desc")}
        </p>
        <div className="space-y-2">
          {SERVICE_OPTIONS.map((service) => {
            const enabled = selectedServices[service];
            const labelId = `emydpi-service-label-${service}`;
            return (
              <button
                key={service}
                type="button"
                role="switch"
                aria-checked={enabled}
                aria-labelledby={labelId}
                disabled={!installed}
                aria-disabled={!installed}
                onClick={() => {
                  if (!installed) return;
                  setSelectedServices((previous) => ({
                    ...previous,
                    [service]: !previous[service],
                  }));
                }}
                className={cn(
                  "flex w-full items-center justify-between gap-3 rounded-[9px] border border-[var(--border)] bg-[var(--panel-2)] px-3 py-2.5 text-left transition-colors duration-150 ease-out hover:border-[var(--border-strong)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-border)] motion-reduce:transition-none",
                  !installed && "cursor-not-allowed opacity-60",
                )}
              >
                <span
                  id={labelId}
                  className="text-[12.5px] font-semibold text-[var(--text)]"
                >
                  {t(`emydpi.service_${service}`)}
                </span>
                <span className="flex items-center gap-2.5">
                  <span className="text-[11px] font-semibold text-[var(--muted)]">
                    {enabled ? t("emydpi.on") : t("emydpi.off")}
                  </span>
                  <span
                    aria-hidden="true"
                    className={cn(
                      "inline-flex h-5 w-9 flex-none items-center rounded-full border p-0.5 transition-colors duration-200 ease-out motion-reduce:transition-none",
                      enabled
                        ? "border-[var(--accent)] bg-[var(--accent)]"
                        : "border-[var(--border-strong)] bg-[var(--panel-3)]",
                    )}
                  >
                    <span
                      className={cn(
                        "block h-3.5 w-3.5 rounded-full shadow-sm transition-transform duration-200 ease-out motion-reduce:transition-none",
                        enabled
                          ? "translate-x-4 bg-white"
                          : "translate-x-0 bg-[var(--muted)]",
                      )}
                    />
                  </span>
                </span>
              </button>
            );
          })}
        </div>

        <div className="mt-3 flex flex-wrap items-center justify-between gap-2">
          <span className="text-[11.5px] text-[var(--muted)]">
            {t("emydpi.applyServicesConfirm")}
          </span>
          <Button
            variant="primary"
            size="sm"
            icon={<CheckCircle2 size={14} />}
            onClick={() => void applyServices()}
            disabled={!installed || busy !== null}
            loading={busy === "apply-services"}
          >
            {t("emydpi.applyServices")}
          </Button>
        </div>

        {installed && (
        <div className="mt-4 grid gap-1 sm:grid-cols-[160px,1fr] sm:items-center">
          <label
            htmlFor="emydpi-method"
            className="text-[12px] font-semibold text-[var(--text)]"
          >
            {t("emydpi.method")}
          </label>
          <select
            id="emydpi-method"
            value="automatic"
            // method simplified to only automatic in this UX pass
            className="rounded-[7px] border border-[var(--border)] bg-[var(--panel-2)] px-2.5 py-1.5 text-[12px] text-[var(--text)]"
          >
            <option value="automatic">{t("emydpi.method_automatic")}</option>
          </select>
          <p className="text-[11.5px] text-[var(--muted)] sm:col-start-2">
            {t("emydpi.method_desc")}
          </p>
        </div>
        )}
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
            disabled={!installed || busy !== null}
          >
            {t("emydpi.connectivity_test")}
          </Button>
        </div>

        <div className="mt-3 space-y-2">
          {checks.length === 0 ? (
            <p className="text-[11.5px] text-[var(--muted)]">
              {t("emydpi.no_checks")}
            </p>
          ) : (
            checks.map((check) => (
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
                      {check.id === "general"
                        ? t("emydpi.target_general")
                        : SERVICE_OPTIONS.includes(check.id as ServiceOption)
                          ? t(`emydpi.target_${check.id}`)
                          : check.id
                      }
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

      {installed && (
      <Card className="p-4">
        <button
          type="button"
          onClick={() => setShowAdvanced((v) => !v)}
          className="flex w-full items-center justify-between gap-2 text-left"
        >
          <span className="font-display text-[13px] font-semibold text-[var(--text)]">
            {t("emydpi.advanced")}
          </span>
          {showAdvanced ? (
            <RotateCw size={15} className="text-[var(--muted)]" />
          ) : (
            <RotateCcw size={15} className="text-[var(--muted)]" />
          )}
        </button>

        {showAdvanced && (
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
            {(status?.conflicts ?? []).length > 0 && (
              <div className="pt-1">
                <span className="text-[var(--muted)]">{t("emydpi.conflicts")}</span>
                <ul className="space-y-1">
                  {(status!.conflicts as any).map((c: any) => (
                    <li
                      key={c.id}
                      className="rounded-[6px] border border-[var(--border)] bg-[var(--panel-2)] px-2 py-1 text-[10.5px] text-[var(--text)]"
                    >
                      {c.detail}
                    </li>
                  ))}
                </ul>
              </div>
            )}
          </div>
        )}
      </Card>
      )}
    </div>
  );
}