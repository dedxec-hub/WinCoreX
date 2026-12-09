#!/usr/bin/env node
/**
 * Cryptographically verifies Tauri updater artifacts against the Minisign
 * public key configured in tauri.conf.json.
 *
 * Usage:
 *   node scripts/verify-updater-signature.mjs \
 *     --config src-tauri/tauri.conf.json \
 *     --archive path/to/app.nsis.zip \
 *     --signature path/to/app.nsis.zip.sig
 *
 *   node scripts/verify-updater-signature.mjs \
 *     --config src-tauri/tauri.conf.json \
 *     --archive path/to/app.nsis.zip \
 *     --manifest path/to/latest.json
 *
 * When both --signature and --manifest are supplied, the manifest signature
 * must match the local .sig file as well as the archive bytes.
 *
 * The script only reads the public key from tauri.conf.json. It never reads or
 * prints the signing private key, its password, or any signature contents.
 */
import {
  createHash,
  createPublicKey,
  verify as verifyEd25519,
} from "node:crypto";
import { readFileSync } from "node:fs";
import { basename } from "node:path";

const ED25519_SPKI_PREFIX = Buffer.from("302a300506032b6570032100", "hex");
const TRUSTED_COMMENT_PREFIX = "trusted comment: ";

function fail(message) {
  console.error(`Updater signature verification failed: ${message}`);
  process.exit(1);
}

function showUsage() {
  console.log(
    [
      "Usage:",
      "  node scripts/verify-updater-signature.mjs --config <tauri.conf.json> --archive <file> --signature <file.sig>",
      "  node scripts/verify-updater-signature.mjs --config <tauri.conf.json> --archive <file> --manifest <latest.json> [--signature <file.sig>]",
    ].join("\n"),
  );
}

function parseArgs(argv) {
  const options = {};
  const allowed = new Set(["config", "archive", "signature", "manifest"]);

  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--help" || arg === "-h") {
      showUsage();
      process.exit(0);
    }
    if (!arg.startsWith("--")) {
      fail(`unexpected argument: ${arg}`);
    }

    const name = arg.slice(2);
    if (!allowed.has(name)) {
      fail(`unknown option: --${name}`);
    }
    if (Object.prototype.hasOwnProperty.call(options, name)) {
      fail(`option --${name} was provided more than once`);
    }

    const value = argv[index + 1];
    if (typeof value !== "string" || !value || value.startsWith("--")) {
      fail(`missing value for --${name}`);
    }
    options[name] = value;
    index += 1;
  }

  return options;
}

function decodeBase64(value, label) {
  if (typeof value !== "string") {
    fail(`${label} is missing`);
  }

  const compact = value.replace(/\s+/g, "");
  if (!compact || !/^[A-Za-z0-9+/]+={0,2}$/.test(compact)) {
    fail(`${label} is not valid base64`);
  }

  const decoded = Buffer.from(compact, "base64");
  if (decoded.length === 0) {
    fail(`${label} is empty`);
  }

  const canonical = decoded.toString("base64").replace(/=+$/, "");
  if (canonical !== compact.replace(/=+$/, "")) {
    fail(`${label} is not canonical base64`);
  }

  return decoded;
}

// Tauri CLI 2.13.0+ writes the .sig file as Base64 of the 4-line Minisign text.
// Returns null when the value is not valid canonical Base64 (no throw / no exit).
function safeDecodeBase64(value) {
  if (typeof value !== "string") {
    return null;
  }
  const compact = value.replace(/\s+/g, "");
  if (!compact || !/^[A-Za-z0-9+/]+={0,2}$/.test(compact)) {
    return null;
  }
  try {
    const decoded = Buffer.from(compact, "base64");
    if (decoded.length === 0) {
      return null;
    }
    const canonical = decoded.toString("base64").replace(/=+$/, "");
    if (canonical !== compact.replace(/=+$/, "")) {
      return null;
    }
    return decoded;
  } catch {
    return null;
  }
}

