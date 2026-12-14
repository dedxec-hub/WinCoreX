/**
 * Shared, dependency-free helpers for the WinCore X updater manifest tooling.
 *
 * Why this module exists
 * ----------------------
 * `tauri.conf.json` sets `productName: "WinCore X"`. Tauri therefore names the
 * NSIS updater archive `WinCore X_<version>_x64-setup.exe.nsis.zip`, and that
 * name (with a literal space) is what ends up inside `latest.json`. GitHub,
 * however, stores the uploaded asset with dots: `WinCore.X_<version>_...`.
 * The updater then requests the dotted-out space variant and receives HTTP 404.
 *
 * The helpers here are pure (no network unless a fetch implementation is
 * injected) so the CLI wrappers and the tests share exactly one implementation
 * of the matching and rewriting rules.
 *
 * Design rules:
 *   - Fail closed. An unknown asset name is an error, never a silent pass.
 *   - Never guess the asset name. Only an exact match (possibly after the
 *     documented space-separator candidates) is accepted; ambiguity is fatal.
 *   - Never read or print signing material.
 */

export const DEFAULT_REPO = "dedxec-hub/WinCoreX";
export const DEFAULT_PLATFORM = "windows-x86_64";
export const DEFAULT_HEAD_ATTEMPTS = 3;
export const DEFAULT_HEAD_DELAY_MS = 5000;
export const DEFAULT_API_ATTEMPTS = 3;
export const DEFAULT_API_DELAY_MS = 500;
export const HEAD_TIMEOUT_MS = 20000;
export const API_TIMEOUT_MS = 20000;

/** Ordered separators GitHub has been observed to substitute for spaces. */
const SPACE_SEPARATORS = [".", "_", "-"];

const MAX_ASSETS_IN_MESSAGE = 20;

const USER_AGENT = "wincorex-updater-verify";

export class ManifestError extends Error {
  constructor(message, options) {
    super(message, options);
    this.name = "ManifestError";
  }
}

function isNonEmptyString(value) {
  return typeof value === "string" && value.trim() !== "";
}

/**
 * Resolves after `ms` milliseconds. Exported so callers and tests can inject a
 * deterministic replacement instead of waiting for real time to pass.
 *
 * @param {number} ms
 * @returns {Promise<void>}
 */
export function sleep(ms) {
  return new Promise((resolve) => {
    setTimeout(resolve, Math.max(0, Number(ms) || 0));
  });
}

/**
 * Parses JSON text, tolerating a UTF-8 BOM (GitHub serves JSON with CRLF and
 * some Windows tools prepend a BOM when saving).
 *
 * @param {string} text
 * @param {string} label Human readable source used in the error message.
 * @returns {unknown}
 */
export function parseJsonText(text, label = "JSON") {
  try {
    return JSON.parse(String(text).replace(/^\uFEFF/, ""));
  } catch (error) {
    throw new ManifestError(`could not parse ${label}: ${error.message}`);
  }
}

/**
 * Validates the parts of a Tauri v2 updater manifest the release pipeline
 * depends on. Throws ManifestError with an actionable message on failure.
 *
 * @param {unknown} manifest
 * @param {{ expectedVersion?: string, repo?: string }} [options]
 * @returns {{ version: string, platform: { signature: string, url: string } }}
 */
