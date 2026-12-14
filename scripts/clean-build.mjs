import { existsSync, readdirSync, rmSync, statSync } from "node:fs";
import { dirname, join, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

const scriptDir = dirname(fileURLToPath(import.meta.url));
const root = resolve(scriptDir, "..");
const args = new Set(process.argv.slice(2));
const dryRun = args.has("--dry-run");
const includeRelease = args.has("--all");

const targets = [
  "dist",
  "src-tauri/target",
  "node_modules/.vite",
  "tsconfig.tsbuildinfo",
  "tsconfig.node.tsbuildinfo",
];

if (includeRelease) {
  targets.push("release");
}

function sizeOf(path) {
  const stat = statSync(path);
  if (!stat.isDirectory()) {
    return stat.size;
  }

  let total = 0;
  for (const entry of readdirSync(path)) {
    total += sizeOf(join(path, entry));
  }
  return total;
}

function removeTarget(relativePath) {
  const target = resolve(root, relativePath);
  const rootPrefix = root.endsWith(sep) ? root : `${root}${sep}`;

  if (!target.startsWith(rootPrefix)) {
    throw new Error(`Refusing to remove path outside the project: ${target}`);
  }

  if (!existsSync(target)) {
    console.log(`skip ${relativePath} (not found)`);
    return 0;
  }

  const bytes = sizeOf(target);
  if (!dryRun) {
    rmSync(target, { recursive: true, force: true });
  }

  const action = dryRun ? "would remove" : "removed";
  console.log(`${action} ${relativePath} (${(bytes / 1024 / 1024).toFixed(2)} MB)`);
  return bytes;
}

console.log(`Project: ${root}`);
console.log(dryRun ? "Dry run: no files will be deleted." : "Cleaning generated build output.");
console.log(
  `Protected: source code, node_modules dependencies, Git history, signing keys, and release artifacts${
    includeRelease ? " (--all overrides release protection)" : ""
  }.`,
);

let freed = 0;
for (const target of targets) {
  freed += removeTarget(target);
}

console.log(`${dryRun ? "Would free" : "Freed"} ${(freed / 1024 / 1024).toFixed(2)} MB.`);
if (dryRun) {
  console.log("Run 'npm run clean' to delete these paths, or 'npm run clean:all' to also remove release/.");
}
