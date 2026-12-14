#!/usr/bin/env node
/**
 * Validates a Tauri v2 updater manifest (latest.json) before or after a release.
 *
 * Usage:
 *   node scripts/verify-updater-manifest.mjs <path-to-latest.json> [expected-version]
 *   node scripts/verify-updater-manifest.mjs --manifest latest.json --version 0.78.38
 *   node scripts/verify-updater-manifest.mjs latest.json 0.78.38 --remote v0.78.38
 *   node scripts/verify-updater-manifest.mjs latest.json 0.78.38 --assets release.json
 *
 * Modes:
 *   (default)      Structural checks only: version, pub_date, signature, and an
 *                  HTTPS NSIS archive URL in the WinCoreX repository.
 *   --assets FILE  Structural checks plus an exact match between the URL's file
 *                  name and a saved GitHub release payload (offline).
 *   --remote TAG   Structural checks plus a live GitHub API asset lookup and an
 *                  HTTP HEAD request that must return 200. Retries cover CDN
 *                  lag after an upload.
 *   --head         Force the HEAD check for the URL in the manifest.
 *
 * The script never prints signing keys or signature contents; it only reports
 * whether the manifest contains the fields and asset name the updater needs.
 *
 * Exit codes: 0 valid, 1 invalid, 2 usage error.
 */
import { readFileSync } from "node:fs";
import {
  DEFAULT_HEAD_ATTEMPTS,
  DEFAULT_HEAD_DELAY_MS,
  DEFAULT_REPO,
  ManifestError,
  assertDownloadUrlTag,
  assertStoredZipEntry,
  assetFileName,
  checkStoredZipArchive,
  fetchReleaseAssets,
  headWithRetry,
  matchAssetName,
  parseJsonText,
  parseReleaseAssetNames,
  validateManifest,
} from "./lib/updater-assets.mjs";

const USAGE = `Usage:
  node scripts/verify-updater-manifest.mjs <latest.json> [version]
  node scripts/verify-updater-manifest.mjs --manifest <latest.json> [options]
  node scripts/verify-updater-manifest.mjs --archive <setup.exe.nsis.zip>

Options:
  --manifest <path>     Manifest to verify (or pass it as the first argument).
  --version <semver>    Expected application version (or second argument).
  --remote <tag>        Check the live release: asset name match, Stored zip
                        header and HTTP HEAD 200.
  --assets <path>       Check the asset name against a saved GitHub release payload.
  --head                Force the HTTP HEAD check on the manifest download URL.
  --zip                 Force the Stored (method 0) zip header check on the
                        manifest download URL.
  --archive <path>      Check a local .nsis.zip file uses Stored (method 0) and
                        exit; no manifest is needed.
  --head-attempts <n>   HEAD attempts, default ${DEFAULT_HEAD_ATTEMPTS}.
  --head-delay-ms <ms>  Delay between HEAD attempts, default ${DEFAULT_HEAD_DELAY_MS}.
  --repo <owner/name>   Repository, default ${DEFAULT_REPO}
  -h, --help            Show this help.`;

const VALUE_OPTIONS = new Set([
  "manifest",
  "version",
  "remote",
  "assets",
  "archive",
  "repo",
  "head-attempts",
  "head-delay-ms",
]);
const FLAG_OPTIONS = new Set(["head", "zip", "help"]);

function usageError(message) {
  console.error(`verify-updater-manifest: ${message}`);
  console.error(USAGE);
  process.exit(2);
}

function parseArgs(argv) {
  const options = { positionals: [] };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "-h") {
      options.help = true;
      continue;
    }
    if (!arg.startsWith("--")) {
      options.positionals.push(arg);
      continue;
    }
    const name = arg.slice(2);
    if (FLAG_OPTIONS.has(name)) {
      if (Object.prototype.hasOwnProperty.call(options, name)) {
        usageError(`option --${name} was provided more than once`);
      }
      options[name] = true;
      continue;
    }
    if (!VALUE_OPTIONS.has(name)) {
      usageError(`unknown option: --${name}`);
    }
    if (Object.prototype.hasOwnProperty.call(options, name)) {
      usageError(`option --${name} was provided more than once`);
    }
    const value = argv[index + 1];
    if (typeof value !== "string" || value === "" || value.startsWith("--")) {
      usageError(`missing value for --${name}`);
    }
    options[name] = value;
    index += 1;
  }
  if (options.positionals.length > 2) {
    usageError(
      `too many positional arguments: ${options.positionals.slice(2).join(" ")}`,
    );
  }
  return options;
}