export function validateManifest(manifest, options = {}) {
  const { expectedVersion, repo = DEFAULT_REPO } = options;

  if (!manifest || typeof manifest !== "object" || Array.isArray(manifest)) {
    throw new ManifestError("manifest root must be a JSON object");
  }
  if (!isNonEmptyString(manifest.version)) {
    throw new ManifestError("missing version");
  }
  if (!/^\d+\.\d+\.\d+([.-][0-9A-Za-z.-]+)?$/.test(manifest.version)) {
    throw new ManifestError(
      `version is not a valid semantic version: ${manifest.version}`,
    );
  }
  if (
    expectedVersion &&
    manifest.version.replace(/^v/i, "") !== expectedVersion.replace(/^v/i, "")
  ) {
    throw new ManifestError(
      `manifest version ${manifest.version} does not match expected ${expectedVersion}`,
    );
  }
  if (
    typeof manifest.pub_date !== "string" ||
    Number.isNaN(Date.parse(manifest.pub_date))
  ) {
    throw new ManifestError("missing or invalid pub_date");
  }
  if (!manifest.platforms || typeof manifest.platforms !== "object") {
    throw new ManifestError("missing platforms object");
  }

  const platform = manifest.platforms[DEFAULT_PLATFORM];
  if (!platform || typeof platform !== "object") {
    throw new ManifestError(`missing ${DEFAULT_PLATFORM} platform entry`);
  }
  if (
    typeof platform.signature !== "string" ||
    platform.signature.trim().length < 40
  ) {
    throw new ManifestError("missing or too-short updater signature");
  }
  if (typeof platform.url !== "string" || !platform.url.trim()) {
    throw new ManifestError("missing update URL");
  }

  let parsedUrl;
  try {
    parsedUrl = new URL(platform.url);
  } catch {
    throw new ManifestError(`update URL is not an absolute URL: ${platform.url}`);
  }
  if (parsedUrl.protocol !== "https:") {
    throw new ManifestError(`update URL must use HTTPS: ${platform.url}`);
  }
  if (!parsedUrl.pathname.endsWith(".zip")) {
    throw new ManifestError(
      `update URL must point at an NSIS updater archive: ${platform.url}`,
    );
  }
  if (!parsedUrl.pathname.includes(`/${repo}/releases/`)) {
    throw new ManifestError(
      `update URL does not belong to the ${repo} repository: ${platform.url}`,
    );
  }

  return { version: manifest.version, platform };
}

/**
 * Returns the decoded file name (last path segment) of a download URL.
 * Handles both a literal space and a `%20`-encoded space.
 *
 * @param {string} url
 * @returns {string}
 */
export function assetFileName(url) {
  let parsed;
  try {
    parsed = new URL(url);
  } catch {
    throw new ManifestError(`update URL is not an absolute URL: ${url}`);
  }
  const segments = parsed.pathname.split("/").filter((segment) => segment !== "");
  const last = segments[segments.length - 1] ?? "";
  if (!last) {
    throw new ManifestError(`update URL does not contain a file name: ${url}`);
  }
  try {
    return decodeURIComponent(last);
  } catch {
    return last;
  }
}

/**
 * Produces the ordered list of names that could legitimately refer to the same
 * release asset. The literal name always comes first; documented separator
 * substitutions follow. Never invents a name beyond these rules.
 *
 * @param {string} fileName
 * @returns {string[]}
 */
export function candidateAssetNames(fileName) {
  if (!isNonEmptyString(fileName)) {
    throw new ManifestError("cannot derive an asset name from an empty file name");
  }
  const names = [fileName];
  if (fileName.includes(" ")) {
    for (const separator of SPACE_SEPARATORS) {
      names.push(fileName.split(" ").join(separator));
    }
  }
  return [...new Set(names)];
}

/**
 * Matches a manifest download URL against the real release asset names.
 *
 * @param {string} url
 * @param {string[]} assetNames
 * @returns {{ fileName: string, assetName: string, exact: boolean, candidates: string[] }}
 */
export function matchAssetName(url, assetNames) {
  const available = [...new Set((assetNames ?? []).map(String))].filter(
    isNonEmptyString,
  );
  if (available.length === 0) {
    throw new ManifestError(
      "the release has no assets; nothing can match the manifest download URL",
    );
  }

  const fileName = assetFileName(url);
  const candidates = candidateAssetNames(fileName);
  const matches = candidates.filter((candidate) => available.includes(candidate));

  if (matches.length > 1) {
    throw new ManifestError(
      `ambiguous update URL file name "${fileName}": the release contains ` +
        `${matches.map((name) => `"${name}"`).join(" and ")}. ` +
        "Rename one asset or fix the manifest URL by hand.",
    );
  }

  if (matches.length === 1) {
    return {
      fileName,
      assetName: matches[0],
      exact: matches[0] === fileName,
      candidates,
    };
  }

  const listed = available
    .slice(0, MAX_ASSETS_IN_MESSAGE)
    .map((name) => `"${name}"`)
    .join(", ");
  const suffix =
    available.length > MAX_ASSETS_IN_MESSAGE
      ? `, … (${available.length} assets total)`
      : "";

  throw new ManifestError(
    `no release asset matches the manifest download URL file name "${fileName}". ` +
      `Tried: ${candidates.map((name) => `"${name}"`).join(", ")}. ` +
      `Assets present: ${listed}${suffix}.`,
  );
}

