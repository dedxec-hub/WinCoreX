import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import {
  Bot,
  Clock3,
  MapPin,
  Megaphone,
  RefreshCcw,
  ShieldAlert,
  Sparkles,
  SunMedium,
} from "lucide-react";
import { api, normalizeError } from "../lib/api";
import { useApp } from "../lib/app-context";
import { useI18n } from "../lib/i18n";
import type { PrivacySetting, PrivacyState } from "../lib/types";
import { useConfirm } from "../components/ConfirmProvider";
import { useToast } from "../components/ToastProvider";
import { Badge, RiskBadge } from "../components/Badges";
import {
  Button,
  Card,
  CardHeader,
  InlineNotice,
  PageHeader,
  Toggle,
} from "../components/ui";

function SettingRow({
  setting,
  busy,
  onToggle,
}: {
  setting: PrivacySetting;
  busy: boolean;
  onToggle: (next: boolean) => void;
}) {
  const { t } = useI18n();
  const label = t(`privacy.setting.${setting.id}.label`);
  return (
    <div className="flex items-start justify-between gap-4 px-4 py-3.5">
      <div className="min-w-0">
        <div className="flex flex-wrap items-center gap-1.5">
          <span className="text-[12px] font-semibold text-[var(--text)]">
            {label}
          </span>
          <RiskBadge level={setting.risk} showIcon={setting.risk !== "safe"} />
          {setting.requires_admin && (
            <Badge tone="info">{t("privacy.adminRequired")}</Badge>
          )}
          {setting.requires_restart && (
            <Badge tone="neutral">{t("privacy.restart")}</Badge>
          )}
          {!setting.supported && (
            <Badge tone="warning">{t("privacy.unsupported")}</Badge>
          )}
          {setting.supported && !setting.explicit && (
            <Badge tone="neutral">{t("privacy.default")}</Badge>
          )}
        </div>
        <p className="mt-1 text-[10.5px] leading-[1.5] text-[var(--muted)]">
          {t(`privacy.setting.${setting.id}.desc`)}
        </p>
        {!setting.supported && setting.reason && (
          <p className="mt-1 text-[10px] leading-[1.5] text-[var(--warning)]">
            {setting.reason}
          </p>
        )}
      </div>
      <div className="flex flex-none items-center gap-2 pt-0.5">
        <span className="text-[9px] font-semibold uppercase tracking-[0.08em] text-[var(--faint)]">
          {setting.enabled ? t("privacy.on") : t("privacy.off")}
        </span>
        <Toggle
          label={label}
          checked={setting.enabled}
          disabled={!setting.supported || busy}
          onChange={onToggle}
        />
      </div>
    </div>
  );
}

