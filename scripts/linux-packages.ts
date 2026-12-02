/**
 * .deb (Debian, Ubuntu, Mint), .rpm (Fedora, openSUSE, RHEL) and Arch Linux packages of
 * claymod-bridge, built with nFPM (https://nfpm.goreleaser.com) from the compiled binaries.
 * They install /usr/bin/claymod-bridge; users still run `claymod-bridge install` once, because
 * the extension ID and the agents' PATH are per user.
 */
import { existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";

export const PACKAGERS = ["deb", "rpm", "archlinux"] as const;

/** nFPM architecture (Go naming) -> the release binary built for it. */
export const PACKAGE_ARCHES = { amd64: "linux-x64", arm64: "linux-arm64" } as const;

export type PackageArch = keyof typeof PACKAGE_ARCHES;

const REPO = "https://github.com/ramiborni/claymod";

/** Pure: the nFPM config for one architecture. JSON is valid YAML, which nFPM reads. */
export function nfpmConfig(options: {
  version: string;
  arch: PackageArch;
  binary: string;
  license: string;
  postinstall: string;
}): string {
  const config = {
    name: "claymod-bridge",
    arch: options.arch,
    platform: "linux",
    version: options.version,
    release: "1",
    section: "utils",
    priority: "optional",
    maintainer: `Claymod contributors <${REPO}/issues>`,
    vendor: "Claymod",
    homepage: REPO,
    license: "MIT",
    description:
      "Lets the Claymod browser extension create and repair mods with AI agent CLIs " +
      "installed on this computer (Claude Code, Codex, Gemini CLI, Antigravity CLI), and " +
      "lets agents use Claymod over MCP.",
    contents: [
      { src: options.binary, dst: "/usr/bin/claymod-bridge", file_info: { mode: 0o755 } },
      {
        src: options.license,
        dst: "/usr/share/licenses/claymod-bridge/LICENSE",
        file_info: { mode: 0o644 },
      },
    ],
    scripts: { postinstall: options.postinstall },
  };
  return `${JSON.stringify(config, null, 2)}\n`;
}

/** Builds every package into `out`. Returns false when nFPM isn't installed. */
export function buildLinuxPackages(options: { root: string; out: string; version: string }) {
  const nfpm = Bun.which(process.env.NFPM ?? "nfpm");
  if (!nfpm) return false;
  const work = path.join(options.root, "dist/nfpm");
  rmSync(work, { recursive: true, force: true });
  mkdirSync(work, { recursive: true });
  for (const [arch, target] of Object.entries(PACKAGE_ARCHES)) {
    const binary = path.join(options.out, `claymod-bridge-${options.version}-${target}`);
    if (!existsSync(binary)) {
      console.warn(`! No ${target} binary: skipping the ${arch} packages.`);
      continue;
    }
    const configPath = path.join(work, `nfpm-${arch}.yaml`);
    writeFileSync(
      configPath,
      nfpmConfig({
        version: options.version,
        arch: arch as PackageArch,
        binary,
        license: path.join(options.root, "LICENSE"),
        postinstall: path.join(options.root, "packages/bridge/packaging/postinstall.sh"),
      }),
    );
    for (const packager of PACKAGERS) {
      const command = [nfpm, "package", "--config", configPath, "--packager", packager];
      console.log(`$ ${command.join(" ")}`);
      const result = Bun.spawnSync([...command, "--target", options.out], {
        stdout: "inherit",
        stderr: "inherit",
      });
      if (result.exitCode !== 0) throw new Error(`nfpm ${packager} ${arch} failed`);
    }
  }
  return true;
}
