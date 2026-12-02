/**
 * Every claymod-bridge release binary: file suffix -> Rust target and the GitHub runner that
 * builds it natively (.github/workflows/release.yml reads this through `bun scripts/targets.ts`).
 * Linux builds link musl statically, so one binary runs on every distribution.
 */
export const TARGETS = {
  "darwin-arm64": { rust: "aarch64-apple-darwin", runner: "macos-latest" },
  "darwin-x64": { rust: "x86_64-apple-darwin", runner: "macos-latest" },
  "linux-arm64": { rust: "aarch64-unknown-linux-musl", runner: "ubuntu-24.04-arm" },
  "linux-x64": { rust: "x86_64-unknown-linux-musl", runner: "ubuntu-latest" },
  "windows-arm64": { rust: "aarch64-pc-windows-msvc", runner: "windows-11-arm" },
  "windows-x64": { rust: "x86_64-pc-windows-msvc", runner: "windows-latest" },
} as const;

export type TargetName = keyof typeof TARGETS;

export const TARGET_NAMES = Object.keys(TARGETS) as TargetName[];

export function binaryName(target: TargetName): string {
  return `claymod-bridge-${target}${target.startsWith("windows") ? ".exe" : ""}`;
}

/** The GitHub Actions matrix: one native build per target. */
export function buildMatrix() {
  return {
    include: TARGET_NAMES.map((name) => ({ name, binary: binaryName(name), ...TARGETS[name] })),
  };
}

if (import.meta.main) console.log(JSON.stringify(buildMatrix()));