export function PrivacyPage() {
  const { t } = useI18n();
  const { preferences } = useApp();
  const { confirm } = useConfirm();
  const toast = useToast();

  const [state, setState] = useState<PrivacyState | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);

  const profile = preferences.profile;
  const showTelemetry = profile !== "game";
  const showLocation = profile === "advanced";
  const showAi = profile === "advanced";

  const load = useCallback(async () => {
    try {
      setState(await api.privacyState());
    } catch (error) {
      toast.error(t("privacy.loadFailed"), normalizeError(error).message);
    } finally {
      setLoading(false);
    }
  }, [t, toast]);

  useEffect(() => {
    void load();
  }, [load]);

  const group = useCallback(
    (id: string) =>
      (state?.settings ?? []).filter((setting) => setting.group === id),
    [state],
  );

  const apply = async (setting: PrivacySetting, next: boolean) => {
    if (!setting.supported || busy !== null) return;
    const result = await confirm({
      title: t(`privacy.setting.${setting.id}.label`),
      description: t(`privacy.setting.${setting.id}.desc`),
      impact: setting.requires_restart
        ? t("privacy.restartImpact")
        : t("privacy.impact"),
      risk: setting.risk,
      backupSupported: false,
      requiresAdmin: setting.requires_admin,
      confirmLabel: t("common.apply"),
    });
    if (!result.confirmed) return;

    setBusy(setting.id);
    try {
      const output = await api.setPrivacy(setting.id, next);
      toast.success(t("privacy.applied"), output.output);
      await load();
    } catch (error) {
      const normalized = normalizeError(error);
      toast.error(
        t("privacy.failed"),
        normalized.detail || normalized.message,
      );
      await load();
    } finally {
      setBusy(null);
    }
  };

  const relaunch = async () => {
    const result = await confirm({
      title: t("privacy.relaunch"),
      description: t("common.adminRequiredText"),
      impact: t("privacy.relaunchImpact"),
      risk: "attention",
      backupSupported: false,
      requiresAdmin: false,
      confirmLabel: t("privacy.relaunch"),
    });
    if (!result.confirmed) return;
    try {
      await api.relaunchAsAdmin();
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    }
  };

  const header = (
    <PageHeader
      eyebrow={t("nav.privacy")}
      title={t("privacy.title")}
      description={t("privacy.subtitle")}
      action={
        <Button
          size="sm"
          variant="secondary"
          icon={<RefreshCcw size={13} />}
          onClick={() => void load()}
          loading={loading}
        >
          {t("common.refresh")}
        </Button>
      }
    />
  );

  const info = useMemo(
    () => (
      <div className="mb-3 flex flex-wrap items-center gap-x-4 gap-y-1 text-[10px] text-[var(--faint)]">
        <span>
          {t("privacy.build")}:{" "}
          <span className="text-[var(--text-soft)]">
            {state?.windows_build || "—"}
          </span>
        </span>
        <span>
          {t("privacy.edition")}:{" "}
          <span className="text-[var(--text-soft)]">
            {state?.windows_edition || "—"}
          </span>
        </span>
        <span>
          {t("privacy.admin")}:{" "}
          <span className="text-[var(--text-soft)]">
            {state?.is_admin ? t("common.admin") : t("common.standardUser")}
          </span>
        </span>
      </div>
    ),
    [state, t],
  );

  if (loading && !state) {
    return (
      <div className="reveal mx-auto w-full max-w-[980px]">
        {header}
        <div className="space-y-3">
          <div className="skeleton h-40 w-full" />
          <div className="skeleton h-32 w-full" />
        </div>
      </div>
    );
  }

  const renderRows = (settings: PrivacySetting[]) =>
    settings.map((setting) => (
      <SettingRow
        key={setting.id}
        setting={setting}
        busy={busy !== null}
        onToggle={(next) => void apply(setting, next)}
      />
    ));

  const groupCard = (
    title: string,
    description: string,
    icon: ReactNode,
    settings: PrivacySetting[],
  ) =>
    settings.length > 0 ? (
      <Card>
        <CardHeader title={title} description={description} icon={icon} />
        <div className="divide-y divide-[var(--border)]">
          {renderRows(settings)}
        </div>
      </Card>
    ) : null;

  return (
    <div className="reveal mx-auto w-full max-w-[980px]">
      {header}
      {info}

      {!state?.is_admin && (
        <div className="mb-3">
          <InlineNotice
            tone="warning"
            icon={<ShieldAlert size={14} />}
            title={t("privacy.adminNotice")}
            action={
              <Button size="sm" variant="secondary" onClick={() => void relaunch()}>
                {t("privacy.relaunch")}
              </Button>
            }
          >
            {t("common.adminRequiredText")}
          </InlineNotice>
        </div>
      )}

      <div className="space-y-3">
        {showTelemetry && (
          <div className="space-y-2">
            {groupCard(
              t("privacy.group.telemetry"),
              t("privacy.group.telemetryDesc"),
              <SunMedium size={14} />,
              group("telemetry"),
            )}
            <InlineNotice tone="info">{t("privacy.telemetryNotice")}</InlineNotice>
          </div>
        )}

        {groupCard(
          t("privacy.group.advertising"),
          t("privacy.group.advertisingDesc"),
          <Megaphone size={14} />,
          group("advertising"),
        )}

        {groupCard(
          t("privacy.group.activity"),
          t("privacy.group.activityDesc"),
          <Clock3 size={14} />,
          group("activity"),
        )}

        {groupCard(
          t("privacy.group.suggestions"),
          t("privacy.group.suggestionsDesc"),
          <Sparkles size={14} />,
          group("suggestions"),
        )}

        {showLocation &&
          groupCard(
            t("privacy.group.location"),
            t("privacy.group.locationDesc"),
            <MapPin size={14} />,
            group("location"),
          )}

        {showAi && (
          <div className="space-y-2">
            {groupCard(
              t("privacy.group.ai"),
              t("privacy.group.aiDesc"),
              <Bot size={14} />,
              group("ai"),
            )}
            <InlineNotice tone="warning">{t("privacy.aiNotice")}</InlineNotice>
          </div>
        )}

        <InlineNotice tone="info">{t("privacy.policyNote")}</InlineNotice>
      </div>
    </div>
  );
}
