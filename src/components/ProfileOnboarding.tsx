import { useState } from "react";
import {
  ArrowRight,
  Check,
  Gamepad2,
  Languages,
  SlidersHorizontal,
  UserRound,
  type LucideIcon,
} from "lucide-react";
import { normalizeError } from "../lib/api";
import { useApp } from "../lib/app-context";
import { useI18n, type Language } from "../lib/i18n";
import { PROFILE_IDS } from "../lib/profiles";
import type { ProfileId } from "../lib/types";
import { cn } from "../lib/utils";
import { BrandMark } from "./Brand";
import { Button } from "./ui";
import { useToast } from "./ToastProvider";

const profileIcons: Record<ProfileId, LucideIcon> = {
  personal: UserRound,
  game: Gamepad2,
  advanced: SlidersHorizontal,
};

const profileModules: Record<ProfileId, string[]> = {
  personal: [
    "nav.dashboard",
    "nav.optimization",
    "nav.memory",
    "nav.security",
    "nav.apps",
    "nav.history",
  ],
  game: [
    "nav.dashboard",
    "nav.optimization",
    "nav.memory",
    "nav.tools",
    "nav.apps",
    "nav.history",
  ],
  advanced: [
    "nav.dashboard",
    "nav.optimization",
    "nav.dns",
    "nav.memory",
    "nav.security",
    "nav.apps",
    "nav.tools",
    "nav.history",
  ],
};

export function ProfileOnboarding() {
  const { t } = useI18n();
  const { preferences, updatePreferences } = useApp();
  const toast = useToast();
  const [selected, setSelected] = useState<ProfileId | null>(null);
  const [saving, setSaving] = useState(false);
  const [savingLanguage, setSavingLanguage] = useState(false);

  const chooseLanguage = async (language: Language) => {
    if (preferences.language === language || savingLanguage) return;
    setSavingLanguage(true);
    try {
      await updatePreferences({ language });
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setSavingLanguage(false);
    }
  };

  const submit = async () => {
    if (!selected || saving) return;
    setSaving(true);
    try {
      await updatePreferences({ profile: selected });
      toast.success(
        t("profile.changed"),
        t("profile.changedDesc", {
          profile: t(`profile.${selected}.name`),
        }),
      );
    } catch (error) {
      toast.error(t("onboarding.saveFailed"), normalizeError(error).message);
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="relative min-h-0 flex-1 overflow-hidden">
      <div className="onboarding-glow" aria-hidden="true" />
      <div className="scroll-area relative h-full px-6 py-8">
        <div className="mx-auto flex min-h-full w-full max-w-[1040px] flex-col items-center justify-center">
          <div className="welcome-fade flex flex-col items-center text-center">
            <BrandMark size={54} />
            <div className="mt-4 text-[9px] font-bold tracking-[0.3em] text-[var(--accent)]">
              POWERED BY DEDXEC
            </div>
            <h1 className="mt-2 font-display text-[30px] font-semibold leading-tight tracking-[-0.03em] text-[var(--text)]">
              {t("onboarding.title")}
            </h1>
            <p className="mt-2 max-w-[560px] text-[12px] leading-[1.6] text-[var(--muted)]">
              {t("onboarding.subtitle")}
            </p>
          </div>

          <div className="mt-7 grid w-full grid-cols-3 gap-3">
            {PROFILE_IDS.map((id, index) => {
              const Icon = profileIcons[id];
              const active = selected === id;
              const modules = profileModules[id];
              return (
                <button
                  key={id}
                  type="button"
                  aria-pressed={active}
                  onClick={() => setSelected(id)}
                  style={{ animationDelay: `${80 + index * 55}ms` }}
                  className={cn(
                    "profile-card panel flex h-full flex-col p-4 text-left",
                    active && "selected",
                  )}
                >
                  <div className="flex items-start justify-between">
                    <span
                      className={cn(
                        "grid h-9 w-9 place-items-center rounded-[9px] border",
                        active
                          ? "border-[var(--accent-border)] bg-[var(--accent-soft)] text-[var(--accent)]"
                          : "border-[var(--border)] bg-[var(--panel-2)] text-[var(--muted)]",
                      )}
                    >
                      <Icon size={16} strokeWidth={1.9} />
                    </span>
                    <span
                      className={cn(
                        "grid h-[18px] w-[18px] place-items-center rounded-full border",
                        active
                          ? "border-[var(--accent)] bg-[var(--accent)] text-[#041312]"
                          : "border-[var(--border-strong)] text-transparent",
                      )}
                    >
                      <Check size={10} strokeWidth={3} />
                    </span>
                  </div>

                  <div className="mt-3 text-[13px] font-semibold text-[var(--text)]">
                    {t(`profile.${id}.name`)}
                  </div>
                  <div className="mt-1 text-[10.5px] leading-[1.55] text-[var(--muted)]">
                    {t(`profile.${id}.desc`)}
                  </div>

                  <div className="mt-auto flex flex-wrap gap-1 pt-3">
                    {modules.slice(0, 4).map((key) => (
                      <span
                        key={key}
                        className="rounded-[5px] border border-[var(--border)] bg-[var(--bg-elevated)] px-1.5 py-0.5 text-[8.5px] text-[var(--text-soft)]"
                      >
                        {t(key)}
                      </span>
                    ))}
                    {modules.length > 4 && (
                      <span className="rounded-[5px] border border-[var(--border)] bg-[var(--bg-elevated)] px-1.5 py-0.5 text-[8.5px] text-[var(--faint)]">
                        +{modules.length - 4}
                      </span>
                    )}
                  </div>
                </button>
              );
            })}
          </div>

          <div className="mt-6 flex flex-col items-center gap-2">
            <Button
              variant="primary"
              size="lg"
              icon={<ArrowRight size={14} />}
              loading={saving}
              disabled={!selected || savingLanguage}
              onClick={() => void submit()}
            >
              {t("onboarding.continue")}
            </Button>
            <div className="text-[10px] text-[var(--faint)]">
              {selected
                ? t(`profile.${selected}.name`)
                : t("onboarding.selectHint")}
            </div>
          </div>

          <div className="mt-5 flex items-center gap-2 text-[10px] text-[var(--faint)]">
            <Languages size={12} />
            <span>{t("onboarding.language")}</span>
            {(["tr", "en"] as const).map((value) => (
              <button
                key={value}
                type="button"
                disabled={savingLanguage || saving}
                onClick={() => void chooseLanguage(value)}
                className={cn(
                  "rounded-[5px] border px-2 py-1 text-[9.5px] font-medium transition-colors disabled:opacity-50",
                  preferences.language === value
                    ? "border-[var(--accent-border)] bg-[var(--accent-soft)] text-[var(--accent)]"
                    : "border-[var(--border)] text-[var(--muted)] hover:border-[var(--border-strong)] hover:text-[var(--text-soft)]",
                )}
              >
                {t(`settings.language.${value}`)}
              </button>
            ))}
          </div>

          <div className="mt-4 max-w-[620px] text-center text-[9.5px] leading-[1.55] text-[var(--faint)]">
            {t("onboarding.footer")}
          </div>
        </div>
      </div>
    </div>
  );
}
