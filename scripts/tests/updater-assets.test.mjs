import assert from "node:assert/strict";
import { test } from "node:test";
import {
  ManifestError,
  ZIP_LOCAL_HEADER_LENGTH,
  assetFileName,
  assertDownloadUrlTag,
  assertStoredZipEntry,
  candidateAssetNames,
  checkStoredZipArchive,
  fetchReleaseAssets,
  headWithRetry,
  matchAssetName,
  normalizeManifest,
  parseJsonText,
  parseReleaseAssetNames,
  parseZipLocalHeader,
  rewriteAssetName,
  validateManifest,
} from "../lib/updater-assets.mjs";

const REPO = "dedxec-hub/WinCoreX";
const TAG = "v0.78.38";
const DOTTED = "WinCore.X_0.78.38_x64-setup.exe.nsis.zip";
const SPACED = "WinCore X_0.78.38_x64-setup.exe.nsis.zip";
const URL_SPACED = `https://github.com/${REPO}/releases/download/${TAG}/${SPACED}`;
const URL_DOTTED = `https://github.com/${REPO}/releases/download/${TAG}/${DOTTED}`;
const REAL_ASSETS = [
  "latest.json",
  "WinCore.X_0.78.38_x64-setup.exe",
  DOTTED,
  "WinCore.X_0.78.38_x64-setup.exe.nsis.zip.sig",
  "WinCore.X_0.78.38_x64-setup.exe.sig",
  "WinCoreX-0.78.38-portable.zip",
  "WinCoreX-0.78.38-portable.zip.sha256",
];
const SIGNATURE =
  "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIFlVS0kgdGVzdCBmaXh0dXJl";

function manifestWith(url, overrides = {}) {
  return {
    version: "0.78.38",
    pub_date: "2026-12-10T01:02:33.1480777Z",
    platforms: {
      "windows-x86_64": { signature: SIGNATURE, url },
    },
    ...overrides,
  };
}

function fakeFetch(responses) {
  const calls = [];
  const impl = async (url, init) => {
    calls.push({ url, init });
    const next = responses.shift();
    if (!next) {
      throw new Error("fake fetch ran out of responses");
    }
    if (next instanceof Error) {
      throw next;
    }
    return next;
  };
  impl.calls = calls;
  return impl;
}

function fakeResponse(status, body) {
  return {
    status,
    ok: status >= 200 && status < 300,
    json: async () => {
      if (body instanceof Error) {
        throw body;
      }
      return body;
    },
  };
}

// ---------------------------------------------------------------- parsing

test("parseJsonText strips a BOM and rejects malformed JSON", () => {
  assert.deepEqual(parseJsonText("\uFEFF{\"a\":1}"), { a: 1 });
  assert.throws(() => parseJsonText("{nope", "manifest"), /could not parse manifest/);
});

test("parseReleaseAssetNames accepts every supported payload shape", () => {
  assert.deepEqual(parseReleaseAssetNames([{ name: "a" }, "b", { name: "a" }]), [
    "a",
    "b",
  ]);
  assert.deepEqual(parseReleaseAssetNames({ assets: [{ name: "x.zip" }] }), [
    "x.zip",
  ]);
  assert.deepEqual(parseReleaseAssetNames({ assetNames: ["y.zip"] }), ["y.zip"]);
});

test("parseReleaseAssetNames fails closed on empty or unknown payloads", () => {
  assert.throws(() => parseReleaseAssetNames({ assets: [] }), /no release assets/);
  assert.throws(() => parseReleaseAssetNames({}), /could not find an asset list/);
  assert.throws(() => parseReleaseAssetNames(null), /could not find an asset list/);
});

// ------------------------------------------------------- manifest validation

test("validateManifest accepts a well formed manifest", () => {
  const result = validateManifest(manifestWith(URL_DOTTED), {
    expectedVersion: "0.78.38",
    repo: REPO,
  });
  assert.equal(result.version, "0.78.38");
  assert.equal(result.platform.url, URL_DOTTED);
});

