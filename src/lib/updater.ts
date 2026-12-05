import {
  check,
  type DownloadEvent,
  type Update,
} from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { normalizeError } from "./api";

export type UpdaterErrorKind = "network" | "signature" | "config" | "generic";

export interface UpdaterError {
  kind: UpdaterErrorKind;
  message: string;
}

export const RELEASES_PAGE_URL =
  "https://github.com/dedxec-hub/WinCoreX/releases/latest";
export const RELEASES_API_URL =
  "https://api.github.com/repos/dedxec-hub/WinCoreX/releases/latest";
export const PORTABLE_ASSET_SUFFIX = "-portable.zip";

export interface PortableRelease {
  version: string;
  pageUrl: string;
  downloadUrl: string;
  body?: string;
  publishedAt?: string;
}

interface GitHubReleaseAsset {
  name?: string;
  browser_download_url?: string;
}

interface GitHubRelease {
  tag_name?: string;
  html_url?: string;
  body?: string;
  published_at?: string;
  assets?: GitHubReleaseAsset[];
}

export interface UpdateInfo {
  currentVersion: string;
  version: string;
  date?: string;
  body?: string;
}

export interface DownloadProgress {
  downloaded: number;
  total: number | null;
  percent: number | null;
}

/**
 * Runs the official Tauri updater check against the endpoints configured in
 * `tauri.conf.json`. Returns `null` when the app is already up to date.
 */
export async function checkForUpdate(): Promise<Update | null> {
  return check({ timeout: 30_000 });
}

/**
 * Downloads and installs the update. The Tauri updater verifies the signature
 * against the configured public key before the installer is launched, so a
 * signature error rejects this promise and no installation happens.
 */
export async function downloadAndInstallUpdate(
  update: Update,
  onEvent: (event: DownloadEvent) => void,
): Promise<void> {
  await update.downloadAndInstall(onEvent);
}

/**
 * Relaunches the app through the Tauri process plugin. On Windows the updater
 * installer exits the app before this resolves; on other platforms this runs
 * after installation completes.
 */
export async function relaunchApp(): Promise<void> {
  await relaunch();
}

/**
 * Portable builds cannot use the Tauri installer updater. Instead, read the
 * latest GitHub release and locate the versioned portable ZIP asset so the
 * user can download it manually without touching the working executable.
 */
export async function checkPortableRelease(
  signal?: AbortSignal,
): Promise<PortableRelease | null> {
  const response = await fetch(RELEASES_API_URL, {
    headers: { Accept: "application/vnd.github+json" },
    signal,
  });
  if (!response.ok) {
    throw new Error(`GitHub release request failed (${response.status})`);
  }
  const data = (await response.json()) as GitHubRelease;
  const version = String(data.tag_name ?? "")
    .replace(/^v/i, "")
    .trim();
  if (!version) {
    throw new Error("GitHub release is missing a version tag");
  }
  const asset = (data.assets ?? []).find(
    (item) =>
      typeof item.name === "string" &&
      item.name.toLowerCase().endsWith(PORTABLE_ASSET_SUFFIX),
  );
  return {
    version,
    pageUrl:
      typeof data.html_url === "string" && data.html_url.startsWith("https://")
        ? data.html_url
        : RELEASES_PAGE_URL,
    downloadUrl:
      typeof asset?.browser_download_url === "string" &&
      asset.browser_download_url.startsWith("https://")
        ? asset.browser_download_url
        : RELEASES_PAGE_URL,
    body: typeof data.body === "string" ? data.body : undefined,
    publishedAt:
      typeof data.published_at === "string" ? data.published_at : undefined,
  };
}

function versionParts(value: string): number[] {
  return value
    .replace(/^v/i, "")
    .split(".")
    .map((part) => {
      const match = part.match(/^\d+/);
      return match ? Number.parseInt(match[0], 10) : 0;
    });
}

/** Numeric dotted-version comparison, tolerant of `v` prefixes and suffixes. */
export function isNewerVersion(candidate: string, current: string): boolean {
  const next = versionParts(candidate);
  const currentParts = versionParts(current);
  const length = Math.max(next.length, currentParts.length);
  for (let index = 0; index < length; index += 1) {
    const left = next[index] ?? 0;
    const right = currentParts[index] ?? 0;
    if (left !== right) return left > right;
  }
  return false;
}

/**
 * Maps updater errors to a small set of user-facing categories. Tauri returns
 * string errors, so the message content is the only signal available.
 */
export function classifyUpdaterError(error: unknown): UpdaterError {
  const normalized = normalizeError(error);
  const message = normalized.message || String(error);
  const lower = message.toLowerCase();

  if (
    /signature|minisign|public key|pubkey|trusted comment|verification failed|verify/.test(
      lower,
    )
  ) {
    return { kind: "signature", message };
  }

  if (
    /config|endpoint|insecure|https|not configured|no endpoints|missing.*key|invalid url/.test(
      lower,
    )
  ) {
    return { kind: "config", message };
  }

  if (
    /network|request|connect|connection|timeout|timed out|dns|http|status|fetch|tls|ssl|proxy/.test(
      lower,
    )
  ) {
    return { kind: "network", message };
  }

  return { kind: "generic", message };
}

export function formatBytes(value: number): string {
  if (!Number.isFinite(value) || value <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  let size = value;
  let index = 0;
  while (size >= 1024 && index < units.length - 1) {
    size /= 1024;
    index += 1;
  }
  return `${size.toFixed(index === 0 ? 0 : 1)} ${units[index]}`;
}
