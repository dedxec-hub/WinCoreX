import type { PageId } from "../components/Sidebar";
import type { ProfileId } from "./types";

export const PROFILE_IDS: ProfileId[] = ["personal", "game", "advanced"];

export const ALL_PAGES: PageId[] = [
  "dashboard",
  "optimization",
  "dns",
  "memory",
  "security",
  "apps",
  "tools",
  "history",
  "settings",
];

/**
 * Interface visibility per profile.
 *
 * Profiles never disable modules in the backend and never change Windows
 * settings. They only decide which pages are reachable from the interface.
 */
const PROFILE_PAGES: Record<ProfileId, PageId[]> = {
  personal: [
    "dashboard",
    "optimization",
    "memory",
    "security",
    "apps",
    "history",
    "settings",
  ],
  game: [
    "dashboard",
    "optimization",
    "memory",
    "security",
    "apps",
    "tools",
    "history",
    "settings",
  ],
  advanced: [...ALL_PAGES],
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

export function hiddenPages(profile: ProfileId): PageId[] {
  return ALL_PAGES.filter((page) => !PROFILE_PAGES[profile].includes(page));
}
