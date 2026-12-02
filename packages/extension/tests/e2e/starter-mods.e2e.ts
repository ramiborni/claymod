/**
 * Every starter mod in /mods is applied to a synthetic fixture page and must make its change.
 * These mods run on every site, so they share one plain page. Site mods: site-mods.e2e.ts.
 */
import { apply, expect, isGeneric, mods, open, style, test } from "./mod-fixture";

test.beforeEach(async ({ page, server }) => {
  await open(page, server, "starter.html");
});

test("there are ten starter mods for every site", () => {
  expect(Object.values(mods).filter(isGeneric)).toHaveLength(10);
});

test("hide-cookie-banners hides common consent banners", async ({ page }) => {
  await apply(page, "hide-cookie-banners");
  for (const selector of ["#onetrust-banner-sdk", ".cc-window", ".cookie-banner"]) {
    await expect(page.locator(selector)).toBeHidden();
  }
  await expect(page.locator("article")).toBeVisible();
});

test("comfortable-reading-width limits line length", async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 900 });
  const before = await page.locator("article p").boundingBox();
  await apply(page, "comfortable-reading-width");
  const after = await page.locator("article p").boundingBox();
  expect(after?.width ?? 0).toBeLessThan((before?.width ?? 0) * 0.75);
});

test("larger-text makes article text larger", async ({ page }) => {
  const before = Number.parseFloat(await style(page, "article p", "font-size"));
  await apply(page, "larger-text");
  expect(Number.parseFloat(await style(page, "article p", "font-size"))).toBeCloseTo(
    before * 1.125,
    1,
  );
});

test("underline-links underlines links in text only", async ({ page }) => {
  await apply(page, "underline-links");
  expect(await style(page, "p a", "text-decoration-line")).toBe("underline");
  expect(await style(page, "li a", "text-decoration-line")).toBe("underline");
  expect(await style(page, "#masthead a", "text-decoration-line")).toBe("none");
});

test("visible-focus outlines the focused element", async ({ page }) => {
  await apply(page, "visible-focus");
  await page.locator("#focus-me").focus();
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Tab");
  expect(await style(page, "#focus-me", "outline-style")).toBe("solid");
  expect(await style(page, "#focus-me", "outline-width")).toBe("3px");
});

test("reduce-motion shortens animations to nothing", async ({ page }) => {
  await apply(page, "reduce-motion");
  expect(Number.parseFloat(await style(page, ".spinner", "animation-duration"))).toBeLessThan(
    0.001,
  );
});

test("hide-newsletter-popups hides the dialog but not the footer link", async ({ page }) => {
  await apply(page, "hide-newsletter-popups");
  await expect(page.getByRole("dialog")).toBeHidden();
  await expect(page.locator(".newsletter-link")).toBeVisible();
});

test("hide-share-bars hides share buttons", async ({ page }) => {
  await apply(page, "hide-share-bars");
  await expect(page.locator(".share-bar")).toBeHidden();
  await expect(page.locator("article")).toBeVisible();
});

test("simple-dark-mode inverts the page but not images", async ({ page }) => {
  await apply(page, "simple-dark-mode");
  expect(await style(page, "html", "filter")).toContain("invert(1)");
  expect(await style(page, "img", "filter")).toContain("invert(1)");
});

test("stop-autoplay-video pauses autoplaying videos, including new ones", async ({ page }) => {
  await apply(page, "stop-autoplay-video");
  const first = page.locator("#autoplay-video");
  expect(await first.evaluate((v: HTMLVideoElement) => [v.autoplay, v.paused])).toEqual([
    false,
    true,
  ]);
  await page.evaluate(() => {
    const video = Object.assign(document.createElement("video"), {
      id: "late",
      autoplay: true,
      muted: true,
    });
    document.body.append(video);
  });
  await expect
    .poll(() => page.locator("#late").evaluate((v: HTMLVideoElement) => v.autoplay))
    .toBe(false);
});