/**
 * Replaces only the file name of a download URL, keeping scheme, host, path
 * prefix, query and fragment untouched.
 *
 * @param {string} url
 * @param {string} assetName
 * @returns {string}
 */
export function rewriteAssetName(url, assetName) {
  if (!isNonEmptyString(assetName) || assetName.includes("/")) {
    throw new ManifestError(`invalid release asset name: ${assetName}`);
  }
  let parsed;
  try {
    parsed = new URL(url);
  } catch {
    throw new ManifestError(`update URL is not an absolute URL: ${url}`);
  }
  const prefix = parsed.pathname.slice(0, parsed.pathname.lastIndexOf("/") + 1);
  if (!prefix) {
    throw new ManifestError(`update URL does not contain a directory: ${url}`);
  }
  return `${parsed.origin}${prefix}${encodeURIComponent(assetName)}${parsed.search}${parsed.hash}`;
}

/**
 * Asserts that a download URL points at the expected release tag.
 *
 * @param {string} url
 * @param {string} tag
 * @returns {void}
 */
export function assertDownloadUrlTag(url, tag) {
  if (!isNonEmptyString(tag)) {
    throw new ManifestError("a release tag is required");
  }
  let parsed;
  try {
    parsed = new URL(url);
  } catch {
    throw new ManifestError(`update URL is not an absolute URL: ${url}`);
  }
  let pathname;
  try {
    pathname = decodeURIComponent(parsed.pathname);
  } catch {
    pathname = parsed.pathname;
  }
  if (!pathname.includes(`/releases/download/${tag}/`)) {
    throw new ManifestError(
      `update URL does not point at release tag ${tag}: ${url}`,
    );
  }
}

/**
 * Normalizes a manifest so its download URL names a real release asset.
 *
 * @param {object} manifest Parsed latest.json.
 * @param {{ assetNames: string[], tag?: string, version?: string, repo?: string }} options
 * @returns {{
 *   changed: boolean,
 *   before: string,
 *   after: string,
 *   assetName: string,
 *   version: string,
 *   manifest: object,
 * }}
 */
export function normalizeManifest(manifest, options) {
  const { assetNames, tag, version, repo = DEFAULT_REPO } = options ?? {};
  if (!Array.isArray(assetNames) || assetNames.length === 0) {
    throw new ManifestError("a non-empty release asset list is required");
  }

  const validated = validateManifest(manifest, { expectedVersion: version, repo });
  if (tag) {
    assertDownloadUrlTag(validated.platform.url, tag);
  }

  const match = matchAssetName(validated.platform.url, assetNames);
  const before = validated.platform.url;
  const after = match.exact ? before : rewriteAssetName(before, match.assetName);

  const next = structuredClone(manifest);
  next.platforms[DEFAULT_PLATFORM].url = after;

  return {
    changed: before !== after,
    before,
    after,
    assetName: match.assetName,
    version: validated.version,
    manifest: next,
  };
}

/**
 * Extracts asset names from any of the shapes used by the GitHub API, a saved
 * API response, or a hand-written fixture.
 *
 * Accepted inputs:
 *   - `[{ name }]`, `["name"]`
 *   - `{ assets: [...] }` (GitHub release object)
 *   - `{ assetNames: [...] }`
 *
 * @param {unknown} payload
 * @param {string} [label]
 * @returns {string[]}
 */
