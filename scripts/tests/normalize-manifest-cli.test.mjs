import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";

const CLI = join(dirname(fileURLToPath(import.meta.url)), "..", "normalize-updater-manifest.mjs");
const REPO = "dedxec-hub/WinCoreX";
const TAG = "v0.78.38";
const DOTTED = "WinCore.X_0.78.38_x64-setup.exe.nsis.zip";
const SPACED = "WinCore X_0.78.38_x64-setup.exe.nsis.zip";
const SIGNATURE =
  "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIFlVS0kgdGVzdCBmaXh0dXJl";

const workRoot = mkdtempSync(join(tmpdir(), "wincorex-normalize-"));
after(() => rmSync(workRoot, { recursive: true, force: true }));

let counter = 0;
function fixture(assetFileName, assetNames = [assetFileName, "latest.json"]) {
  counter += 1;
  const directory = mkdtempSync(join(workRoot, `case-${counter}-`));
  const manifestPath = join(directory, "latest.json");
  const assetsPath = join(directory, "assets.json");
  writeFileSync(
    manifestPath,
    JSON.stringify(
      {
        version: "0.78.38",
        pub_date: "2026-12-10T01:02:33.1480777Z",
        platforms: {
          "windows-x86_64": {
            signature: SIGNATURE,
            url: `https://github.com/${REPO}/releases/download/${TAG}/${assetFileName}`,
          },
        },
      },
      null,
      2,
    ),
    "utf8",
  );
  writeFileSync(
    assetsPath,
    JSON.stringify({ assets: assetNames.map((name) => ({ name })) }, null, 2),
    "utf8",
  );
  return { directory, manifestPath, assetsPath };
}

function run(args) {
  return spawnSync(process.execPath, [CLI, ...args], {
    encoding: "utf8",
    env: { ...process.env, GITHUB_TOKEN: "", GH_TOKEN: "" },
  });
}

function readManifest(path) {
  return JSON.parse(readFileSync(path, "utf8"));
}

test("dry run reports the rewrite and leaves the manifest untouched", () => {
  const { manifestPath, assetsPath } = fixture(SPACED, [DOTTED, "latest.json"]);
  const before = readFileSync(manifestPath, "utf8");

  const result = run([
    "--manifest",
    manifestPath,
    "--tag",
    TAG,
    "--version",
    "0.78.38",
    "--assets",
    assetsPath,
    "--dry-run",
  ]);

  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /Manifest download URL will be normalized/);
  assert.match(result.stdout, /before: .*WinCore X_0\.78\.38/);
  assert.match(result.stdout, /after:  .*WinCore\.X_0\.78\.38/);
  assert.match(result.stdout, /Dry run: manifest not modified/);
  assert.equal(readFileSync(manifestPath, "utf8"), before);
});

test("rewrite updates the file in place and skips the upload by default", () => {
  const { manifestPath, assetsPath } = fixture(SPACED, [DOTTED, "latest.json"]);

  const result = run([
    "--manifest",
    manifestPath,
    "--tag",
    TAG,
    "--version",
    "0.78.38",
    "--assets",
    assetsPath,
  ]);

  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /Wrote normalized manifest/);
  assert.match(result.stdout, /Upload skipped \(pass --upload/);

  const manifest = readManifest(manifestPath);
  const url = manifest.platforms["windows-x86_64"].url;
  assert.equal(
    url,
    `https://github.com/${REPO}/releases/download/${TAG}/${DOTTED}`,
  );
  assert.ok(!url.includes(" "), "normalized URL must not contain a raw space");
  assert.equal(manifest.version, "0.78.38");
  assert.equal(manifest.platforms["windows-x86_64"].signature, SIGNATURE);
});

test("--output writes a new file and preserves the original", () => {
  const { directory, manifestPath, assetsPath } = fixture(SPACED, [DOTTED]);
  const outputPath = join(directory, "latest.normalized.json");
  const before = readFileSync(manifestPath, "utf8");

  const result = run([
    "--manifest",
    manifestPath,
    "--tag",
    TAG,
    "--assets",
    assetsPath,
    "--output",
    outputPath,
  ]);

  assert.equal(result.status, 0, result.stderr);
  assert.equal(readFileSync(manifestPath, "utf8"), before);
  assert.equal(
    readManifest(outputPath).platforms["windows-x86_64"].url,
    `https://github.com/${REPO}/releases/download/${TAG}/${DOTTED}`,
  );
});

test("an already correct manifest is a no-op", () => {
  const { manifestPath, assetsPath } = fixture(DOTTED, [DOTTED]);
  const before = readFileSync(manifestPath, "utf8");

  const result = run([
    "--manifest",
    manifestPath,
    "--tag",
    TAG,
    "--assets",
    assetsPath,
  ]);

  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /already references a published asset/);
  assert.equal(readFileSync(manifestPath, "utf8"), before);
});

test("a missing release asset fails with an actionable message", () => {
  const { manifestPath, assetsPath } = fixture(SPACED, ["latest.json"]);

  const result = run([
    "--manifest",
    manifestPath,
    "--tag",
    TAG,
    "--assets",
    assetsPath,
  ]);

  assert.equal(result.status, 1);
  assert.match(result.stderr, /normalize-updater-manifest failed:/);
  assert.match(result.stderr, /no release asset matches/);
  // The message must name the file that was looked for, so operators can act.
  assert.match(result.stderr, /WinCore X_0\.78\.38_x64-setup\.exe\.nsis\.zip/);
});

test("an ambiguous asset name fails instead of guessing", () => {
  const { manifestPath, assetsPath } = fixture(SPACED, [SPACED, DOTTED]);

  const result = run([
    "--manifest",
    manifestPath,
    "--tag",
    TAG,
    "--assets",
    assetsPath,
  ]);

  assert.equal(result.status, 1);
  assert.match(result.stderr, /ambiguous update URL file name/);
});

test("a tag mismatch is rejected before any rewrite", () => {
  const { manifestPath, assetsPath } = fixture(DOTTED, [DOTTED]);

  const result = run([
    "--manifest",
    manifestPath,
    "--tag",
    "v0.78.39",
    "--assets",
    assetsPath,
  ]);

  assert.equal(result.status, 1);
  assert.match(result.stderr, /does not point at release tag v0\.78\.39/);
});

test("usage errors exit with code 2", () => {
  const missingTag = run(["--manifest", "x.json"]);
  assert.equal(missingTag.status, 2);
  assert.match(missingTag.stderr, /--tag is required/);

  const unknown = run(["--manifest", "x.json", "--tag", TAG, "--nope"]);
  assert.equal(unknown.status, 2);
  assert.match(unknown.stderr, /unknown option: --nope/);

  const noArgs = run([]);
  assert.equal(noArgs.status, 2);
  assert.match(noArgs.stderr, /--manifest is required/);
});

test("--help prints usage and exits cleanly", () => {
  const result = run(["--help"]);
  assert.equal(result.status, 0);
  assert.match(result.stdout, /normalize-updater-manifest\.mjs --manifest/);
});
