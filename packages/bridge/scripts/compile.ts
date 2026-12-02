/**
 * Builds an optimised claymod-bridge with cargo into dist/.
 *   bun scripts/compile.ts                    this machine: dist/claymod-bridge[.exe]
 *   bun scripts/compile.ts --target <name>    one release target (see targets.ts), when its
 *                                             Rust target is installed: dist/claymod-bridge-<name>
 * Releases build every target on its own runner (.github/workflows/release.yml).
 */
import { copyFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import { binaryName, TARGETS, type TargetName } from "./targets";

const root = join(import.meta.dir, "..");
const flag = process.argv.indexOf("--target");
const name = flag >= 0 ? process.argv[flag + 1] : undefined;
if (name !== undefined && !(name in TARGETS)) {
  console.error(`Unknown target "${name}". Use one of: ${Object.keys(TARGETS).join(", ")}.`);
  process.exit(2);
}
const target = name ? TARGETS[name as TargetName].rust : undefined;
const command = [
  "cargo",
  "build",
  "--release",
  "--locked",
  ...(target ? ["--target", target] : []),
];
console.log(`$ ${command.join(" ")}`);
const result = Bun.spawnSync(command, { cwd: root, stdout: "inherit", stderr: "inherit" });
if (result.exitCode !== 0) process.exit(result.exitCode ?? 1);

const windows = name ? name.startsWith("windows") : process.platform === "win32";
const built = join(
  root,
  "target",
  target ?? "",
  "release",
  `claymod-bridge${windows ? ".exe" : ""}`,
);
const output = join(
  root,
  "dist",
  name ? binaryName(name as TargetName) : `claymod-bridge${windows ? ".exe" : ""}`,
);
mkdirSync(join(root, "dist"), { recursive: true });
copyFileSync(built, output);
console.log(`✓ ${output}`);
