#!/usr/bin/env node
/**
 * Validates a Tauri v2 updater manifest (latest.json) before or after a release.
 *
 * Usage:
 *   node scripts/verify-updater-manifest.mjs <path-to-latest.json> [expected-version]
 *
 * The script never prints signing keys or signatures; it only reports whether
 * the manifest contains the fields the updater requires.
 */
import { readFileSync } from "node:fs";

const [manifestPath, expectedVersion] = process.argv.slice(2);
if (!manifestPath) {
  console.error(
    "Usage: node scripts/verify-updater-manifest.mjs <latest.json> [version]",
  );
  process.exit(2);
}

function fail(message) {
  console.error(`Manifest validation failed: ${message}`);
  process.exit(1);
}

let manifest;
try {
  const raw = readFileSync(manifestPath, "utf8").replace(/^\uFEFF/, "");
  manifest = JSON.parse(raw);
} catch (error) {
  fail(`could not read ${manifestPath}: ${error.message}`);
}

if (typeof manifest.version !== "string" || !manifest.version.trim()) {
  fail("missing version");
}
if (!/^\d+\.\d+\.\d+([.-][0-9A-Za-z.-]+)?$/.test(manifest.version)) {
  fail(`version is not a valid semantic version: ${manifest.version}`);
}
if (
  expectedVersion &&
  manifest.version.replace(/^v/i, "") !== expectedVersion.replace(/^v/i, "")
) {
  fail(
    `manifest version ${manifest.version} does not match expected ${expectedVersion}`,
  );
}
if (
  typeof manifest.pub_date !== "string" ||
  Number.isNaN(Date.parse(manifest.pub_date))
) {
  fail("missing or invalid pub_date");
}
if (!manifest.platforms || typeof manifest.platforms !== "object") {
  fail("missing platforms object");
}

const platform = manifest.platforms["windows-x86_64"];
if (!platform || typeof platform !== "object") {
  fail("missing windows-x86_64 platform entry");
}
if (
  typeof platform.signature !== "string" ||
  platform.signature.trim().length < 40
) {
  fail("missing or too-short updater signature");
}
if (typeof platform.url !== "string" || !platform.url.trim()) {
  fail("missing update URL");
}

let parsedUrl;
try {
  parsedUrl = new URL(platform.url);
} catch {
  fail(`update URL is not valid: ${platform.url}`);
}

if (parsedUrl.protocol !== "https:") {
  fail(`update URL must use HTTPS: ${platform.url}`);
}

const host = parsedUrl.hostname;
if (host !== "github.com" && host !== "api.github.com") {
  fail(`update URL uses an unexpected domain: ${host}`);
}

const pathname = parsedUrl.pathname;

if (host === "github.com") {
  // Browser download URL:
  // https://github.com/dedxec-hub/WinCoreX/releases/download/v0.78.38/... .nsis.zip
  if (!pathname.includes("/dedxec-hub/WinCoreX/releases/")) {
    fail(`update URL does not belong to the WinCoreX repository: ${platform.url}`);
  }
  if (!pathname.endsWith(".zip")) {
    fail(`update URL must point at an NSIS updater archive (.zip): ${platform.url}`);
  }
} else {
  // GitHub API asset URL:
  // https://api.github.com/repos/dedxec-hub/WinCoreX/releases/assets/{id}
  if (!pathname.startsWith("/repos/dedxec-hub/WinCoreX/releases/assets/")) {
    fail(`update URL does not belong to the WinCoreX repository: ${platform.url}`);
  }
  const assetId = pathname.split("/").pop();
  if (!/^\d+$/.test(assetId)) {
    fail(`update URL has an invalid asset ID: ${assetId}`);
  }
}

console.log(
  `Manifest OK: version ${manifest.version}, windows-x86_64 signature present, HTTPS asset URL present.`,
);