function readSignatureFile(path, label) {
  let raw;
  try {
    raw = readFile(path, label);
  } catch (error) {
    fail(`could not read ${label} ${path}: ${error.message}`);
  }

  const text = raw.toString("utf8").replace(/^\uFEFF/, "");

  // Plain-text Minisign format: 4 lines beginning with "untrusted comment:".
  if (text.trimStart().startsWith("untrusted comment:")) {
    return parseSignature(text, label);
  }

  // Tauri CLI 2.13.0+: Base64(4-line Minisign text).
  const decoded = safeDecodeBase64(text.trim());
  if (decoded) {
    const decodedText = decoded.toString("utf8").replace(/^\uFEFF/, "");
    if (decodedText.trimStart().startsWith("untrusted comment:")) {
      return parseSignature(decodedText, label);
    }
  }

  fail(
    `${label} is not a valid Minisign signature file (plain text or Base64 encoded)`,
  );
}

function readJson(path, label) {
  try {
    return JSON.parse(
      readFileSync(path, "utf8").replace(/^\uFEFF/, ""),
    );
  } catch (error) {
    fail(`could not read ${label} ${path}: ${error.message}`);
  }
}

function loadPublicKey(configPath) {
  const config = readJson(configPath, "Tauri config");
  const encoded = config?.plugins?.updater?.pubkey;
  if (typeof encoded !== "string" || !encoded.trim()) {
    fail("tauri.conf.json does not contain plugins.updater.pubkey");
  }

  const outer = decodeBase64(encoded, "configured updater public key");
  const text = outer.toString("utf8").replace(/^\uFEFF/, "");

  let keyBytes;
  if (text.startsWith("untrusted comment:")) {
    const lines = text
      .split(/\r?\n/)
      .map((line) => line.trim())
      .filter(Boolean);
    if (lines.length < 2 || !lines[0].startsWith("untrusted comment:")) {
      fail("configured updater public key is malformed");
    }
    keyBytes = decodeBase64(
      lines[1],
      "configured updater public key",
    );
  } else {
    keyBytes = outer;
  }

  if (keyBytes.length !== 42) {
    fail(
      `configured updater public key has unexpected length ${keyBytes.length}`,
    );
  }

  const algorithm = keyBytes.subarray(0, 2).toString("ascii");
  if (algorithm !== "Ed" && algorithm !== "ED") {
    fail(
      `configured updater public key uses unsupported algorithm ${JSON.stringify(algorithm)}`,
    );
  }

  return {
    keyId: keyBytes.subarray(2, 10),
    key: keyBytes.subarray(10, 42),
  };
}

function normalizeSignatureText(text) {
  return String(text)
    .replace(/^\uFEFF/, "")
    .replace(/\r\n?/g, "\n")
    .trim();
}

function parseSignature(text, label) {
  const normalized = normalizeSignatureText(text);
  const lines = normalized.split("\n");
  if (lines.length !== 4) {
    fail(`${label} must contain exactly 4 lines (found ${lines.length})`);
  }

  const [untrustedComment, signatureLine, trustedComment, globalLine] = lines;
  if (!untrustedComment.startsWith("untrusted comment: ")) {
    fail(`${label} has an invalid untrusted comment line`);
  }
  if (!trustedComment.startsWith(TRUSTED_COMMENT_PREFIX)) {
    fail(`${label} has an invalid trusted comment line`);
  }

  const signature = decodeBase64(signatureLine, `${label} signature`);
  if (signature.length !== 74) {
    fail(`${label} signature has unexpected length ${signature.length}`);
  }

  const globalSignature = decodeBase64(
    globalLine,
    `${label} global signature`,
  );
  if (globalSignature.length !== 64) {
    fail(
      `${label} global signature has unexpected length ${globalSignature.length}`,
    );
  }

  const algorithm = signature.subarray(0, 2).toString("ascii");
  let prehashed;
  if (algorithm === "ED") {
    prehashed = true;
  } else if (algorithm === "Ed") {
    prehashed = false;
  } else {
    fail(
      `${label} uses unsupported signature algorithm ${JSON.stringify(algorithm)}`,
    );
  }

  return {
    normalized,
    keyId: signature.subarray(2, 10),
    signature: signature.subarray(10, 74),
    globalSignature,
    trustedComment: trustedComment.slice(TRUSTED_COMMENT_PREFIX.length),
    prehashed,
  };
}

