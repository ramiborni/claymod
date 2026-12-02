import { describe, expect, test } from "bun:test";
import { existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { run } from "../run";
import { testContext } from "../test-context";

const ID = "abcdefghijklmnopabcdefghijklmnop";
const CHROME_APP = ".var/app/com.google.Chrome";
const MANIFEST = `${CHROME_APP}/config/google-chrome/NativeMessagingHosts/claymod.bridge.json`;
const WRAPPER = `${CHROME_APP}/data/claymod/claymod-bridge-host`;
const OVERRIDE = "flatpak override --user --talk-name=org.freedesktop.Flatpak com.google.Chrome";

function flatpakChrome() {
  const context = testContext();
  mkdirSync(join(context.home, CHROME_APP, "config/google-chrome"), { recursive: true });
  return context;
}

function grantHostAccess(home: string) {
  const dir = join(home, ".local/share/flatpak/overrides");
  mkdirSync(dir, { recursive: true });
  writeFileSync(
    join(dir, "com.google.Chrome"),
    "[Session Bus Policy]\norg.freedesktop.Flatpak=talk\n",
  );
}

describe("Flatpak browsers", () => {
  test("registers through a wrapper that starts the bridge outside the sandbox", async () => {
    const context = flatpakChrome();
    expect(await run(["install", "--extension-id", ID], context)).toBe(0);

    const manifest = JSON.parse(readFileSync(join(context.home, MANIFEST), "utf8"));
    expect(manifest.path).toBe(join(context.home, WRAPPER));
    expect(manifest.args).toBeUndefined();
    const wrapper = join(context.home, WRAPPER);
    expect(readFileSync(wrapper, "utf8")).toBe(
      `#!/bin/sh\nexec flatpak-spawn --host --watch-bus '/opt/claymod/claymod-bridge' "$@"\n`,
    );
    expect(statSync(wrapper).mode & 0o111).not.toBe(0);
    expect(context.stdout.join("\n")).toContain(OVERRIDE);
  });

  test("doesn't ask for host access again once it's granted", async () => {
    const context = flatpakChrome();
    grantHostAccess(context.home);
    await run(["install", "--extension-id", ID], context);
    expect(context.stdout.join("\n")).not.toContain(OVERRIDE);
  });

  test("doctor flags a missing host-access override with the command to fix it", async () => {
    const context = flatpakChrome();
    context.which = () => "/bin/claude";
    context.execPath = join(context.home, "claymod-bridge");
    writeFileSync(context.execPath, "");
    await run(["install", "--extension-id", ID], context);
    expect(await run(["doctor"], context)).toBe(1);
    expect(context.stdout.join("\n")).toContain(`✗ Chrome (Flatpak): can't start programs outside`);

    grantHostAccess(context.home);
    context.stdout.length = 0;
    expect(await run(["doctor"], context)).toBe(0);
    expect(context.stdout.join("\n")).toContain("✓ Chrome (Flatpak): registered");
  });

  test("uninstall removes the wrapper too", async () => {
    const context = flatpakChrome();
    await run(["install", "--extension-id", ID], context);
    expect(await run(["uninstall"], context)).toBe(0);
    expect(existsSync(join(context.home, MANIFEST))).toBe(false);
    expect(existsSync(join(context.home, WRAPPER))).toBe(false);
  });

  test("is only offered on Linux", async () => {
    const mac = testContext({ platform: "darwin" });
    expect(await run(["install", "--extension-id", ID, "--browser", "chrome-flatpak"], mac)).toBe(
      2,
    );
  });
});

describe("Snap Chromium", () => {
  test("install and doctor explain that Snap blocks the bridge", async () => {
    const context = testContext({ which: () => "/bin/claude" });
    mkdirSync(join(context.home, "snap/chromium"), { recursive: true });
    await run(["install", "--extension-id", ID], context);
    expect(context.stdout.join("\n")).toContain("Chromium from Snap can't start claymod-bridge");
    context.stdout.length = 0;
    await run(["doctor"], context);
    expect(context.stdout.join("\n")).toContain("Chromium from Snap can't start claymod-bridge");
  });
});
