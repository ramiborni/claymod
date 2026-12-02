import { describe, expect, test } from "bun:test";
import { nfpmConfig } from "./linux-packages";

describe("nfpmConfig", () => {
  const config = JSON.parse(
    nfpmConfig({
      version: "1.0.5",
      arch: "arm64",
      binary: "/r/dist/release/claymod-bridge-1.0.5-linux-arm64",
      license: "/r/LICENSE",
      postinstall: "/r/packages/bridge/packaging/postinstall.sh",
    }),
  );

  test("packages the binary for the requested architecture as /usr/bin/claymod-bridge", () => {
    expect(config).toMatchObject({ name: "claymod-bridge", arch: "arm64", version: "1.0.5" });
    expect(config.contents[0]).toEqual({
      src: "/r/dist/release/claymod-bridge-1.0.5-linux-arm64",
      dst: "/usr/bin/claymod-bridge",
      file_info: { mode: 0o755 },
    });
  });

  test("ships the license and the next-step message", () => {
    expect(config.contents[1].dst).toBe("/usr/share/licenses/claymod-bridge/LICENSE");
    expect(config.scripts.postinstall).toBe("/r/packages/bridge/packaging/postinstall.sh");
  });
});