function signatureFromManifest(manifestPath) {
  const manifest = readJson(manifestPath, "updater manifest");
  const platform = manifest?.platforms?.["windows-x86_64"];
  if (!platform || typeof platform !== "object") {
    fail("updater manifest is missing platforms.windows-x86_64");
  }
  if (
    typeof platform.signature !== "string" ||
    !platform.signature.trim()
  ) {
    fail("updater manifest is missing platforms.windows-x86_64.signature");
  }

  const decoded = decodeBase64(
    platform.signature,
    "updater manifest signature",
  )
    .toString("utf8")
    .replace(/^\uFEFF/, "");

  if (!decoded.startsWith("untrusted comment:")) {
    fail("updater manifest signature does not contain a Minisign signature");
  }

  return parseSignature(decoded, "updater manifest signature");
}

function verifyArchiveSignature(data, publicKey, signature, label) {
  if (!publicKey.keyId.equals(signature.keyId)) {
    fail(
      `${label} was created with a different key than plugins.updater.pubkey`,
    );
  }

  const message = signature.prehashed
    ? createHash("blake2b512").update(data).digest()
    : data;

  let keyObject;
  try {
    keyObject = createPublicKey({
      key: Buffer.concat([ED25519_SPKI_PREFIX, publicKey.key]),
      format: "der",
      type: "spki",
    });
  } catch (error) {
    fail(`could not load configured Ed25519 public key: ${error.message}`);
  }

  if (!verifyEd25519(null, message, keyObject, signature.signature)) {
    fail(`${label} does not match the updater archive`);
  }

  const trustedComment = Buffer.from(signature.trustedComment, "utf8");
  const globalMessage = Buffer.concat([
    signature.signature,
    trustedComment,
  ]);
  if (
    !verifyEd25519(
      null,
      globalMessage,
      keyObject,
      signature.globalSignature,
    )
  ) {
    fail(`${label} trusted comment is not valid`);
  }

  return signature.prehashed ? "prehashed" : "legacy";
}

function readFile(path, label) {
  try {
    return readFileSync(path);
  } catch (error) {
    fail(`could not read ${label} ${path}: ${error.message}`);
  }
}

function main() {
  const options = parseArgs(process.argv.slice(2));
  const configPath = options.config ?? "src-tauri/tauri.conf.json";

  if (!options.archive) {
    fail("--archive is required");
  }
  if (!options.signature && !options.manifest) {
    fail("--signature or --manifest is required");
  }

  const publicKey = loadPublicKey(configPath);
  const archive = readFile(options.archive, "updater archive");

  const fileSignature = options.signature
    ? readSignatureFile(options.signature, "signature file")
    : null;

  const manifestSignature = options.manifest
    ? signatureFromManifest(options.manifest)
    : null;

  if (
    fileSignature &&
    manifestSignature &&
    fileSignature.normalized !== manifestSignature.normalized
  ) {
    fail(
      "updater manifest signature does not match the signed .sig file",
    );
  }

  if (fileSignature) {
    const mode = verifyArchiveSignature(
      archive,
      publicKey,
      fileSignature,
      "signature file",
    );
    console.log(
      `Updater signature OK: ${basename(options.archive)} verified with plugins.updater.pubkey (${mode}).`,
    );
  }

  if (manifestSignature) {
    const mode = verifyArchiveSignature(
      archive,
      publicKey,
      manifestSignature,
      "updater manifest signature",
    );
    console.log(
      `Updater manifest signature OK: ${basename(options.manifest)} matches ${basename(options.archive)} (${mode}).`,
    );
  }
}

main();
