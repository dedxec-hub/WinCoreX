#!/usr/bin/env node
/**
 * Builds the Tauri v2 NSIS updater archive for the Windows updater.
 *
 * Why this exists
 * ---------------
 * Tauri v2's Windows updater reads the archive with a zip reader that only
 * accepts Stored entries. A Deflate entry aborts the update with
 * `i/o error: compression method not supported: 8`.
 *
 * Neither PowerShell's `ZipArchive.CreateEntry(..., NoCompression)` nor
 * `Compress-Archive` can produce Stored entries: .NET always writes method 8
 * (NoCompression merely sets the Deflate level to 0). `tauri build` produces
 * the archive itself when it signs, but a manually packaged release has to
 * write the zip container by hand, which is what this script does.
 *
 * Usage:
 *   node scripts/package-updater-archive.mjs \
 *     --exe "src-tauri/target/release/bundle/nsis/WinCore X_0.78.43_x64-setup.exe" \
 *     --out "release/WinCore.X_0.78.43_x64-setup.exe.nsis.zip"
 *
 * Exit codes: 0 written and verified, 1 failure, 2 usage error.
 */
import { readFileSync, writeFileSync, statSync, mkdirSync } from "node:fs";
import { basename, dirname, resolve } from "node:path";

const LOCAL_SIG = 0x04034b50;
const CENTRAL_SIG = 0x02014b50;
const EOCD_SIG = 0x06054b50;
const VERSION_NEEDED = 20;
const METHOD_STORE = 0;

const CRC_TABLE = (() => {
  const table = new Int32Array(256);
  for (let index = 0; index < 256; index += 1) {
    let value = index;
    for (let bit = 0; bit < 8; bit += 1) {
      value = value & 1 ? 0xedb88320 ^ (value >>> 1) : value >>> 1;
    }
    table[index] = value;
  }
  return table;
})();

/** @param {Buffer} buffer @returns {number} */
function crc32(buffer) {
  let crc = -1;
  for (let index = 0; index < buffer.length; index += 1) {
    crc = CRC_TABLE[(crc ^ buffer[index]) & 0xff] ^ (crc >>> 8);
  }
  return (crc ^ -1) >>> 0;
}

/**
 * Converts a local timestamp to the MS-DOS date/time pair stored in zip
 * headers. Two-second resolution; years before 1980 are clamped.
 *
 * @param {Date} date
 * @returns {{ dosTime: number, dosDate: number }}
 */
function toDosDateTime(date) {
  const year = Math.max(1980, date.getFullYear());
  const dosDate =
    (((year - 1980) & 0x7f) << 9) | (((date.getMonth() + 1) & 0x0f) << 5) | (date.getDate() & 0x1f);
  const dosTime =
    ((date.getHours() & 0x1f) << 11) |
    ((date.getMinutes() & 0x3f) << 5) |
    ((date.getSeconds() >> 1) & 0x1f);
  return { dosTime, dosDate };
}

/**
 * @param {Buffer} payload
 * @param {string} entryName
 * @param {Date} modified
 * @returns {Buffer}
 */
function buildStoredZip(payload, entryName, modified) {
  const nameBytes = Buffer.from(entryName, "utf8");
  // Bit 11 marks UTF-8 names; ASCII-only names stay unmarked for maximum
  // compatibility with older readers (the product name has a space but no
  // non-ASCII characters).
  const flags = /^[\x20-\x7e]*$/.test(entryName) ? 0 : 0x0800;
  const crc = crc32(payload);
  const { dosTime, dosDate } = toDosDateTime(modified);

  const local = Buffer.alloc(30);
  local.writeUInt32LE(LOCAL_SIG, 0);
  local.writeUInt16LE(VERSION_NEEDED, 4);
  local.writeUInt16LE(flags, 6);
  local.writeUInt16LE(METHOD_STORE, 8);
  local.writeUInt16LE(dosTime, 10);
  local.writeUInt16LE(dosDate, 12);
  local.writeUInt32LE(crc, 14);
  local.writeUInt32LE(payload.length, 18);
  local.writeUInt32LE(payload.length, 22);
  local.writeUInt16LE(nameBytes.length, 26);
  local.writeUInt16LE(0, 28);

  const central = Buffer.alloc(46);
  central.writeUInt32LE(CENTRAL_SIG, 0);
  central.writeUInt16LE(VERSION_NEEDED, 4);
  central.writeUInt16LE(VERSION_NEEDED, 6);
  central.writeUInt16LE(flags, 8);
  central.writeUInt16LE(METHOD_STORE, 10);
  central.writeUInt16LE(dosTime, 12);
  central.writeUInt16LE(dosDate, 14);
  central.writeUInt32LE(crc, 16);
  central.writeUInt32LE(payload.length, 20);
  central.writeUInt32LE(payload.length, 24);
  central.writeUInt16LE(nameBytes.length, 28);
  central.writeUInt16LE(0, 30);
  central.writeUInt16LE(0, 32);
  central.writeUInt16LE(0, 34);
  central.writeUInt16LE(0, 36);
  central.writeUInt32LE(0, 38);
  central.writeUInt32LE(0, 42);

  const centralRecord = Buffer.concat([central, nameBytes]);
  const centralOffset = local.length + nameBytes.length + payload.length;

  const eocd = Buffer.alloc(22);
  eocd.writeUInt32LE(EOCD_SIG, 0);
  eocd.writeUInt16LE(0, 4);
  eocd.writeUInt16LE(0, 6);
  eocd.writeUInt16LE(1, 8);
  eocd.writeUInt16LE(1, 10);
  eocd.writeUInt32LE(centralRecord.length, 12);
  eocd.writeUInt32LE(centralOffset, 16);
  eocd.writeUInt16LE(0, 20);

  return Buffer.concat([local, nameBytes, payload, centralRecord, eocd]);
}