function readTextFile(path, label) {
  try {
    return readFileSync(path, "utf8");
  } catch (error) {
    throw new ManifestError(`could not read ${label} ${path}: ${error.message}`);
  }
}

function parsePositiveInteger(value, label, fallback) {
  if (value === undefined) {
    return fallback;
  }
  const parsed = Number(value);
  if (!Number.isInteger(parsed) || parsed < 1) {
    throw new ManifestError(`${label} must be a positive integer, got ${value}`);
  }
  return parsed;
}

function parseNonNegativeNumber(value, label, fallback) {
  if (value === undefined) {
    return fallback;
  }
  const parsed = Number(value);
  if (!Number.isFinite(parsed) || parsed < 0) {
    throw new ManifestError(`${label} must be a non-negative number, got ${value}`);
  }
  return parsed;
}

async function main() {
  const options = parseArgs(process.argv.slice(2));
  if (options.help) {
    console.log(USAGE);
    process.exit(0);
  }

  const manifestPath = options.manifest ?? options.positionals[0];
  const expectedVersion = options.version ?? options.positionals[1];

  if (options.archive) {
    let buffer;
    try {
      buffer = readFileSync(options.archive);
    } catch (error) {
      throw new ManifestError(
        `could not read archive ${options.archive}: ${error.message}`,
      );
    }
    const header = assertStoredZipEntry(buffer, options.archive);
    console.log(
      `Archive OK: ${options.archive} uses zip compression method ${header.method} (Stored).`,
    );
    console.log(`Archive size: ${buffer.length} bytes, payload ${header.compressedSize} bytes.`);
    return;
  }

  if (!manifestPath) {
    usageError("a manifest path is required");
  }

  const repo = options.repo ?? DEFAULT_REPO;
  const manifest = parseJsonText(
    readTextFile(manifestPath, "manifest"),
    `manifest ${manifestPath}`,
  );
  const { version, platform } = validateManifest(manifest, {
    expectedVersion,
    repo,
  });

  if (options.remote) {
    assertDownloadUrlTag(platform.url, options.remote);
  }

  if (options.remote || options.assets) {
    const assetNames = options.assets
      ? parseReleaseAssetNames(
          parseJsonText(
            readTextFile(options.assets, "asset list"),
            `asset list ${options.assets}`,
          ),
          options.assets,
        )
      : await fetchReleaseAssets({
          repo,
          tag: options.remote,
          token: process.env.GITHUB_TOKEN ?? process.env.GH_TOKEN,
        });

    const match = matchAssetName(platform.url, assetNames);
    // Verification is the release gate, so it only accepts the exact name that
    // GitHub stores. A near-miss (space vs dot) must be fixed by
    // normalize-updater-manifest.mjs, never silently accepted here.
    if (!match.exact) {
      throw new ManifestError(
        `manifest download URL file name "${match.fileName}" does not exactly ` +
          `match release asset "${match.assetName}". Run ` +
          "scripts/normalize-updater-manifest.mjs to rewrite the manifest, " +
          "then verify again.",
      );
    }
    console.log(
      `Asset name OK: "${match.assetName}" exists in ${assetNames.length} release asset(s).`,
    );
  }

  if (options.remote || options.zip) {
    const zip = await checkStoredZipArchive(platform.url);
    if (!zip.ok) {
      throw new ManifestError(zip.message);
    }
    console.log(
      `Archive OK: "${assetFileName(platform.url)}" uses zip compression method ${zip.method} (Stored).`,
    );
  }

  if (options.remote || options.head) {
    const attempts = parsePositiveInteger(
      options["head-attempts"],
      "--head-attempts",
      DEFAULT_HEAD_ATTEMPTS,
    );
    const delayMs = parseNonNegativeNumber(
      options["head-delay-ms"],
      "--head-delay-ms",
      DEFAULT_HEAD_DELAY_MS,
    );

    const result = await headWithRetry(platform.url, { attempts, delayMs });
    if (!result.ok) {
      throw new ManifestError(result.message);
    }
    console.log(
      `Download OK: HTTP 200 after ${result.attempts} attempt(s) for ` +
        `"${assetFileName(platform.url)}".`,
    );
  }

  console.log(
    `Manifest OK: version ${version}, windows-x86_64 signature present, HTTPS asset URL present.`,
  );
}

main().catch((error) => {
  console.error(`Manifest validation failed: ${error.message}`);
  process.exit(1);
});
