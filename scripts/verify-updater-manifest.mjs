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
if (typeof platform.url !== "string") {
  fail("missing update URL");
}
if (!platform.url.startsWith("https://")) {
  fail(`update URL must use HTTPS: ${platform.url}`);
}
if (!platform.url.endsWith(".zip")) {
  fail(`update URL must point at an NSIS updater archive: ${platform.url}`);
}
if (
  !platform.url.includes(
    "github.com/dedxec-hub/WinCoreX/releases/",
  )
) {
  fail(`update URL does not belong to the WinCoreX repository: ${platform.url}`);
}

console.log(
  `Manifest OK: version ${manifest.version}, windows-x86_64 signature present, HTTPS asset URL present.`,
);