/**
 * Reads back the archive and fails closed unless the single entry is Stored,
 * names the payload, and matches the payload's size and CRC.
 *
 * @param {Buffer} archive
 * @param {Buffer} payload
 * @param {string} entryName
 * @returns {{ method: number, crc: number, size: number, name: string }}
 */
function verifyStoredZip(archive, payload, entryName) {
  const index = archive.lastIndexOf(Buffer.from([0x50, 0x4b, 0x01, 0x02]));
  if (index < 0) {
    throw new Error("generated archive has no central directory record");
  }
  const method = archive.readUInt16LE(index + 10);
  const crc = archive.readUInt32LE(index + 16);
  const compressedSize = archive.readUInt32LE(index + 20);
  const uncompressedSize = archive.readUInt32LE(index + 24);
  const nameLength = archive.readUInt16LE(index + 28);
  const name = archive.subarray(index + 46, index + 46 + nameLength).toString("utf8");

  if (method !== METHOD_STORE) {
    throw new Error(`generated entry uses compression method ${method}, expected ${METHOD_STORE}`);
  }
  if (name !== entryName) {
    throw new Error(`generated entry name ${JSON.stringify(name)} != ${JSON.stringify(entryName)}`);
  }
  if (compressedSize !== payload.length || uncompressedSize !== payload.length) {
    throw new Error(
      `generated entry sizes ${compressedSize}/${uncompressedSize} != payload ${payload.length}`,
    );
  }
  if (crc !== crc32(payload)) {
    throw new Error("generated entry CRC does not match the payload");
  }
  if (archive.readUInt32LE(0) !== LOCAL_SIG) {
    throw new Error("generated archive has no local file header");
  }
  const localMethod = archive.readUInt16LE(8);
  if (localMethod !== METHOD_STORE) {
    throw new Error(`local header uses compression method ${localMethod}, expected ${METHOD_STORE}`);
  }
  return { method, crc, size: uncompressedSize, name };
}

function parseArgs(argv) {
  const options = {};
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "-h" || arg === "--help") {
      options.help = true;
      continue;
    }
    if (!arg.startsWith("--")) {
      throw new UsageError(`unexpected argument: ${arg}`);
    }
    const name = arg.slice(2);
    if (name !== "exe" && name !== "out" && name !== "entry") {
      throw new UsageError(`unknown option: --${name}`);
    }
    const value = argv[index + 1];
    if (typeof value !== "string" || value === "" || value.startsWith("--")) {
      throw new UsageError(`missing value for --${name}`);
    }
    options[name] = value;
    index += 1;
  }
  return options;
}

class UsageError extends Error {}

const USAGE = `Usage:
  node scripts/package-updater-archive.mjs --exe <setup.exe> --out <archive.nsis.zip> [--entry <name>]

Options:
  --exe <path>    NSIS setup executable to package (required).
  --out <path>    Updater archive to write (required).
  --entry <name>  Entry name inside the archive (default: the exe file name).
  -h, --help      Show this help.`;

function main() {
  let options;
  try {
    options = parseArgs(process.argv.slice(2));
  } catch (error) {
    if (error instanceof UsageError) {
      console.error(`package-updater-archive: ${error.message}`);
      console.error(USAGE);
      process.exit(2);
    }
    throw error;
  }
  if (options.help) {
    console.log(USAGE);
    return;
  }
  if (!options.exe || !options.out) {
    console.error("package-updater-archive: --exe and --out are required");
    console.error(USAGE);
    process.exit(2);
  }

  const exePath = resolve(options.exe);
  const outPath = resolve(options.out);
  const payload = readFileSync(exePath);
  const modified = statSync(exePath).mtime;
  const entryName = options.entry ?? basename(exePath);
  if (entryName.includes("/") || entryName.includes("\\")) {
    console.error("package-updater-archive: --entry must not contain a path separator");
    process.exit(2);
  }

  const archive = buildStoredZip(payload, entryName, modified);
  const check = verifyStoredZip(archive, payload, entryName);

  mkdirSync(dirname(outPath), { recursive: true });
  writeFileSync(outPath, archive);

  console.log(`Updater archive written: ${outPath}`);
  console.log(`Entry: ${check.name} (method ${check.method} / stored)`);
  console.log(`Size: ${archive.length} bytes (payload ${payload.length} bytes)`);
  console.log(`CRC32: ${check.crc.toString(16).padStart(8, "0")}`);
}

main();
