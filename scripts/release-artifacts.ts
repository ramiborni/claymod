/**
 * Builds every release artifact into dist/release (the workflow calls this too, so a local run
 * is a real dry run):
 *   claymod-extension-<version>-chrome.zip     the extension, ready for the Chrome Web Store
 *   claymod-bridge-<version>-<os>-<arch>[.exe]  claymod-bridge for macOS, Linux and Windows,
 *                                               arm64 and x64 (packages/bridge/scripts/targets.ts),
 *                                               built natively per target by the release workflow
 *                                               into packages/bridge/dist
 *   claymod-bridge .deb / .rpm / .pkg.tar.zst   Linux packages, amd64 and arm64 (needs nfpm)
 *   SHA256SUMS                                  checksums of the files above
 * and dist/release-notes.md from this version's section of CHANGELOG.md.
 */
import { createHash } from "node:crypto";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import path from "node:path";
import { binaryName, TARGET_NAMES } from "../packages/bridge/scripts/targets";
import { releaseNotes } from "./changelog";
import { buildLinuxPackages } from "./linux-packages";

const root = path.resolve(import.meta.dir, "..");
const out = path.join(root, "dist/release");
const version: string = JSON.parse(
  readFileSync(path.join(root, "packages/extension/package.json"), "utf8"),
).version;

// Fail before the slow builds if this version's changes aren't written down. A dry run
// (RELEASE_DRY_RUN=1) builds anyway, so it works before the first release is cut.
const notesResult = releaseNotes(readFileSync(path.join(root, "CHANGELOG.md"), "utf8"), version);
if (!notesResult.ok && process.env.RELEASE_DRY_RUN !== "1") {
  throw new Error(`${notesResult.error} Run \`bun run release\` to cut a version from main.`);
}
const notes = notesResult.ok ? notesResult.value : `Dry run of ${version} (no changelog section).`;

function run(command: string[], cwd = root) {
  console.log(`$ ${command.join(" ")}`);
  const result = Bun.spawnSync(command, { cwd, stdout: "inherit", stderr: "inherit" });
  if (result.exitCode !== 0) throw new Error(`${command.join(" ")} failed (${result.exitCode})`);
}

rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });

// The extension zip (wxt zip also fetches and verifies the on-device model libraries).
const outputDir = path.join(root, "packages/extension/.output");
rmSync(outputDir, { recursive: true, force: true });
run(["bun", "run", "zip"], path.join(root, "packages/extension"));
const zip = readdirSync(outputDir).find((file) => file.endsWith("-chrome.zip"));
if (!zip) throw new Error("wxt zip produced no *-chrome.zip");
copyFileSync(path.join(outputDir, zip), path.join(out, `claymod-extension-${version}-chrome.zip`));

// claymod-bridge for every target, built by the workflow's bridge jobs. Locally only the ones
// present are packaged (`bun run --cwd packages/bridge compile --target <name>` builds one).
const bridgeDist = path.join(root, "packages/bridge/dist");
const missing = TARGET_NAMES.filter(
  (target) => !existsSync(path.join(bridgeDist, binaryName(target))),
);
if (missing.length > 0 && process.env.CI) {
  throw new Error(
    `Missing claymod-bridge binaries: ${missing.join(", ")}. The bridge jobs build them.`,
  );
}
for (const target of TARGET_NAMES.filter((name) => !missing.includes(name))) {
  copyFileSync(
    path.join(bridgeDist, binaryName(target)),
    path.join(out, binaryName(target).replace("claymod-bridge-", `claymod-bridge-${version}-`)),
  );
}
if (missing.length > 0) console.warn(`! Skipped claymod-bridge for ${missing.join(", ")}.`);

// Linux packages. CI installs nfpm; locally they're skipped with a note if it's missing.
if (!buildLinuxPackages({ root, out, version })) {
  if (process.env.CI)
    throw new Error("nfpm isn't installed, so the Linux packages can't be built.");
  console.warn("! nfpm not found: skipping .deb/.rpm/Arch packages (https://nfpm.goreleaser.com).");
}

const files = readdirSync(out).sort();
const sums = files.map((file) => {
  const hash = createHash("sha256")
    .update(readFileSync(path.join(out, file)))
    .digest("hex");
  return `${hash}  ${file}`;
});
writeFileSync(path.join(out, "SHA256SUMS"), `${sums.join("\n")}\n`);

// Release notes: this version's section of CHANGELOG.md.
writeFileSync(
  path.join(root, "dist/release-notes.md"),
  `${notes}\n\n[All releases](https://github.com/ramiborni/claymod/blob/main/CHANGELOG.md). Install: see https://github.com/ramiborni/claymod#install. Verify downloads with \`sha256sum -c SHA256SUMS\` and \`gh attestation verify <file> --repo ramiborni/claymod\`.\n`,
);

for (const file of [...files, "SHA256SUMS"]) {
  console.log(`✓ ${file} (${(statSync(path.join(out, file)).size / 1e6).toFixed(1)} MB)`);
}