test("validateManifest rejects structural problems", () => {
  const cases = [
    [{}, /missing version/],
    [manifestWith(URL_DOTTED, { version: "not-a-version" }), /not a valid semantic version/],
    [manifestWith(URL_DOTTED, { pub_date: "nope" }), /missing or invalid pub_date/],
    [{ version: "0.78.38", pub_date: "2026-12-10T00:00:00Z" }, /missing platforms object/],
    [
      { ...manifestWith(URL_DOTTED), platforms: { "windows-x86_64": { url: URL_DOTTED } } },
      /missing or too-short updater signature/,
    ],
    [manifestWith("http://github.com/x/releases/download/v1/a.zip"), /must use HTTPS/],
    [manifestWith(`https://github.com/${REPO}/releases/download/${TAG}/a.exe`), /NSIS updater archive/],
    [manifestWith("https://github.com/other/repo/releases/download/v1/a.zip"), /does not belong to/],
  ];
  for (const [manifest, expected] of cases) {
    assert.throws(() => validateManifest(manifest, { repo: REPO }), expected);
  }
});

test("validateManifest enforces the expected version", () => {
  assert.throws(
    () => validateManifest(manifestWith(URL_DOTTED), { expectedVersion: "0.78.39", repo: REPO }),
    /does not match expected 0.78.39/,
  );
});

// -------------------------------------------------------- name normalization

test("assetFileName decodes %20 and keeps a literal space", () => {
  const encoded = URL_DOTTED.replace(DOTTED, DOTTED.replace(/\./g, "."));
  assert.equal(assetFileName(URL_DOTTED), DOTTED);
  assert.equal(
    assetFileName(`https://github.com/${REPO}/releases/download/${TAG}/WinCore%20X_a.zip`),
    "WinCore X_a.zip",
  );
  assert.equal(assetFileName(encoded), DOTTED);
});

test("candidateAssetNames is ordered, deduplicated and never invents names", () => {
  assert.deepEqual(candidateAssetNames(DOTTED), [DOTTED]);
  assert.deepEqual(candidateAssetNames("A B.zip"), ["A B.zip", "A.B.zip", "A_B.zip", "A-B.zip"]);
  assert.deepEqual(candidateAssetNames("A.B.zip"), ["A.B.zip"]);
});

test("matchAssetName is exact when the dotted asset is already used", () => {
  const match = matchAssetName(URL_DOTTED, REAL_ASSETS);
  assert.equal(match.exact, true);
  assert.equal(match.assetName, DOTTED);
});

test("matchAssetName resolves the space/dot mismatch", () => {
  const match = matchAssetName(URL_SPACED, REAL_ASSETS);
  assert.equal(match.exact, false);
  assert.equal(match.fileName, SPACED);
  assert.equal(match.assetName, DOTTED);
});

test("matchAssetName resolves a percent-encoded space", () => {
  const encoded = `https://github.com/${REPO}/releases/download/${TAG}/${encodeURIComponent(SPACED)}`;
  assert.equal(matchAssetName(encoded, REAL_ASSETS).assetName, DOTTED);
});

test("matchAssetName fails closed when no asset matches", () => {
  assert.throws(
    () => matchAssetName(URL_SPACED, ["latest.json", "WinCoreX-0.78.38-portable.zip"]),
    (error) => {
      assert.ok(error instanceof ManifestError);
      assert.match(error.message, /no release asset matches/);
      assert.match(error.message, /WinCore X_0\.78\.38/);
      assert.match(error.message, /Assets present:/);
      return true;
    },
  );
});

test("matchAssetName rejects ambiguous matches instead of guessing", () => {
  assert.throws(
    () => matchAssetName(URL_SPACED, [SPACED, DOTTED]),
    /ambiguous update URL file name/,
  );
});

test("matchAssetName refuses an empty asset list", () => {
  assert.throws(() => matchAssetName(URL_DOTTED, []), /release has no assets/);
});