export function parseReleaseAssetNames(payload, label = "release asset list") {
  let entries;
  if (Array.isArray(payload)) {
    entries = payload;
  } else if (payload && typeof payload === "object") {
    if (Array.isArray(payload.assets)) {
      entries = payload.assets;
    } else if (Array.isArray(payload.assetNames)) {
      entries = payload.assetNames;
    }
  }
  if (!entries) {
    throw new ManifestError(
      `could not find an asset list in ${label}; expected { "assets": [...] } or an array`,
    );
  }

  const names = entries
    .map((entry) =>
      typeof entry === "string"
        ? entry
        : entry && typeof entry.name === "string"
          ? entry.name
          : null,
    )
    .filter(isNonEmptyString);

  if (names.length === 0) {
    throw new ManifestError(`no release assets found in ${label}`);
  }
  return [...new Set(names)];
}

/**
 * Performs a HEAD request with a short retry loop (GitHub's CDN needs a moment
 * after an upload). Only HTTP 200 counts as success; every other status and
 * every transport error is retried, and the final failure is returned rather
 * than thrown so callers can choose the exit path.
 *
 * @param {string} url
 * @param {{
 *   fetchImpl?: typeof fetch,
 *   attempts?: number,
 *   delayMs?: number,
 *   sleep?: (ms: number) => Promise<unknown>,
 *   timeoutMs?: number,
 * }} [options]
 * @returns {Promise<{
 *   ok: boolean,
 *   status: number,
 *   attempts: number,
 *   history: Array<{ attempt: number, status: number, error: string | null }>,
 *   message?: string,
 * }>}
 */
export async function headWithRetry(url, options = {}) {
  const {
    fetchImpl = globalThis.fetch,
    attempts = DEFAULT_HEAD_ATTEMPTS,
    delayMs = DEFAULT_HEAD_DELAY_MS,
    sleep: sleepImpl = sleep,
    timeoutMs = HEAD_TIMEOUT_MS,
  } = options;

  if (typeof fetchImpl !== "function") {
    throw new ManifestError("no fetch implementation is available for the HEAD check");
  }
  if (!Number.isInteger(attempts) || attempts < 1) {
    throw new ManifestError(
      `head attempts must be a positive integer, got ${String(attempts)}`,
    );
  }
  if (!Number.isFinite(delayMs) || delayMs < 0) {
    throw new ManifestError(
      `head retry delay must be a non-negative number, got ${String(delayMs)}`,
    );
  }

  const history = [];
  for (let attempt = 1; attempt <= attempts; attempt += 1) {
    let status = 0;
    let errorMessage = null;
    try {
      const response = await fetchImpl(url, {
        method: "HEAD",
        redirect: "follow",
        headers: { "User-Agent": USER_AGENT },
        signal: AbortSignal.timeout(timeoutMs),
      });
      status = response.status;
    } catch (cause) {
      errorMessage = String(cause && cause.message ? cause.message : cause);
    }

    history.push({ attempt, status, error: errorMessage });
    if (status === 200) {
      return { ok: true, status, attempts: attempt, history };
    }
    if (attempt < attempts) {
      await sleepImpl(delayMs);
    }
  }

  const last = history[history.length - 1];
  const detail = last.error ? `request failed: ${last.error}` : `HTTP ${last.status}`;
  return {
    ok: false,
    status: last.status,
    attempts: history.length,
    history,
    message: `download URL did not return HTTP 200 after ${history.length} attempt(s) (${detail}): ${url}`,
  };
}

/**
 * Lists the asset names of a GitHub release through the REST API.
 *
 * Transport failures, HTTP 429 and HTTP 5xx are retried with exponential
 * backoff; HTTP 401/403 and 404 are terminal and reported immediately. Every
 * failure path throws ManifestError with an actionable message.
 *
 * @param {{
 *   repo?: string,
 *   tag: string,
 *   token?: string,
 *   fetchImpl?: typeof fetch,
 *   apiBase?: string,
 *   attempts?: number,
 *   delayMs?: number,
 *   sleep?: (ms: number) => Promise<unknown>,
 *   timeoutMs?: number,
 * }} options
 * @returns {Promise<string[]>}
 */
