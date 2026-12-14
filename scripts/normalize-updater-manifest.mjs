#!/usr/bin/env node
/**
 * Rewrites the download URL inside a Tauri v2 updater manifest so it names a
 * release asset that actually exists on GitHub.
 *
 * Background: `productName: "WinCore X"` makes Tauri emit
 * `WinCore X_<version>_x64-setup.exe.nsis.zip`, and that literal space is
 * copied into `latest.json`. GitHub stores the uploaded asset as
 * `WinCore.X_<version>_x64-setup.exe.nsis.zip`, so the updater used to request
 * a URL that returned HTTP 404. This script resolves the real name from the
 * release and rewrites only the file-name segment of the URL.
 *
 * Usage:
 *   node scripts/normalize-updater-manifest.mjs --manifest verify/latest.json \
 *     --tag v0.78.38 [--version 0.78.38] [--upload] [--dry-run]
 *
 *   node scripts/normalize-updater-manifest.mjs --manifest latest.json \
 *     --tag v0.78.38 --assets release-assets.json --output latest.normalized.json
 *
 * Behaviour:
 *   - Without `--upload` the manifest is rewritten on disk (or written to
 *     `--output`) and nothing is sent to GitHub. CI passes `--upload`.
 *   - `--dry-run` prints the diff and touches nothing.
 *   - No matching asset, or a match that is ambiguous, is a hard failure.
 *   - `--assets <file>` reads a saved GitHub release payload (or a plain list
 *     of names) instead of calling the API; used for offline verification.
 *
 * Exit codes: 0 success, 1 failure, 2 usage error.
 */
import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import {
  DEFAULT_REPO,
  ManifestError,
  fetchReleaseAssets,
  normalizeManifest,
  parseJsonText,
  parseReleaseAssetNames,
} from "./lib/updater-assets.mjs";

const USAGE = `Usage:
  node scripts/normalize-updater-manifest.mjs --manifest <latest.json> --tag <tag> [options]

Options:
  --manifest <path>   Manifest to normalize (required).
  --tag <tag>         Release tag whose assets must contain the download file (required).
  --version <semver>  Expected application version; the manifest must match it.
  --repo <owner/name> Repository, default: ${DEFAULT_REPO}
  --assets <path>     Read a saved GitHub release payload instead of calling the API.
  --output <path>     Write the normalized manifest here (default: rewrite --manifest).
  --dry-run           Show the change and exit without writing or uploading.
  --upload            Upload the normalized manifest with 'gh release upload --clobber'.
  -h, --help          Show this help.`;

const VALUE_OPTIONS = new Set([
  "manifest",
  "tag",
  "version",
  "repo",
  "assets",
  "output",
]);
const FLAG_OPTIONS = new Set(["dry-run", "upload", "help"]);

function usageError(message) {
  console.error(`normalize-updater-manifest: ${message}`);
  console.error(USAGE);
  process.exit(2);
}

function parseArgs(argv) {
  const options = {};
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "-h") {
      options.help = true;
      continue;
    }
    if (!arg.startsWith("--")) {
      usageError(`unexpected argument: ${arg}`);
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
  return options;
}

function readTextFile(path, label) {
  try {
    return readFileSync(path, "utf8");
  } catch (error) {
    throw new ManifestError(`could not read ${label} ${path}: ${error.message}`);
  }
}

function uploadManifest(tag, path) {
  // shell:false keeps paths with spaces safe; gh resolves from PATH on Windows.
  const result = spawnSync("gh", ["release", "upload", tag, path, "--clobber"], {
    encoding: "utf8",
    shell: false,
  });
  if (result.error) {
    throw new ManifestError(
      `could not run 'gh release upload': ${result.error.message}. ` +
        "Install the GitHub CLI or run without --upload.",
    );
  }
  if (result.status !== 0) {
    const detail = (result.stderr || result.stdout || "").trim();
    throw new ManifestError(
      `'gh release upload ${tag} ${path} --clobber' failed with exit code ` +
        `${result.status}${detail ? `: ${detail}` : ""}`,
    );
  }
}

async function main() {
  const options = parseArgs(process.argv.slice(2));
  if (options.help) {
    console.log(USAGE);
    process.exit(0);
  }
  if (!options.manifest) {
    usageError("--manifest is required");
  }
  if (!options.tag) {
    usageError("--tag is required");
  }

  const repo = options.repo ?? DEFAULT_REPO;
  const manifest = parseJsonText(
    readTextFile(options.manifest, "manifest"),
    `manifest ${options.manifest}`,
  );

  let assetNames;
  if (options.assets) {
    assetNames = parseReleaseAssetNames(
      parseJsonText(
        readTextFile(options.assets, "asset list"),
        `asset list ${options.assets}`,
      ),
      options.assets,
    );
  } else {
    assetNames = await fetchReleaseAssets({
      repo,
      tag: options.tag,
      token: process.env.GITHUB_TOKEN ?? process.env.GH_TOKEN,
    });
  }

  const result = normalizeManifest(manifest, {
    assetNames,
    tag: options.tag,
    version: options.version,
    repo,
  });

  if (!result.changed) {
    console.log(
      `Manifest already references a published asset: ${result.assetName}`,
    );
    console.log(`No change needed for ${options.manifest}.`);
    return;
  }

  console.log("Manifest download URL will be normalized:");
  console.log(`  before: ${result.before}`);
  console.log(`  after:  ${result.after}`);
  console.log(`  asset:  ${result.assetName} (${assetNames.length} assets checked)`);

  if (options["dry-run"]) {
    console.log("Dry run: manifest not modified, nothing uploaded.");
    return;
  }

  const outputPath = options.output ?? options.manifest;
  try {
    writeFileSync(outputPath, `${JSON.stringify(result.manifest, null, 2)}\n`, "utf8");
  } catch (error) {
    throw new ManifestError(
      `could not write normalized manifest ${outputPath}: ${error.message}`,
    );
  }
  console.log(`Wrote normalized manifest: ${outputPath}`);

  if (!options.upload) {
    console.log(
      "Upload skipped (pass --upload to publish the manifest with gh release upload).",
    );
    return;
  }

  uploadManifest(options.tag, outputPath);
  console.log(`Uploaded ${outputPath} to release ${options.tag} (clobber).`);
}

main().catch((error) => {
  const prefix = "normalize-updater-manifest failed: ";
  console.error(`${prefix}${error.message}`);
  process.exit(error instanceof ManifestError ? 1 : 1);
});
