import { useState } from "react";
import {
  Activity,
  ChevronDown,
  Clock3,
  Cpu,
  Gamepad2,
  Gauge,
  Globe2,
  HardDrive,
  LockKeyhole,
  MemoryStick,
  Network,
  Package,
  Palette,
  Settings,
  Shield,
  SlidersHorizontal,
  Sparkles,
  UserRound,
  Wrench,
  type LucideIcon,
} from "lucide-react";
import { cn, formatUptime } from "../lib/utils";
import { useApp } from "../lib/app-context";
import { useI18n } from "../lib/i18n";
import { isPageAllowed, resolveProfileSection, visibleSections } from "../lib/profiles";
import { APP_VERSION_LABEL } from "../lib/version";
import type { ProfileId } from "../lib/types";
import { BrandMark } from "./Brand";

const profileIcons: Record<ProfileId, LucideIcon> = {
  personal: UserRound,
  game: Gamepad2,
  advanced: SlidersHorizontal,
};

export type PageId =
  | "dashboard"
  | "optimization"
  | "personalization"
  | "privacy"
  | "dns"
  | "xecdi"
  | "memory"
  | "security"
  | "apps"
  | "tools"
  | "history"
  | "settings";

export interface NavSection {
  id: string;
  labelKey: string;
}

export const PAGE_SECTIONS: Partial<Record<PageId, NavSection[]>> = {
  optimization: [
    { id: "clean", labelKey: "opt.tab.clean" },
    { id: "gaming", labelKey: "opt.tab.gaming" },
    { id: "network", labelKey: "opt.tab.network" },
  ],
  security: [
    { id: "firewall", labelKey: "security.tab.firewall" },
    { id: "defender", labelKey: "security.tab.defender" },
  ],
  tools: [
    { id: "repair", labelKey: "tools.tab.repair" },
    { id: "startup", labelKey: "tools.startup" },
    { id: "services", labelKey: "tools.services" },
  ],
  history: [
    { id: "all", labelKey: "history.filter.all" },
    { id: "undoable", labelKey: "history.filter.undoable" },
    { id: "system", labelKey: "history.filter.system" },
    { id: "security", labelKey: "history.filter.security" },
    { id: "cleanup", labelKey: "history.filter.cleanup" },
    { id: "network", labelKey: "history.filter.network" },
    { id: "xecdi", labelKey: "history.filter.xecdi" },
  ],
  xecdi: [{ id: "control", labelKey: "xecdi.section.control" }],
};

export function defaultPageSection(page: PageId): string {
  return PAGE_SECTIONS[page]?.[0]?.id ?? "";
}

interface NavItem {
  id: PageId;
  icon: LucideIcon;
  labelKey: string;
}

const groups: { labelKey: string; items: NavItem[] }[] = [
  {
    labelKey: "nav.group.system",
    items: [
      { id: "dashboard", icon: Gauge, labelKey: "nav.dashboard" },
      { id: "optimization", icon: Sparkles, labelKey: "nav.optimization" },
      { id: "personalization", icon: Palette, labelKey: "nav.personalization" },
      { id: "dns", icon: Globe2, labelKey: "nav.dns" },
      { id: "xecdi", icon: Network, labelKey: "nav.xecdi" },
      { id: "memory", icon: MemoryStick, labelKey: "nav.memory" },
      { id: "security", icon: Shield, labelKey: "nav.security" },
      { id: "privacy", icon: LockKeyhole, labelKey: "nav.privacy" },
      { id: "apps", icon: Package, labelKey: "nav.apps" },
    ],
  },
  {
    labelKey: "nav.group.maintain",
    items: [
      { id: "tools", icon: Wrench, labelKey: "nav.tools" },
      { id: "history", icon: Clock3, labelKey: "nav.history" },
    ],
  },
  {
    labelKey: "nav.group.app",
    items: [{ id: "settings", icon: Settings, labelKey: "nav.settings" }],
  },
];

