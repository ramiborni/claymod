/**
 * Every claymod-bridge release binary: file suffix -> `bun build --compile` target.
 * x64 builds use Bun's baseline runtime so they also run on CPUs without AVX2 (before about
 * 2013) instead of crashing with "Illegal instruction"; the bridge is I/O-bound, so the
 * baseline build costs nothing noticeable.
 */
export const TARGETS = {
  "darwin-arm64": "bun-darwin-arm64",
  "darwin-x64": "bun-darwin-x64-baseline",
  "linux-arm64": "bun-linux-arm64",
  "linux-x64": "bun-linux-x64-baseline",
  "windows-arm64": "bun-windows-arm64",
  "windows-x64": "bun-windows-x64-baseline",
} as const;

export type TargetName = keyof typeof TARGETS;

export const TARGET_NAMES = Object.keys(TARGETS) as TargetName[];

export function binaryName(target: TargetName): string {
  return `claymod-bridge-${target}${target.startsWith("windows") ? ".exe" : ""}`;
}
