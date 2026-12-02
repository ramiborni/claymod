/**
 * Shared setup for the starter mod tests: loads the mods in /mods and applies one to a synthetic
 * fixture page the way the extension would (CSS as a style tag, JS evaluated in the page).
 */
import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { test as base, chromium, type Page } from "@playwright/test";
import { type MockServer, startMockServer } from "./mock-server";

const modsDir = path.resolve(import.meta.dirname, "../../../../mods");

export interface StarterMod {
  name: string;
  matches: string[];
  css?: string;
  js?: string;
}

export const mods: Record<string, StarterMod> = Object.fromEntries(
  readdirSync(modsDir)
    .filter((file) => file.endsWith(".json"))
    .map((file) => [
      file.replace(/\.json$/, ""),
      JSON.parse(readFileSync(path.join(modsDir, file), "utf8")),
    ]),
);

/** Mods that run on every website, as opposed to mods written for one site. */
export const isGeneric = (mod: StarterMod) => mod.matches.includes("*://*/*");

export const test = base.extend<{ server: MockServer; page: Page }>({
  // biome-ignore lint/correctness/noEmptyPattern: Playwright fixtures require a destructuring pattern.
  server: async ({}, use) => {
    const server = await startMockServer();
    await use(server);
    await server.close();
  },
  // biome-ignore lint/correctness/noEmptyPattern: Playwright fixtures require a destructuring pattern.
  page: async ({}, use) => {
    const browser = await chromium.launch();
    await use(await browser.newPage());
    await browser.close();
  },
});
export const expect = test.expect;

export async function open(page: Page, server: MockServer, fixture: string): Promise<void> {
  await page.goto(`${server.origin}/fixtures/${fixture}`);
}

export async function apply(page: Page, slug: string): Promise<void> {
  const mod = mods[slug];
  if (!mod) throw new Error(`No starter mod ${slug}`);
  if (mod.css) await page.addStyleTag({ content: mod.css });
  if (mod.js) await page.evaluate(mod.js);
}

export const style = (page: Page, selector: string, property: string) =>
  page
    .locator(selector)
    .first()
    .evaluate((el, prop) => getComputedStyle(el).getPropertyValue(prop), property);
