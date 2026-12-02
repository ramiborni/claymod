/**
 * Starter mods written for one site, each applied to a synthetic page with the structure that site
 * uses (no third-party HTML is copied) and required to make its change.
 */
import type { Page } from "@playwright/test";
import { apply, expect, isGeneric, mods, open, style, test } from "./mod-fixture";

const daysAgo = (days: number) => new Date(Date.now() - days * 86_400_000).toISOString();

async function setDates(page: Page, selector: string, iso: string) {
  await page.locator(selector).evaluateAll((els, value) => {
    for (const el of els) el.setAttribute("datetime", value);
  }, iso);
}

test("there are ten starter mods for single sites", () => {
  expect(Object.values(mods).filter((mod) => !isGeneric(mod))).toHaveLength(10);
});

test("duckduckgo-block-sites hides blocked sites and says how many", async ({ page, server }) => {
  await open(page, server, "site-duckduckgo.html");
  await apply(page, "duckduckgo-block-sites");
  await expect(page.getByText("Traits, the Rust book")).toBeVisible();
  for (const title of ["Rust at w3schools", "A pin about Rust", "Rust practice"]) {
    await expect(page.getByText(title)).toBeHidden();
  }
  await expect(page.locator("#claymod-blocked-note")).toHaveText(
    "Hid 3 results from blocked sites.",
  );
});

test("duckduckgo-search-elsewhere links the same query to other engines", async ({
  page,
  server,
}) => {
  await open(page, server, "site-duckduckgo.html");
  await apply(page, "duckduckgo-search-elsewhere");
  await expect(page.getByRole("link", { name: "Google" })).toHaveAttribute(
    "href",
    "https://www.google.com/search?q=rust%20traits",
  );
  await expect(page.getByRole("link", { name: "Brave Search" })).toBeVisible();
  await expect(page.getByRole("link", { name: "Stack Overflow" })).toBeVisible();
});

test("pypi-stale-package-warning warns about old releases only", async ({ page, server }) => {
  await open(page, server, "site-pypi.html");
  await apply(page, "pypi-stale-package-warning");
  // The newest entry is a pre-release, so the warning uses the 2015 release.
  await expect(page.getByRole("alert")).toContainText("Latest release: Tue Jun 02 2015");

  await open(page, server, "site-pypi.html");
  await setDates(page, "#history time", daysAgo(30));
  await apply(page, "pypi-stale-package-warning");
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("github-repo-freshness marks old repos red and recent ones green", async ({
  page,
  server,
}) => {
  await open(page, server, "site-github.html");
  await apply(page, "github-repo-freshness");
  const banner = page.locator("#claymod-freshness-banner");
  await expect(banner).toHaveClass("cm-stale");
  await expect(banner).toContainText("years ago");

  await open(page, server, "site-github.html");
  await setDates(page, "relative-time", daysAgo(56));
  await apply(page, "github-repo-freshness");
  await expect(banner).toHaveClass("cm-fresh");
  // Eight weeks is about two months, not "1 month ago".
  await expect(banner).toContainText("last commit was 2 months ago");
});

test("hacker-news-hide-low-score hides stories under 100 points", async ({ page, server }) => {
  await open(page, server, "site-hacker-news.html");
  await apply(page, "hacker-news-hide-low-score");
  await expect(page.getByText("A quiet story")).toBeHidden();
  await expect(page.getByText("12 points")).toBeHidden();
  await expect(page.getByText("A popular story")).toBeVisible();
  await expect(page.getByText("A job post without points")).toBeVisible();
});

test("hacker-news-dark-mode darkens the page", async ({ page, server }) => {
  await open(page, server, "site-hacker-news.html");
  await apply(page, "hacker-news-dark-mode");
  expect(await style(page, "body", "background-color")).toBe("rgb(18, 18, 18)");
  expect(await style(page, ".titleline > a", "color")).toBe("rgb(230, 230, 230)");
});

test("hacker-news-top-level-comments hides replies", async ({ page, server }) => {
  await open(page, server, "site-hacker-news-item.html");
  await apply(page, "hacker-news-top-level-comments");
  await expect(page.getByText("Top-level comment one")).toBeVisible();
  await expect(page.getByText("Top-level comment two")).toBeVisible();
  await expect(page.getByText("A reply", { exact: true })).toBeHidden();
  await expect(page.getByText("A reply to the reply")).toBeHidden();
});

test("lobsters-hide-tags hides tagged stories and says how many", async ({ page, server }) => {
  await open(page, server, "site-lobsters.html");
  await apply(page, "lobsters-hide-tags");
  await expect(page.locator("#s1")).toBeVisible();
  await expect(page.locator("#s2")).toBeHidden();
  await expect(page.locator("#s3")).toBeHidden();
  await expect(page.locator("#claymod-hidden-note")).toHaveText(
    "2 stories tagged ai/vibecoding hidden",
  );
});

test("bbc-news-mute-words hides stories with muted words", async ({ page, server }) => {
  await open(page, server, "site-bbc.html");
  await apply(page, "bbc-news-mute-words");
  await expect(page.locator("#weather")).toBeVisible();
  await expect(page.locator("#football")).toBeHidden();
  await expect(page.locator("#royals")).toBeHidden();
});

test("wikipedia-reading-mode hides the sidebars and narrows the article", async ({
  page,
  server,
}) => {
  await open(page, server, "site-wikipedia.html");
  await apply(page, "wikipedia-reading-mode");
  await expect(page.locator(".vector-column-start")).toBeHidden();
  await expect(page.locator(".vector-header-container")).toBeHidden();
  expect(await style(page, ".mw-page-container", "max-width")).toBe("720px");
  expect(await style(page, "#firstHeading", "font-family")).toContain("Georgia");
});
