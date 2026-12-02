/**
 * The claymod-bridge binary under test. CI passes a prebuilt one in CLAYMOD_BRIDGE_BIN; otherwise
 * a debug build is made (cargo only rebuilds what changed).
 */
import { spawnSync } from "node:child_process";
import path from "node:path";

const crate = path.resolve(import.meta.dirname, "../..");

export function bridgeBinary(): string {
  const prebuilt = process.env.CLAYMOD_BRIDGE_BIN;
  if (prebuilt) return path.resolve(prebuilt);
  const build = spawnSync("cargo", ["build", "--quiet"], { cwd: crate, stdio: "inherit" });
  if (build.status !== 0) {
    throw new Error("cargo build failed. Install Rust from https://rustup.rs and try again.");
  }
  const name = process.platform === "win32" ? "claymod-bridge.exe" : "claymod-bridge";
  return path.join(crate, "target", "debug", name);
}