test("rewriteAssetName only replaces the final path segment", () => {
  assert.equal(rewriteAssetName(URL_SPACED, DOTTED), URL_DOTTED);
  assert.equal(
    rewriteAssetName("https://example.com/a/b/old.zip?x=1#f", "new.zip"),
    "https://example.com/a/b/new.zip?x=1#f",
  );
  assert.throws(() => rewriteAssetName(URL_SPACED, "a/b.zip"), /invalid release asset name/);
});

test("assertDownloadUrlTag pins the tag", () => {
  assert.doesNotThrow(() => assertDownloadUrlTag(URL_DOTTED, TAG));
  assert.throws(() => assertDownloadUrlTag(URL_DOTTED, "v0.78.39"), /does not point at release tag/);
});

// --------------------------------------------------------- normalizeManifest

test("normalizeManifest rewrites only the mismatched file name", () => {
  const manifest = manifestWith(URL_SPACED);
  const result = normalizeManifest(manifest, {
    assetNames: REAL_ASSETS,
    tag: TAG,
    version: "0.78.38",
    repo: REPO,
  });

  assert.equal(result.changed, true);
  assert.equal(result.before, URL_SPACED);
  assert.equal(result.after, URL_DOTTED);
  assert.equal(result.assetName, DOTTED);
  assert.equal(result.manifest.platforms["windows-x86_64"].url, URL_DOTTED);
  // The input object must not be mutated.
  assert.equal(manifest.platforms["windows-x86_64"].url, URL_SPACED);
  // Signature and metadata survive untouched.
  assert.equal(
    result.manifest.platforms["windows-x86_64"].signature,
    SIGNATURE,
  );
  assert.equal(result.manifest.version, "0.78.38");
  assert.equal(result.manifest.pub_date, "2026-12-10T01:02:33.1480777Z");
});

test("normalizeManifest is a no-op when the asset name already matches", () => {
  const result = normalizeManifest(manifestWith(URL_DOTTED), {
    assetNames: REAL_ASSETS,
    tag: TAG,
    version: "0.78.38",
    repo: REPO,
  });
  assert.equal(result.changed, false);
  assert.equal(result.after, URL_DOTTED);
});

test("normalizeManifest fails when the asset is missing", () => {
  assert.throws(
    () => normalizeManifest(manifestWith(URL_SPACED), {
      assetNames: ["latest.json"],
      tag: TAG,
      repo: REPO,
    }),
    /no release asset matches/,
  );
});

test("normalizeManifest fails on a tag mismatch", () => {
  assert.throws(
    () => normalizeManifest(manifestWith(URL_DOTTED), {
      assetNames: REAL_ASSETS,
      tag: "v0.78.39",
      repo: REPO,
    }),
    /does not point at release tag v0\.78\.39/,
  );
});

test("normalizeManifest fails on a version mismatch", () => {
  assert.throws(
    () => normalizeManifest(manifestWith(URL_DOTTED), {
      assetNames: REAL_ASSETS,
      tag: TAG,
      version: "0.78.39",
      repo: REPO,
    }),
    /does not match expected 0.78.39/,
  );
});

// ---------------------------------------------------------------- HEAD retry

test("headWithRetry returns immediately on HTTP 200", async () => {
  const fetchImpl = fakeFetch([fakeResponse(200)]);
  const sleeps = [];
  const result = await headWithRetry(URL_DOTTED, {
    fetchImpl,
    sleep: async (ms) => sleeps.push(ms),
  });

  assert.equal(result.ok, true);
  assert.equal(result.status, 200);
  assert.equal(result.attempts, 1);
  assert.deepEqual(sleeps, []);
});

test("headWithRetry retries 404 then succeeds on HTTP 200", async () => {
  const fetchImpl = fakeFetch([
    fakeResponse(404),
    fakeResponse(404),
    fakeResponse(200),
  ]);
  const sleeps = [];
  const result = await headWithRetry(URL_DOTTED, {
    fetchImpl,
    attempts: 3,
    delayMs: 5,
    sleep: async (ms) => sleeps.push(ms),
  });

  assert.equal(result.ok, true);
  assert.equal(result.status, 200);
  assert.equal(result.attempts, 3);
  assert.deepEqual(sleeps, [5, 5]);
  assert.deepEqual(
    result.history.map((entry) => entry.status),
    [404, 404, 200],
  );
  assert.equal(fetchImpl.calls[0].init.method, "HEAD");
});

