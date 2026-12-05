import { LockKeyhole, Settings } from "lucide-react";
import { useApp } from "../lib/app-context";
import { useI18n } from "../lib/i18n";
import type { PageId } from "./Sidebar";
import { Button, Card } from "./ui";

export function ProfileRestricted({
  page,
  onOpenSettings,
}: {
  page: PageId;
  onOpenSettings: () => void;
}) {
  const { t } = useI18n();
  const { preferences } = useApp();
  const profile = preferences.profile;

  return (
    <div className="reveal mx-auto flex h-full w-full max-w-[680px] items-center justify-center">
      <Card className="w-full p-8 text-center">
        <div className="mx-auto grid h-12 w-12 place-items-center rounded-[12px] border border-[var(--accent-border)] bg-[var(--accent-soft)] text-[var(--accent)]">
          <LockKeyhole size={20} />
        </div>
        <div className="section-label mt-4">
          {t("profile.restrictedEyebrow")}
        </div>
        <h2 className="mt-2 font-display text-[20px] font-semibold tracking-[-0.02em] text-[var(--text)]">
          {t("profile.restrictedTitle")}
        </h2>
        <p className="mx-auto mt-2 max-w-[480px] text-[11.5px] leading-[1.6] text-[var(--muted)]">
          {t("profile.restrictedDesc", {
            module: t(`nav.${page}`),
            profile: t(`profile.${profile}.name`),
          })}
        </p>
        <div className="mt-5 flex justify-center">
          <Button
            variant="primary"
            icon={<Settings size={13} />}
            onClick={onOpenSettings}
          >
            {t("profile.change")}
          </Button>
        </div>
        <div className="mt-4 text-[9.5px] leading-[1.55] text-[var(--faint)]">
          {t("profile.restrictedHint")}
        </div>
      </Card>
    </div>
  );
}
