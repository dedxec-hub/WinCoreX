import { useCallback, useEffect, useState } from "react";
import { AlertTriangle, Check, Settings, RefreshCw } from "lucide-react";
import { Button } from "../components/ui";
import { api } from "../lib/api";
import type { AppPreferences } from "../lib/types";
import { useApp } from "../lib/app-context";
import { useToast } from "../components/ToastProvider";
import { useI18n } from "../lib/i18n";
import { cn } from "../lib/utils";
import { type PageId } from "../components/Sidebar";

export interface SettingsPageProps {
  onNavigate: (page: PageId) => void;
}

/**
 * Compact pill switch: a 36x20 track with a 14px thumb. The thumb slides with
 * a transform so the browser can composite it, and the whole control keeps a
 * 20px hit area so it stays usable at this size.
 */
function Switch({
  checked,
  onChange,
  label,
  disabled,
}: {
  checked: boolean;
  onChange: () => void;
  label: string;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={onChange}
      className={cn(
        "relative inline-flex h-5 w-9 shrink-0 items-center rounded-full border transition-colors duration-200",
        "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-1",
        checked
          ? "border-[var(--accent)] bg-[var(--accent)]"
          : "border-[var(--border-strong)] bg-[var(--panel-3)]",
        disabled && "opacity-50",
      )}
    >
      <span
        className={cn(
          "pointer-events-none block h-3.5 w-3.5 rounded-full bg-white shadow-sm transition-transform duration-200 ease-out",
          checked ? "translate-x-[18px]" : "translate-x-[3px]",
        )}
      />
    </button>
  );
}

function Row({
  title,
  description,
  control,
  bordered,
}: {
  title: string;
  description: string;
  control: React.ReactNode;
  bordered?: boolean;
}) {
  return (
    <div
      className={cn(
        "flex items-center justify-between gap-3 py-2",
        bordered && "border-t border-[var(--border)]",
      )}
    >
      <div className="min-w-0">
        <div className="text-[11px] font-semibold text-[var(--text)]">{title}</div>
        <div className="mt-0.5 text-[10px] leading-snug text-[var(--text-soft)]">{description}</div>
      </div>
      <div className="shrink-0">{control}</div>
    </div>
  );
}