test("headWithRetry fails after exhausting retries on 404", async () => {
  const fetchImpl = fakeFetch([
    fakeResponse(404),
    fakeResponse(404),
    fakeResponse(404),
  ]);
  const sleeps = [];
  const result = await headWithRetry(URL_SPACED, {
    fetchImpl,
    attempts: 3,
    delayMs: 1,
    sleep: async (ms) => sleeps.push(ms),
  });

  assert.equal(result.ok, false);
  assert.equal(result.status, 404);
  assert.equal(result.attempts, 3);
  assert.deepEqual(sleeps, [1, 1]);
  assert.match(result.message, /did not return HTTP 200 after 3 attempt/);
  assert.match(result.message, /HTTP 404/);
});

test("headWithRetry retries transport errors and 5xx responses", async () => {
  const fetchImpl = fakeFetch([
    new Error("ECONNRESET"),
    fakeResponse(503),
    fakeResponse(200),
  ]);
  const result = await headWithRetry(URL_DOTTED, {
    fetchImpl,
    attempts: 3,
    delayMs: 1,
    sleep: async () => {},
  });

  assert.equal(result.ok, true);
  assert.equal(result.attempts, 3);
  assert.equal(result.history[0].error, "ECONNRESET");
  assert.equal(result.history[1].status, 503);
});

test("headWithRetry reports the transport error on the final attempt", async () => {
  const fetchImpl = fakeFetch([new Error("ENOTFOUND")]);
  const result = await headWithRetry(URL_DOTTED, {
    fetchImpl,
    attempts: 1,
    sleep: async () => {},
  });

  assert.equal(result.ok, false);
  assert.equal(result.status, 0);
  assert.match(result.message, /request failed: ENOTFOUND/);
});

test("headWithRetry validates its options", async () => {
  await assert.rejects(
    () => headWithRetry(URL_DOTTED, { fetchImpl: fakeFetch([]), attempts: 0 }),
    /attempts must be a positive integer/,
  );
  await assert.rejects(
    () => headWithRetry(URL_DOTTED, { fetchImpl: null }),
    /no fetch implementation/,
  );
});

// ------------------------------------------------------- GitHub API listing

test("fetchReleaseAssets returns the published asset names", async () => {
  const fetchImpl = fakeFetch([
    fakeResponse(200, { assets: REAL_ASSETS.map((name) => ({ name })) }),
  ]);
  const names = await fetchReleaseAssets({
    repo: REPO,
    tag: TAG,
    token: "test-token",
    fetchImpl,
  });

  assert.deepEqual(names, REAL_ASSETS);
  assert.equal(
    fetchImpl.calls[0].url,
    `https://api.github.com/repos/${REPO}/releases/tags/${TAG}`,
  );
  assert.equal(fetchImpl.calls[0].init.headers.Authorization, "Bearer test-token");
});

test("fetchReleaseAssets explains 404, 403 and unreadable payloads", async () => {
  await assert.rejects(
    () => fetchReleaseAssets({ tag: TAG, fetchImpl: fakeFetch([fakeResponse(404)]) }),
    /release v0\.78\.38 was not found/,
  );
  await assert.rejects(
    () => fetchReleaseAssets({ tag: TAG, fetchImpl: fakeFetch([fakeResponse(403)]) }),
    /GitHub API rejected the request with HTTP 403/,
  );
  await assert.rejects(
    () =>
      fetchReleaseAssets({
        tag: TAG,
        fetchImpl: fakeFetch([fakeResponse(200, new Error("bad json"))]),
      }),
    /unreadable release payload/,
  );
});

test("fetchReleaseAssets requires a tag", async () => {
  await assert.rejects(() => fetchReleaseAssets({}), /release tag is required/);
});

