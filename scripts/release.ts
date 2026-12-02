/**
 * bun run release <patch|minor|major|x.y.z>
 *
 * Cuts a release from main: moves the Unreleased notes in CHANGELOG.md under the new version,
 * sets that version in every package (and the bridge's Cargo.toml), commits "chore: release vX.Y.Z" and tags vX.Y.Z.
 * Pushing the tag (`git push --follow-tags`) runs .github/workflows/release.yml.
 */
import { readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { cutRelease, nextVersion } from "./changelog";

const root = path.resolve(import.meta.dir, "..");
const packages = ["core", "bridge", "extension"].map((name) =>
  path.join(root, "packages", name, "package.json"),
);
const changelogPath = path.join(root, "CHANGELOG.md");
const cargoToml = path.join(root, "packages/bridge/Cargo.toml");
const cargoLock = path.join(root, "packages/bridge/Cargo.lock");

function git(...args: string[]): string {
  const result = Bun.spawnSync(["git", ...args], { cwd: root, stderr: "pipe" });
  if (result.exitCode !== 0) {
    fail(`git ${args.join(" ")} failed: ${result.stderr.toString().trim()}`);
  }
  return result.stdout.toString().trim();
}

function fail(message: string): never {
  console.error(`✗ ${message}`);
  process.exit(1);
}

function setVersion(file: string, version: string) {
  const text = readFileSync(file, "utf8");
  writeFileSync(file, text.replace(/("version":\s*)"[^"]*"/, `$1"${version}"`));
}

/** The bridge crate's version, in Cargo.toml and its entry in Cargo.lock. */
function setCargoVersion(version: string) {
  const toml = readFileSync(cargoToml, "utf8");
  writeFileSync(cargoToml, toml.replace(/^version = "[^"]*"/m, `version = "${version}"`));
  const lock = readFileSync(cargoLock, "utf8");
  writeFileSync(
    cargoLock,
    lock.replace(/(name = "claymod-bridge"\nversion = )"[^"]*"/, `$1"${version}"`),
  );
}

const request = process.argv[2];
if (!request) fail("Say which release: bun run release <patch|minor|major|x.y.z>");

if (git("rev-parse", "--abbrev-ref", "HEAD") !== "main") fail("Switch to main first.");
if (git("status", "--porcelain")) fail("Commit or stash your changes first.");

const current: string = JSON.parse(readFileSync(packages[2] as string, "utf8")).version;
const version = nextVersion(current, request);
if (!version.ok) fail(version.error);
const tag = `v${version.value}`;
if (git("tag", "--list", tag)) fail(`${tag} already exists.`);

const today = new Date().toISOString().slice(0, 10);
const changelog = cutRelease(readFileSync(changelogPath, "utf8"), version.value, today);
if (!changelog.ok) fail(changelog.error);

writeFileSync(changelogPath, changelog.value);
for (const file of packages) setVersion(file, version.value);
setCargoVersion(version.value);

git("add", "CHANGELOG.md", ...packages, cargoToml, cargoLock);
git("commit", "-m", `chore: release ${tag}`);
git("tag", "-a", tag, "-m", `Claymod ${version.value}`);

console.log(`✓ ${current} → ${version.value}, tagged ${tag}.`);
console.log("  Publish it with: git push --follow-tags");