export function SettingsPage({ onNavigate }: SettingsPageProps) {
  const { t, setLanguage } = useI18n();
  const { preferences, preferencesReady, updatePreferences } = useApp();
  const { success, error: toastError } = useToast();
  const [isSaving, setIsSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const patch = useCallback(
    async (field: keyof AppPreferences, value: unknown) => {
      setError(null);
      try {
        await updatePreferences({ [field]: value } as Partial<AppPreferences>);
      } catch (err) {
        const apiErr = (err as { message?: string })?.message ?? String(err);
        setError(apiErr);
        toastError(t("common.save"), apiErr);
      }
    },
    [updatePreferences, toastError, t],
  );

  const patchBool = useCallback(
    (field: keyof AppPreferences) => {
      const current = Boolean(preferences[field]);
      void patch(field, !current);
    },
    [patch, preferences],
  );

  const patchLanguage = useCallback(
    (lang: "tr" | "en") => {
      setLanguage(lang);
      void patch("language", lang);
    },
    [patch, setLanguage],
  );

  const applyTheme = useCallback((theme: string) => {
    document.documentElement.dataset.theme = theme;
  }, []);

  useEffect(() => {
    applyTheme(preferences.theme);
  }, [preferences.theme, applyTheme]);

  const save = useCallback(async () => {
    if (!preferencesReady) return;
    setIsSaving(true);
    setError(null);
    try {
      await updatePreferences({ ...preferences });
      applyTheme(preferences.theme);
      success(t("common.save"), t("common.saved"));
    } catch (err) {
      const apiErr = (err as { message?: string })?.message ?? String(err);
      setError(apiErr);
      toastError(t("common.save"), apiErr);
    } finally {
      setIsSaving(false);
    }
  }, [preferences, preferencesReady, updatePreferences, applyTheme, success, toastError, t]);

  if (!preferencesReady) {
    return (
      <div className="flex flex-col items-center justify-center gap-2">
        <RefreshCw size={26} className="text-[var(--text-soft)] animate-spin" />
        <p className="text-[11px] text-[var(--text-soft)]">{t("common.loading")}</p>
      </div>
    );
  }

  return (
    <div className="space-y-3">
      <div className="flex items-center gap-2">
        <Settings size={16} className="text-[var(--text-soft)]" />
        <h2 className="text-[13px] font-semibold text-[var(--text)]">{t("settings.title")}</h2>
      </div>

      <div className="rounded-xl border border-[var(--border)] bg-[var(--panel)] p-3">
        <Row
          title={t("settings.theme")}
          description={t("settings.theme_desc")}
          control={
            <select
              value={preferences.theme}
              onChange={(e) => void patch("theme", e.target.value as AppPreferences["theme"])}
              className="h-7 w-[92px] rounded border border-[var(--border)] bg-[var(--panel-2)] px-2 text-[11px] text-[var(--text)]"
            >
              <option value="dark">{t("settings.theme_dark")}</option>
              <option value="light">{t("settings.theme_light")}</option>
            </select>
          }
        />
        <Row
          bordered
          title={t("settings.language")}
          description={t("settings.language_desc")}
          control={
            <select
              value={preferences.language === "en" ? "en" : "tr"}
              onChange={(e) => patchLanguage(e.target.value as "tr" | "en")}
              className="h-7 w-[92px] rounded border border-[var(--border)] bg-[var(--panel-2)] px-2 text-[11px] text-[var(--text)]"
            >
              <option value="tr">{t("settings.language_tr")}</option>
              <option value="en">{t("settings.language_en")}</option>
            </select>
          }
        />

        <div className="mt-1 border-t border-[var(--border)] pt-2">
          <div className="mb-1 text-[9px] font-semibold uppercase tracking-wider text-[var(--faint)]">
            {t("nav.group.app")}
          </div>
          <Row
            title={t("settings.autostart")}
            description={t("settings.autostart_desc")}
            control={
              <Switch
                checked={preferences.autostart}
                onChange={() => patchBool("autostart")}
                label={t("settings.autostart")}
              />
            }
          />
          <Row
            bordered
            title={t("settings.minimize_to_tray")}
            description={t("settings.minimize_to_tray_desc")}
            control={
              <Switch
                checked={preferences.minimize_to_tray}
                onChange={() => patchBool("minimize_to_tray")}
                label={t("settings.minimize_to_tray")}
              />
            }
          />
          <Row
            bordered
            title={t("settings.close_to_tray")}
            description={t("settings.close_to_tray_desc")}
            control={
              <Switch
                checked={preferences.close_to_tray}
                onChange={() => patchBool("close_to_tray")}
                label={t("settings.close_to_tray")}
              />
            }
          />
          <Row
            bordered
            title={t("settings.always_on_top")}
            description={t("settings.always_on_top_desc")}
            control={
              <Switch
                checked={preferences.always_on_top}
                onChange={() => patchBool("always_on_top")}
                label={t("settings.always_on_top")}
              />
            }
          />
          <Row
            bordered
            title={t("settings.auto_update_check")}
            description={t("settings.auto_update_check_desc")}
            control={
              <Switch
                checked={preferences.auto_update_check}
                onChange={() => patchBool("auto_update_check")}
                label={t("settings.auto_update_check")}
              />
            }
          />
        </div>
      </div>

      <Button variant="primary" className="w-full" onClick={save} loading={isSaving} disabled={isSaving}>
        <Check size={14} /> {t("common.save")}
      </Button>

      {error && (
        <div className="rounded-lg border border-[var(--border-strong)] bg-[var(--danger-soft)] p-2">
          <div className="flex items-start gap-2">
            <AlertTriangle size={12} className="text-[var(--danger)] mt-0.5 shrink-0" />
            <p className="text-[11px] text-[var(--text-soft)] leading-none">{error}</p>
          </div>
        </div>
      )}
    </div>
  );
}
