import { useCallback, useEffect, useMemo, useState } from "react";
import {
  ChevronRight,
  FolderCog,
  LayoutGrid,
  MousePointer2,
  PanelBottom,
  Power,
  RefreshCcw,
  ShieldAlert,
  ShieldCheck,
  Sparkles,
  SunMoon,
} from "lucide-react";
import { api, normalizeError } from "../lib/api";
import { useApp } from "../lib/app-context";
import { useI18n } from "../lib/i18n";
import type { PersonalizationSetting, PersonalizationState } from "../lib/types";
import { useConfirm } from "../components/ConfirmProvider";
import { useToast } from "../components/ToastProvider";
import { Badge } from "../components/Badges";
import {
  Button,
  Card,
  CardHeader,
  InlineNotice,
  PageHeader,
  Toggle,
} from "../components/ui";
import type { PageId } from "../components/Sidebar";

function SettingRow({
  setting,
  busy,
  onToggle,
}: {
  setting: PersonalizationSetting;
  busy: boolean;
  onToggle: (next: boolean) => void;
}) {
  const { t } = useI18n();
  const label = t(`personalization.setting.${setting.id}.label`);
  return (
    <div className="flex items-start justify-between gap-4 px-4 py-3.5">
      <div className="min-w-0">
        <div className="flex flex-wrap items-center gap-1.5">
          <span className="text-[12px] font-semibold text-[var(--text)]">
            {label}
          </span>
          {!setting.supported && (
            <Badge tone="warning">{t("personalization.unsupported")}</Badge>
          )}
          {setting.supported && !setting.explicit && (
            <Badge tone="neutral">{t("personalization.default")}</Badge>
          )}
          {setting.requires_restart && (
            <Badge tone="info">{t("personalization.restart")}</Badge>
          )}
          {setting.requires_admin && (
            <Badge tone="info">{t("personalization.adminRequired")}</Badge>
          )}
        </div>
        <p className="mt-1 text-[10.5px] leading-[1.5] text-[var(--muted)]">
          {t(`personalization.setting.${setting.id}.desc`)}
        </p>
        {!setting.supported && setting.reason && (
          <p className="mt-1 text-[10px] leading-[1.5] text-[var(--warning)]">
            {setting.reason}
          </p>
        )}
      </div>
      <div className="flex flex-none items-center gap-2 pt-0.5">
        <span className="text-[9px] font-semibold uppercase tracking-[0.08em] text-[var(--faint)]">
          {setting.enabled ? t("personalization.on") : t("personalization.off")}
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

export function PersonalizationPage({
  onNavigate,
  onManageVisualEffects,
}: {
  onNavigate: (page: PageId) => void;
  onManageVisualEffects?: () => void;
}) {
  const { t } = useI18n();
  const { preferences } = useApp();
  const { confirm } = useConfirm();
  const toast = useToast();

  const [state, setState] = useState<PersonalizationState | null>(null);
  const [visualMode, setVisualMode] = useState("");
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);

  const profile = preferences.profile;
  const isAdvanced = profile === "advanced";
  const isGame = profile === "game";
  const isPersonal = profile === "personal";
  const showExplorer = isPersonal || isAdvanced;
  const showInput = isGame || isAdvanced;
  const showSticky = isAdvanced;
  const showVisual = isGame || isAdvanced;
  const showStart = isPersonal || isAdvanced;
  const showPower = isPersonal || isAdvanced;
  const taskbarRows = isGame
    ? ["taskbar_autohide", "taskbar_widgets"]
    : [
        "taskbar_alignment",
        "taskbar_autohide",
        "taskbar_search",
        "taskbar_widgets",
      ];

  const load = useCallback(async () => {
    try {
      const [next, visual] = await Promise.all([
        api.personalizationState(),
        api.getVisualEffects().catch(() => ""),
      ]);
      setState(next);
      setVisualMode(visual);
    } catch (error) {
      toast.error(t("personalization.loadFailed"), normalizeError(error).message);
    } finally {
      setLoading(false);
    }
  }, [t, toast]);

  useEffect(() => {
    void load();
  }, [load]);

  const settingsById = useMemo(() => {
    const map = new Map<string, PersonalizationSetting>();
    for (const setting of state?.settings ?? []) {
      map.set(setting.id, setting);
    }
    return map;
  }, [state]);

  const settingFor = (id: string) => settingsById.get(id);

  const visualLabel = useMemo(() => {
    if (!visualMode) return "—";
    if (
      visualMode === "default" ||
      visualMode === "performance" ||
      visualMode === "quality"
    ) {
      return t(`visual.${visualMode}`);
    }
    return visualMode;
  }, [visualMode, t]);

  const apply = async (setting: PersonalizationSetting, next: boolean) => {
    if (!setting.supported || busy !== null) return;
    const result = await confirm({
      title: t(`personalization.setting.${setting.id}.label`),
      description: t(`personalization.setting.${setting.id}.desc`),
      impact: setting.requires_restart
        ? t("personalization.restartImpact")
        : t("personalization.impact"),
      risk: setting.id === "classic_context_menu" ? "attention" : "safe",
      backupSupported: false,
      requiresAdmin: false,
      confirmLabel: t("common.apply"),
    });
    if (!result.confirmed) return;

    setBusy(setting.id);
    try {
      const output = await api.setPersonalization(setting.id, next);
      toast.success(t("personalization.applied"), output.output);
      await load();
    } catch (error) {
      const normalized = normalizeError(error);
      toast.error(
        t("personalization.failed"),
        normalized.detail || normalized.message,
      );
      await load();
    } finally {
      setBusy(null);
    }
  };

  const relaunch = async () => {
    const result = await confirm({
      title: t("personalization.relaunch"),
      description: t("common.adminRequiredText"),
      impact: t("personalization.relaunchImpact"),
      risk: "attention",
      backupSupported: false,
      requiresAdmin: false,
      confirmLabel: t("personalization.relaunch"),
    });
    if (!result.confirmed) return;
    try {
      await api.relaunchAsAdmin();
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    }
  };

  const renderRows = (ids: string[]) =>
    ids
      .map((id) => settingFor(id))
      .filter((setting): setting is PersonalizationSetting => Boolean(setting))
      .map((setting) => (
        <SettingRow
          key={setting.id}
          setting={setting}
          busy={busy !== null}
          onToggle={(next) => void apply(setting, next)}
        />
      ));

  const header = (
    <PageHeader
      eyebrow={t("nav.personalization")}
      title={t("personalization.title")}
      description={t("personalization.subtitle")}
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

  if (loading && !state) {
    return (
      <div className="reveal mx-auto w-full max-w-[980px]">
        {header}
        <div className="space-y-3">
          <div className="skeleton h-44 w-full" />
          <div className="skeleton h-32 w-full" />
        </div>
      </div>
    );
  }

  return (
    <div className="reveal mx-auto w-full max-w-[980px]">
      {header}

      <div className="mb-3 flex flex-wrap items-center gap-2 text-[10px] text-[var(--faint)]">
        <ShieldCheck size={12} className="text-[var(--success)]" />
        <span>
          {t("personalization.build")}:{" "}
          <span className="text-[var(--text-soft)]">
            {state?.windows_build || "—"}
          </span>
        </span>
        {state?.windows_build === 0 && (
          <span className="text-[var(--warning)]">
            {t("personalization.unsupportedWindows")}
          </span>
        )}
      </div>

      {state && !state.is_admin && (
        <div className="mb-3">
          <InlineNotice
            tone="warning"
            icon={<ShieldAlert size={14} />}
            title={t("personalization.adminNotice")}
            action={
              <Button size="sm" variant="secondary" onClick={() => void relaunch()}>
                {t("personalization.relaunch")}
              </Button>
            }
          >
            {t("common.adminRequiredText")}
          </InlineNotice>
        </div>
      )}

      <div className="space-y-3">
        <Card>
          <CardHeader
            title={t("personalization.group.appearance")}
            description={t("personalization.group.appearanceDesc")}
            icon={<SunMoon size={14} />}
          />
          <div className="divide-y divide-[var(--border)]">
            {renderRows(["dark_mode_system", "dark_mode_apps"])}
          </div>
        </Card>

        {showStart && (
          <Card>
            <CardHeader
              title={t("personalization.group.start")}
              description={t("personalization.group.startDesc")}
              icon={<LayoutGrid size={14} />}
            />
            <div className="divide-y divide-[var(--border)]">
              {renderRows([
                "start_show_recent_apps",
                "start_show_most_used",
                "start_show_recent_items",
                "start_show_suggestions",
              ])}
            </div>
          </Card>
        )}

        <Card>
          <CardHeader
            title={t("personalization.group.taskbar")}
            description={t("personalization.group.taskbarDesc")}
            icon={<PanelBottom size={14} />}
          />
          <div className="divide-y divide-[var(--border)]">
            {renderRows(taskbarRows)}
          </div>
        </Card>

        {showExplorer && (
          <Card>
            <CardHeader
              title={t("personalization.group.explorer")}
              description={t("personalization.group.explorerDesc")}
              icon={<FolderCog size={14} />}
            />
            <div className="divide-y divide-[var(--border)]">
              {renderRows([
                "show_file_extensions",
                "show_hidden_files",
                "classic_context_menu",
                "explorer_open_this_pc",
                "explorer_compact_view",
              ])}
            </div>
          </Card>
        )}

        {showPower && (
          <Card>
            <CardHeader
              title={t("personalization.group.power")}
              description={t("personalization.group.powerDesc")}
              icon={<Power size={14} />}
            />
            <div className="divide-y divide-[var(--border)]">
              {renderRows(["fast_startup"])}
            </div>
          </Card>
        )}

        {showInput && (
          <Card>
            <CardHeader
              title={t("personalization.group.input")}
              description={t("personalization.group.inputDesc")}
              icon={<MousePointer2 size={14} />}
            />
            <div className="divide-y divide-[var(--border)]">
              {renderRows(
                showSticky
                  ? ["enhance_pointer_precision", "sticky_keys_shortcut"]
                  : ["enhance_pointer_precision"],
              )}
            </div>
          </Card>
        )}

        {showVisual && (
          <Card>
            <CardHeader
              title={t("personalization.group.visual")}
              description={t("personalization.group.visualDesc")}
              icon={<Sparkles size={14} />}
            />
            <div className="p-4">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="min-w-0">
                  <div className="text-[12px] font-semibold text-[var(--text)]">
                    {t("personalization.visual.current")}
                  </div>
                  <div className="mt-0.5 text-[11px] text-[var(--muted)]">
                    {visualLabel}
                  </div>
                </div>
                <Button
                  size="sm"
                  variant="secondary"
                  icon={<ChevronRight size={13} />}
                  onClick={() => {
                    if (onManageVisualEffects) {
                      onManageVisualEffects();
                    } else {
                      onNavigate("optimization");
                    }
                  }}
                >
                  {t("personalization.visual.manage")}
                </Button>
              </div>
              <div className="mt-3">
                <InlineNotice tone="info">
                  {t("personalization.visual.note")}
                </InlineNotice>
              </div>
            </div>
          </Card>
        )}
      </div>
    </div>
  );
}
