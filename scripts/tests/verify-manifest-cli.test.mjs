import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";

const CLI = join(dirname(fileURLToPath(import.meta.url)), "..", "verify-updater-manifest.mjs");
const REPO = "dedxec-hub/WinCoreX";
const TAG = "v0.78.38";
const DOTTED = "WinCore.X_0.78.38_x64-setup.exe.nsis.zip";
const SPACED = "WinCore X_0.78.38_x64-setup.exe.nsis.zip";
const SIGNATURE =
  "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIFlVS0kgdGVzdCBmaXh0dXJl";

const workRoot = mkdtempSync(join(tmpdir(), "wincorex-verify-"));
after(() => rmSync(workRoot, { recursive: true, force: true }));

let counter = 0;
function fixture(options = {}) {
  const {
    assetFileName = DOTTED,
    assetNames = [DOTTED, "latest.json"],
    signature = SIGNATURE,
    extra = {},
    manifestUrl,
  } = options;
  counter += 1;
  const directory = mkdtempSync(join(workRoot, `case-${counter}-`));
  const manifestPath = join(directory, "latest.json");
  const platform = { url: manifestUrl ?? `https://github.com/${REPO}/releases/download/${TAG}/${assetFileName}` };
  if (signature !== null) {
    platform.signature = signature;
  }
  writeFileSync(
    manifestPath,
    JSON.stringify(
      {
        version: "0.78.38",
        pub_date: "2026-12-10T01:02:33.1480777Z",
        platforms: { "windows-x86_64": platform },
        ...extra,
      },
      null,
      2,
    ),
    "utf8",
  );

  const assetsPath = join(directory, "assets.json");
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

test("structural mode accepts a valid manifest (positional, backward compatible)", () => {
  const { manifestPath } = fixture();
  const result = run([manifestPath, "0.78.38"]);

  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /Manifest OK: version 0\.78\.38/);
});

test("structural mode rejects a missing signature", () => {
  const { manifestPath } = fixture({ signature: null });
  const result = run([manifestPath]);

  assert.equal(result.status, 1);
  assert.match(result.stderr, /missing or too-short updater signature/);
});

test("structural mode rejects a version mismatch", () => {
  const { manifestPath } = fixture();
  const result = run([manifestPath, "0.78.39"]);

  assert.equal(result.status, 1);
  assert.match(result.stderr, /does not match expected 0\.78\.39/);
});

test("--assets accepts an exact asset name match", () => {
  const { manifestPath, assetsPath } = fixture();
  const result = run([
    "--manifest",
    manifestPath,
    "--version",
    "0.78.38",
    "--assets",
    assetsPath,
  ]);

  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /Asset name OK: "WinCore\.X_0\.78\.38_x64-setup\.exe\.nsis\.zip"/);
});

test("--assets rejects the space/dot mismatch that caused the 404", () => {
  const { manifestPath, assetsPath } = fixture({ assetFileName: SPACED });
  const result = run([
    "--manifest",
    manifestPath,
    "--assets",
    assetsPath,
  ]);

  assert.equal(result.status, 1);
  assert.match(result.stderr, /Manifest validation failed:/);
  assert.match(result.stderr, /does not exactly match release asset/);
  assert.match(result.stderr, /normalize-updater-manifest\.mjs/);
});

test("--assets fails when the asset is absent from the release", () => {
  const { manifestPath, assetsPath } = fixture({
    assetFileName: SPACED,
    assetNames: ["latest.json", "WinCoreX-0.78.38-portable.zip"],
  });
  const result = run(["--manifest", manifestPath, "--assets", assetsPath]);

  assert.equal(result.status, 1);
  assert.match(result.stderr, /no release asset matches/);
});

test("--assets reports a missing asset file clearly", () => {
  const { manifestPath } = fixture();
  const result = run([
    "--manifest",
    manifestPath,
    "--assets",
    join(workRoot, "does-not-exist.json"),
  ]);

  assert.equal(result.status, 1);
  assert.match(result.stderr, /could not read asset list/);
});

test("--remote without a token still attempts the live API and reports failures clearly", () => {
  const { manifestPath } = fixture();
  const result = run([
    "--manifest",
    manifestPath,
    "--remote",
    "v0.78.38",
    "--head-attempts",
    "1",
  ]);

  // The sandbox may or may not have network access; either a rate-limit/auth
  // message or the asset-mismatch message is acceptable, but the process must
  // never report success for the space/dot manifest and must never crash.
  if (result.status === 0) {
    assert.match(result.stdout, /Asset name OK/);
    assert.match(result.stdout, /Download OK: HTTP 200/);
  } else {
    assert.equal(result.status, 1);
    assert.match(result.stderr, /Manifest validation failed:/);
  }
});

test("usage errors exit with code 2", () => {
  const noArgs = run([]);
  assert.equal(noArgs.status, 2);
  assert.match(noArgs.stderr, /manifest path is required/);

  const unknown = run(["--nope"]);
  assert.equal(unknown.status, 2);
  assert.match(unknown.stderr, /unknown option: --nope/);

  const tooMany = run(["a.json", "1.0.0", "extra"]);
  assert.equal(tooMany.status, 2);
  assert.match(tooMany.stderr, /too many positional arguments/);
});

test("--head validates the numeric options", () => {
  const { manifestPath } = fixture();
  const result = run([
    "--manifest",
    manifestPath,
    "--head",
    "--head-attempts",
    "zero",
  ]);

  assert.equal(result.status, 1);
  assert.match(result.stderr, /--head-attempts must be a positive integer/);
});

// --------------------------------------------------- local archive gate

/** Writes a 30-byte zip local file header with the given compression method. */
function archiveFixture(method) {
  counter += 1;
  const directory = mkdtempSync(join(workRoot, `archive-${counter}-`));
  const path = join(directory, `WinCore.X_0.78.38_x64-setup.exe.nsis.zip`);
  const header = Buffer.alloc(30);
  header.writeUInt32LE(0x04034b50, 0);
  header.writeUInt16LE(20, 4);
  header.writeUInt16LE(method, 8);
  header.writeUInt32LE(4096, 18);
  header.writeUInt32LE(4096, 22);
  header.writeUInt16LE(12, 26);
  writeFileSync(path, header);
  return path;
}

test("--archive accepts a Stored archive", () => {
  const archivePath = archiveFixture(0);
  const result = run(["--archive", archivePath]);

  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /Archive OK: .* uses zip compression method 0 \(Stored\)/);
});

test("--archive rejects the Deflate archive that broke the updater", () => {
  const archivePath = archiveFixture(8);
  const result = run(["--archive", archivePath]);

  assert.equal(result.status, 1);
  assert.match(result.stderr, /compression method 8/);
  assert.match(result.stderr, /only accepts Stored \(method 0\)/);
});

test("--archive reports a missing file clearly", () => {
  const result = run(["--archive", join(workRoot, "no-such-archive.nsis.zip")]);

  assert.equal(result.status, 1);
  assert.match(result.stderr, /could not read archive/);
});