export async function fetchReleaseAssets(options) {
  const {
    repo = DEFAULT_REPO,
    tag,
    token,
    fetchImpl = globalThis.fetch,
    apiBase = "https://api.github.com",
    attempts = DEFAULT_API_ATTEMPTS,
    delayMs = DEFAULT_API_DELAY_MS,
    sleep: sleepImpl = sleep,
    timeoutMs = API_TIMEOUT_MS,
  } = options ?? {};

  if (!isNonEmptyString(tag)) {
    throw new ManifestError("a release tag is required to list release assets");
  }
  if (typeof fetchImpl !== "function") {
    throw new ManifestError("no fetch implementation is available for the GitHub API");
  }
  if (!Number.isInteger(attempts) || attempts < 1) {
    throw new ManifestError(
      `API attempts must be a positive integer, got ${String(attempts)}`,
    );
  }
  if (!Number.isFinite(delayMs) || delayMs < 0) {
    throw new ManifestError(
      `API retry delay must be a non-negative number, got ${String(delayMs)}`,
    );
  }

  const url = `${apiBase}/repos/${repo}/releases/tags/${encodeURIComponent(tag)}`;
  const headers = {
    Accept: "application/vnd.github+json",
    "User-Agent": USER_AGENT,
    "X-GitHub-Api-Version": "2022-11-28",
  };
  if (token) {
    headers.Authorization = `Bearer ${token}`;
  }

  let lastTransportError = null;
  let lastStatus = 0;

  for (let attempt = 1; attempt <= attempts; attempt += 1) {
    try {
      const response = await fetchImpl(url, {
        method: "GET",
        redirect: "follow",
        headers,
        signal: AbortSignal.timeout(timeoutMs),
      });
      lastStatus = response.status;

      if (response.status === 200) {
        let payload;
        try {
          payload = await response.json();
        } catch (cause) {
          throw new ManifestError(
            `unreadable release payload for ${tag}: ${cause && cause.message ? cause.message : cause}`,
          );
        }
        return parseReleaseAssetNames(payload, `release ${tag}`);
      }

      if (response.status === 401 || response.status === 403) {
        const hint = token
          ? "the token lacks the 'repo' scope or has expired"
          : "no token was supplied and the release is not public";
        throw new ManifestError(
          `GitHub API rejected the request with HTTP ${response.status} for ${tag}: ${hint}`,
        );
      }

      if (response.status === 404) {
        throw new ManifestError(
          `release ${tag} was not found in ${repo} (HTTP 404); check the tag name and that the release is published`,
        );
      }

      const retryable = response.status === 429 || response.status >= 500;
      if (!retryable) {
        throw new ManifestError(
          `GitHub API returned HTTP ${response.status} while reading release ${tag}`,
        );
      }
      lastTransportError = null;
    } catch (cause) {
      if (cause instanceof ManifestError) {
        throw cause;
      }
      lastTransportError = String(cause && cause.message ? cause.message : cause);
    }

    if (attempt < attempts) {
      await sleepImpl(delayMs * 2 ** (attempt - 1));
    }
  }

  const detail = lastTransportError
    ? `request failed: ${lastTransportError}`
    : `HTTP ${lastStatus}`;
  throw new ManifestError(
    `could not read release ${tag} from ${repo} after ${attempts} attempt(s) (${detail})`,
  );
}

/**
 * Size of a zip local file header: the fixed fields only, excluding the
 * variable-length name and extra fields.
 */
export const ZIP_LOCAL_HEADER_LENGTH = 30;

const ZIP_LOCAL_SIGNATURE = 0x04034b50;
const ZIP_METHOD_STORE = 0;