// ------------------------------------------------------- Stored zip header

/** Builds a zip local file header with the given compression method. */
function zipHeader(method, { payloadSize = 1234, nameLength = 31 } = {}) {
  const header = Buffer.alloc(ZIP_LOCAL_HEADER_LENGTH);
  header.writeUInt32LE(0x04034b50, 0);
  header.writeUInt16LE(20, 4);
  header.writeUInt16LE(0, 6);
  header.writeUInt16LE(method, 8);
  header.writeUInt32LE(payloadSize, 18);
  header.writeUInt32LE(payloadSize, 22);
  header.writeUInt16LE(nameLength, 26);
  return new Uint8Array(header);
}

function fakeBinaryFetch(status, bytes) {
  const calls = [];
  const impl = async (url, init) => {
    calls.push({ url, init });
    return {
      status,
      ok: status >= 200 && status < 300,
      arrayBuffer: async () => bytes,
    };
  };
  impl.calls = calls;
  return impl;
}

test("parseZipLocalHeader reads the method field at offset 8", () => {
  assert.equal(parseZipLocalHeader(zipHeader(0)).method, 0);
  assert.equal(parseZipLocalHeader(zipHeader(8)).method, 8);
  assert.equal(parseZipLocalHeader(zipHeader(0)).compressedSize, 1234);
  assert.equal(parseZipLocalHeader(zipHeader(0, { nameLength: 31 })).nameLength, 31);
});

test("parseZipLocalHeader fails closed on short or non-zip data", () => {
  assert.throws(
    () => parseZipLocalHeader(new Uint8Array(12)),
    /too short for a zip local header/,
  );
  const notZip = zipHeader(0);
  notZip[0] = 0x00;
  assert.throws(
    () => parseZipLocalHeader(notZip),
    /does not start with a zip local file header/,
  );
});

test("assertStoredZipEntry accepts method 0 and rejects Deflate", () => {
  assert.equal(assertStoredZipEntry(zipHeader(0)).method, 0);
  assert.throws(
    () => assertStoredZipEntry(zipHeader(8), "release archive"),
    /release archive uses zip compression method 8; the Tauri updater only accepts Stored \(method 0\)/,
  );
});

test("checkStoredZipArchive accepts a published Stored archive", async () => {
  const fetchImpl = fakeBinaryFetch(206, zipHeader(0));
  const result = await checkStoredZipArchive(URL_DOTTED, { fetchImpl });

  assert.equal(result.ok, true);
  assert.equal(result.status, 206);
  assert.equal(result.method, 0);
  assert.equal(fetchImpl.calls[0].url, URL_DOTTED);
  // Only the header is requested, never the whole archive.
  assert.equal(fetchImpl.calls[0].init.headers.Range, "bytes=0-29");
});

test("checkStoredZipArchive rejects the Deflate archive that broke the updater", async () => {
  const result = await checkStoredZipArchive(URL_DOTTED, {
    fetchImpl: fakeBinaryFetch(206, zipHeader(8)),
  });

  assert.equal(result.ok, false);
  assert.equal(result.method, 8);
  assert.match(result.message, /compression method 8/);
  assert.match(result.message, /Stored \(method 0\)/);
});

test("checkStoredZipArchive reports download and payload failures", async () => {
  const missing = await checkStoredZipArchive(URL_DOTTED, {
    fetchImpl: fakeBinaryFetch(404, new Uint8Array()),
  });
  assert.equal(missing.ok, false);
  assert.match(missing.message, /HTTP 404/);

  const broken = await checkStoredZipArchive(URL_DOTTED, {
    fetchImpl: fakeBinaryFetch(200, new Uint8Array(4)),
  });
  assert.equal(broken.ok, false);
  assert.match(broken.message, /too short for a zip local header/);

  const offline = await checkStoredZipArchive(URL_DOTTED, {
    fetchImpl: async () => {
      throw new Error("ECONNRESET");
    },
  });
  assert.equal(offline.ok, false);
  assert.match(offline.message, /request failed: ECONNRESET/);
});
