import type { PageId } from "../components/Sidebar";
import type { ProfileId } from "./types";

export const PROFILE_IDS: ProfileId[] = ["personal", "game", "advanced"];

// Recovery Stage A simplified UI: Privacy, Applications, Personalization,
// DNS and Tools are absent from ALL profiles. Memory lives as an Optimization
// section, not a page. Security/History are Advanced-only.
export const ALL_PAGES: PageId[] = [
  "dashboard",
  "optimization",
  "power_mode",
  "xecdi",
  "security",
  "history",
  "settings",
];

/**
 * Interface visibility per profile.
 *
 * Profiles never disable modules in the backend and never change Windows
 * settings. They only decide which pages are reachable from the interface.
 * Backend administrator/consent checks remain independent of this visibility.
 */
const PROFILE_PAGES: Record<ProfileId, PageId[]> = {
  personal: ["dashboard", "optimization", "xecdi", "settings"],
  game: ["dashboard", "optimization", "power_mode", "xecdi", "settings"],
  advanced: [...ALL_PAGES],
};

/**
 * Page sections visible to each profile. Missing entries inherit the full
 * section list (used by Advanced); an empty list hides every section.
 */
const PROFILE_SECTIONS: Record<ProfileId, Partial<Record<PageId, string[]>>> = {
  personal: {
    optimization: ["clean", "memory"],
    xecdi: ["control"],
  },
  game: {
    optimization: ["clean", "gaming", "memory", "network"],
    xecdi: ["control"],
  },
  advanced: {},
};

export type ProfileFeature =
  | "dashboard.smart"
  | "dashboard.quickClean"
  | "dashboard.quickMemory"
  | "dashboard.quickHistory"
  | "dashboard.recent"
  | "apps.externalTools"
  | "apps.appxAdvanced"
  | "optimization.gameCache"
  | "xecdi.advanced";

const PROFILE_FEATURES: Record<ProfileId, ProfileFeature[]> = {
  personal: ["dashboard.smart", "dashboard.quickClean", "dashboard.quickMemory"],
  game: [
    "dashboard.quickClean",
    "dashboard.quickMemory",
    "optimization.gameCache",
  ],
  advanced: [
    "dashboard.smart",
    "dashboard.quickClean",
    "dashboard.quickHistory",
    "dashboard.recent",
    "apps.externalTools",
    "apps.appxAdvanced",
    "optimization.gameCache",
    "xecdi.advanced",
  ],
};

export function isProfileId(value: string | null | undefined): value is ProfileId {
  return value === "personal" || value === "game" || value === "advanced";
}

export function isPageAllowed(
  profile: ProfileId | "" | null | undefined,
  page: PageId,
): boolean {
  if (!profile || !isProfileId(profile)) return false;
  return PROFILE_PAGES[profile].includes(page);
}

/** Pages visible in a profile, derived from the single visibility source. */
export function visiblePagesFor(profile: ProfileId): PageId[] {
  return [...PROFILE_PAGES[profile]];
}

export function visibleSections<T extends { id: string }>(
  profile: ProfileId | "" | null | undefined,
  page: PageId,
  sections: T[],
): T[] {
  if (!profile || !isProfileId(profile) || !isPageAllowed(profile, page)) return [];
  const allowed = PROFILE_SECTIONS[profile][page];
  if (!allowed) return sections;
  return sections.filter((section) => allowed.includes(section.id));
}

export function resolveProfileSection<T extends { id: string }>(
  profile: ProfileId | "" | null | undefined,
  page: PageId,
  sections: T[],
  requested?: string,
): string {
  const visible = visibleSections(profile, page, sections);
  if (requested && visible.some((section) => section.id === requested)) {
    return requested;
  }
  return visible[0]?.id ?? "";
}

export function isFeatureAllowed(
  profile: ProfileId | "" | null | undefined,
  feature: ProfileFeature,
): boolean {
  if (!profile || !isProfileId(profile)) return false;
  return PROFILE_FEATURES[profile].includes(feature);
}

export function hiddenPages(profile: ProfileId): PageId[] {
  return ALL_PAGES.filter((page) => !PROFILE_PAGES[profile].includes(page));
}
