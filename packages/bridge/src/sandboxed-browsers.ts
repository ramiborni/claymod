import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { FLATPAK_APPS, type FlatpakBrowser, flatpakAppDir, type Machine } from "./paths";

/**
 * Browsers in a Flatpak or Snap sandbox can't start a native messaging host on the host system
 * directly. A Flatpak browser starts the bridge through a wrapper that runs `flatpak-spawn
 * --host`, which needs the browser to be allowed to talk to org.freedesktop.Flatpak. A Snap
 * browser can't run outside programs at all.
 */

const shQuote = (value: string) => `'${value.replaceAll("'", "'\\''")}'`;

/** Inside the app's own folder, so the sandboxed browser can execute it. */
export function flatpakWrapperPath(browser: FlatpakBrowser, home: string): string {
  return join(flatpakAppDir(browser, home), "data", "claymod", "claymod-bridge-host");
}

/** --watch-bus stops the bridge when the browser ends the flatpak-spawn process. */
export function flatpakWrapper(hostPath: string): string {
  return `#!/bin/sh\nexec flatpak-spawn --host --watch-bus ${shQuote(hostPath)} "$@"\n`;
}

export function flatpakOverrideCommand(browser: FlatpakBrowser): string {
  return `flatpak override --user --talk-name=org.freedesktop.Flatpak ${FLATPAK_APPS[browser].appId}`;
}

const GRANT = /^org\.freedesktop\.Flatpak=talk$/m;

/** Whether a user or system override lets the browser run `flatpak-spawn --host`. */
export function flatpakHostAccess(browser: FlatpakBrowser, machine: Machine): boolean {
  const appId = FLATPAK_APPS[browser].appId;
  const dataHome = machine.env.XDG_DATA_HOME ?? join(machine.home, ".local", "share");
  return [join(dataHome, "flatpak", "overrides", appId), `/var/lib/flatpak/overrides/${appId}`]
    .filter((file) => existsSync(file))
    .some((file) => GRANT.test(readFileSync(file, "utf8")));
}

export function hasSnapChromium(machine: Machine): boolean {
  return machine.platform === "linux" && existsSync(join(machine.home, "snap", "chromium"));
}

export const SNAP_CHROMIUM_WARNING =
  "! Chromium from Snap can't start claymod-bridge: Snap blocks programs outside the snap. " +
  "Use Chrome from google.com, or Chromium from your distribution's packages or Flathub.";
