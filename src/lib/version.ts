/**
 * Application version helpers.
 *
 * `__APP_VERSION__` is injected at build time from `package.json` by Vite.
 * This keeps the interface version in sync with the packaged version without
 * duplicating the number across components.
 */
export const APP_VERSION: string = __APP_VERSION__;

/** Display form used across the interface, e.g. `V1.2.3`. */
export const APP_VERSION_LABEL = `V${APP_VERSION}`;

/** Formats a version from the backend, adding the display prefix if needed. */
export function formatVersionLabel(version?: string | null): string {
  const value = version?.trim();
  if (!value) return APP_VERSION_LABEL;
  return /^v/i.test(value) ? value.toUpperCase() : `V${value}`;
}