export function Sidebar({
  activePage,
  activeSections,
  onNavigate,
  onSectionSelect,
}: {
  activePage: PageId;
  activeSections: Partial<Record<PageId, string>>;
  onNavigate: (page: PageId) => void;
  onSectionSelect: (page: PageId, section: string) => void;
}) {
  const { t, language } = useI18n();
  const { snapshot, isAdmin, preferences } = useApp();
  const [expanded, setExpanded] = useState<Partial<Record<PageId, boolean>>>({});
  const profile = preferences.profile;
  const profileIcon = profile ? profileIcons[profile] : null;
  const ProfileIcon = profileIcon;
  const visibleGroups = groups
    .map((group) => ({
      ...group,
      items: group.items.filter((item) => isPageAllowed(profile, item.id)),
    }))
    .filter((group) => group.items.length > 0);
  const health = snapshot?.health;
  const healthTone =
    health?.status === "critical"
      ? "text-[var(--danger)]"
      : health?.status === "attention"
        ? "text-[var(--warning)]"
        : "text-[var(--success)]";

  return (
    <aside className="flex w-[232px] flex-none flex-col border-r border-[var(--border)] bg-[var(--rail)]">
      <nav className="scroll-area flex-1 px-2.5 py-3">
        {visibleGroups.map((group, groupIndex) => (
          <div
            key={group.labelKey}
            className={groupIndex === 0 ? "" : "mt-4"}
          >
            <div className="mb-1.5 px-2.5 text-[9.5px] font-bold tracking-[0.14em] text-[var(--faint)]">
              {t(group.labelKey)}
            </div>
            <div className="space-y-0.5">
              {group.items.map((item) => {
                const Icon = item.icon;
                const sections = visibleSections(
                  profile,
                  item.id,
                  PAGE_SECTIONS[item.id] ?? [],
                );
                const hasSections = sections.length > 0;
                const isOpen =
                  hasSections && (expanded[item.id] ?? activePage === item.id);
                const currentSection = resolveProfileSection(
                  profile,
                  item.id,
                  sections,
                  activeSections[item.id] ?? defaultPageSection(item.id),
                );
                return (
                  <div key={item.id} className="nav-block">
                    <div className="nav-parent">
                      <button
                        type="button"
                        className="nav-item"
                        data-active={activePage === item.id}
                        onClick={() => {
                          onNavigate(item.id);
                          if (hasSections) {
                            setExpanded((previous) => ({
                              ...previous,
                              [item.id]: true,
                            }));
                          }
                        }}
                      >
                        <Icon size={15} strokeWidth={1.9} />
                        <span className="min-w-0 flex-1 truncate">
                          {t(item.labelKey)}
                        </span>
                      </button>
                      {hasSections && (
                        <button
                          type="button"
                          className="nav-expand"
                          aria-label={t("nav.toggleSections")}
                          aria-expanded={isOpen}
                          onClick={() =>
                            setExpanded((previous) => ({
                              ...previous,
                              [item.id]: !isOpen,
                            }))
                          }
                        >
                          <ChevronDown
                            size={13}
                            className={cn("nav-chevron", isOpen && "open")}
                          />
                        </button>
                      )}
                    </div>
                    {hasSections && isOpen && (
                      <div className="nav-submenu">
                        {sections.map((section) => {
                          const selected =
                            activePage === item.id &&
                            currentSection === section.id;
                          return (
                            <button
                              key={section.id}
                              type="button"
                              className="nav-subitem"
                              data-active={selected}
                              aria-current={selected ? "page" : undefined}
                              onClick={() => {
                                onNavigate(item.id);
                                onSectionSelect(item.id, section.id);
                              }}
                            >
                              <span className="nav-subitem-dot" />
                              <span className="truncate">
                                {t(section.labelKey)}
                              </span>
                            </button>
                          );
                        })}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          </div>
        ))}
      </nav>

      <div className="flex-none border-t border-[var(--border)] p-2.5">
        {profile && ProfileIcon && (
          <button
            type="button"
            onClick={() => onNavigate("settings")}
            title={t("profile.change")}
            className="mb-2 flex w-full items-center gap-2 rounded-[9px] border border-[var(--border)] bg-[var(--panel)] px-2.5 py-2 text-left transition-colors hover:border-[var(--border-strong)]"
          >
            <span className="grid h-6 w-6 flex-none place-items-center rounded-[6px] bg-[var(--accent-soft)] text-[var(--accent)]">
              <ProfileIcon size={12} />
            </span>
            <span className="min-w-0 flex-1">
              <span className="block text-[8.5px] font-semibold uppercase tracking-[0.09em] text-[var(--faint)]">
                {t("profile.current")}
              </span>
              <span className="block truncate text-[10.5px] font-semibold text-[var(--text-soft)]">
                {t(`profile.${profile}.name`)}
              </span>
            </span>
          </button>
        )}

        <button
          type="button"
          onClick={() => onNavigate("dashboard")}
          className="w-full rounded-[9px] border border-[var(--border)] bg-[var(--panel)] p-3 text-left transition-colors hover:border-[var(--border-strong)]"
        >
          <div className="flex items-center justify-between">
            <span className="flex items-center gap-1.5 text-[10.5px] font-semibold text-[var(--text-soft)]">
              <Activity size={12} className={healthTone} />
              {t("dashboard.health")}
            </span>
            <span
              className={cn(
                "numeric text-[13px] font-bold",
                healthTone,
              )}
            >
              {health?.score ?? "—"}
            </span>
          </div>
          <div className="mt-2 h-1 w-full overflow-hidden rounded-full bg-[var(--panel-3)]">
            <div
              className={cn(
                "h-full rounded-full transition-[width] duration-500",
                health?.status === "critical"
                  ? "bg-[var(--danger)]"
                  : health?.status === "attention"
                    ? "bg-[var(--warning)]"
                    : "bg-[var(--success)]",
              )}
              style={{ width: `${health?.score ?? 0}%` }}
            />
          </div>
          <div className="mt-2.5 flex items-center justify-between text-[9.5px] text-[var(--faint)]">
            <span className="flex items-center gap-1">
              <Cpu size={10} />
              {snapshot ? `${Math.round(snapshot.cpu_percent)}%` : "—"}
            </span>
            <span className="flex items-center gap-1">
              <HardDrive size={10} />
              {snapshot
                ? `${snapshot.disks.length} ${t("dashboard.disks").toLowerCase()}`
                : "—"}
            </span>
          </div>
        </button>

        <div className="mt-2.5 flex items-center justify-between px-1">
          <div className="flex items-center gap-2">
            <BrandMark size={20} />
            <div>
              <div className="text-[9.5px] font-semibold text-[var(--text-soft)]">
                WinCore X {APP_VERSION_LABEL}
              </div>
              <div className="flex items-center gap-1 text-[8.5px] text-[var(--faint)]">
                <span className="status-dot !h-1 !w-1 !shadow-none" />
                {isAdmin ? t("common.admin") : t("common.standardUser")}
              </div>
            </div>
          </div>
          <span className="text-[9px] text-[var(--faint)]">
            {snapshot ? formatUptime(snapshot.uptime_secs, language) : "—"}
          </span>
        </div>
      </div>
    </aside>
  );
}
