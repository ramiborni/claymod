/**
 * Builds single-file claymod-bridge binaries with `bun build --compile`.
 *   bun scripts/compile.ts            this machine only
 *   bun scripts/compile.ts --all      every release target (see targets.ts)
 * Cross-compiling downloads the Bun runtime for each target once.
 */
import { join } from "node:path";
import { binaryName, TARGET_NAMES, TARGETS, type TargetName } from "./targets";

const root = join(import.meta.dir, "..");
const all = process.argv.includes("--all");
const host = `${process.platform === "win32" ? "windows" : process.platform}-${process.arch}`;
const names = all ? TARGET_NAMES : [host];

for (const name of names) {
  const target = TARGETS[name as TargetName];
  if (!target) {
    console.error(`No release target for ${name}. Use --all to build the supported ones.`);
    process.exit(1);
  }
  // Bun adds ".exe" itself for Windows targets.
  const outfile = join(root, "dist", all ? `claymod-bridge-${name}` : "claymod-bridge");
  const result = Bun.spawnSync(
    [
      "bun",
      "build",
      join(root, "src/cli.ts"),
      "--compile",
      "--minify",
      `--target=${target}`,
      "--outfile",
      outfile,
    ],
    { stdout: "inherit", stderr: "inherit" },
  );
  if (result.exitCode !== 0) process.exit(result.exitCode ?? 1);
  const built = all
    ? binaryName(name as TargetName)
    : `claymod-bridge${name.startsWith("windows") ? ".exe" : ""}`;
  console.log(`✓ ${name}: ${join(root, "dist", built)}`);
}