/**
 * Parses the fixed part of a zip local file header.
 *
 * Tauri v2's Windows updater decodes the NSIS updater archive with a reader that
 * only supports Stored entries; a Deflate archive aborts the update with
 * `i/o error: compression method not supported: 8`. The method field lives at
 * offsets 8-9 (little endian) of the local file header, so two bytes are enough
 * to fail closed before an update is ever offered.
 *
 * @param {Uint8Array} buffer At least the first 30 bytes of the archive.
 * @returns {{ method: number, flags: number, compressedSize: number, nameLength: number }}
 */
export function parseZipLocalHeader(buffer) {
  const bytes = buffer instanceof Uint8Array ? buffer : new Uint8Array(buffer ?? []);
  if (bytes.length < ZIP_LOCAL_HEADER_LENGTH) {
    throw new ManifestError(
      `archive is too short for a zip local header: ${bytes.length} byte(s), expected at least ${ZIP_LOCAL_HEADER_LENGTH}`,
    );
  }
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const signature = view.getUint32(0, true);
  if (signature !== ZIP_LOCAL_SIGNATURE) {
    throw new ManifestError(
      `archive does not start with a zip local file header (signature 0x${signature.toString(16).padStart(8, "0")})`,
    );
  }
  return {
    method: view.getUint16(8, true),
    flags: view.getUint16(6, true),
    compressedSize: view.getUint32(18, true),
    nameLength: view.getUint16(26, true),
  };
}

/**
 * Throws unless a zip local file header uses Stored (method 0) compression.
 *
 * @param {Uint8Array} buffer At least the first 30 bytes of the archive.
 * @param {string} [label] Human readable archive name for error messages.
 * @returns {{ method: number, flags: number, compressedSize: number, nameLength: number }}
 */
export function assertStoredZipEntry(buffer, label = "updater archive") {
  const header = parseZipLocalHeader(buffer);
  if (header.method !== ZIP_METHOD_STORE) {
    throw new ManifestError(
      `${label} uses zip compression method ${header.method}; the Tauri updater only accepts Stored (method 0) entries`,
    );
  }
  return header;
}

/**
 * Downloads the first 30 bytes of a published archive and asserts the entry is
 * Stored (method 0). Failures are returned rather than thrown so the CLI owns
 * the exit path, matching `headWithRetry`.
 *
 * @param {string} url
 * @param {{ fetchImpl?: typeof fetch, timeoutMs?: number }} [options]
 * @returns {Promise<{ ok: boolean, status: number, method: number | null, message?: string }>}
 */
export async function checkStoredZipArchive(url, options = {}) {
  const { fetchImpl = globalThis.fetch, timeoutMs = HEAD_TIMEOUT_MS } = options;

  if (typeof fetchImpl !== "function") {
    throw new ManifestError("no fetch implementation is available for the archive check");
  }

  let status = 0;
  let bytes;
  try {
    const response = await fetchImpl(url, {
      method: "GET",
      redirect: "follow",
      headers: {
        "User-Agent": USER_AGENT,
        Range: `bytes=0-${ZIP_LOCAL_HEADER_LENGTH - 1}`,
      },
      signal: AbortSignal.timeout(timeoutMs),
    });
    status = response.status;
    if (status !== 200 && status !== 206) {
      return {
        ok: false,
        status,
        method: null,
        message: `could not read the updater archive header: HTTP ${status} for ${url}`,
      };
    }
    const body = new Uint8Array(await response.arrayBuffer());
    bytes = body.subarray(0, ZIP_LOCAL_HEADER_LENGTH);
  } catch (cause) {
    const detail = cause && cause.message ? cause.message : String(cause);
    return {
      ok: false,
      status,
      method: null,
      message: `could not read the updater archive header: request failed: ${detail}`,
    };
  }

  let header;
  try {
    header = parseZipLocalHeader(bytes);
  } catch (error) {
    return { ok: false, status, method: null, message: error.message };
  }

  if (header.method !== ZIP_METHOD_STORE) {
    return {
      ok: false,
      status,
      method: header.method,
      message:
        `updater archive uses zip compression method ${header.method}; ` +
        "the Tauri updater only accepts Stored (method 0) entries",
    };
  }

  return { ok: true, status, method: header.method };
}
