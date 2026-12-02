# Starter mods

Twenty ready-made mods in [mod format v1](../docs/mod-format.md): ten for every website and ten for
one site each. Download one and use **Import…** at the bottom of Claymod's side panel. Imported
JavaScript stays off until you've read it.

## For every website

| Mod | What it does |
| --- | --- |
| [hide-cookie-banners](hide-cookie-banners.json) | Hides banners from common consent tools and generic cookie notices |
| [comfortable-reading-width](comfortable-reading-width.json) | Keeps article lines to about 72 characters |
| [larger-text](larger-text.json) | Article text 12.5% larger, a little more line spacing |
| [underline-links](underline-links.json) | Underlines links inside paragraphs and lists |
| [visible-focus](visible-focus.json) | A clear outline around whatever has keyboard focus |
| [reduce-motion](reduce-motion.json) | Stops animations, transitions and smooth scrolling |
| [hide-newsletter-popups](hide-newsletter-popups.json) | Hides newsletter sign-up dialogs, keeps newsletter links |
| [hide-share-bars](hide-share-bars.json) | Hides social share buttons |
| [simple-dark-mode](simple-dark-mode.json) | Inverts the page's colours, keeps photos and videos as they are |
| [stop-autoplay-video](stop-autoplay-video.json) | Pauses videos that start on their own (JavaScript) |

These run on every website (`*://*/*`), so keeping one asks Chrome for access to all sites. Their
health check is `body`: a generic mod can't know which elements a given site has, and checking for
a cookie banner would flag every site without one as broken. Mods you create for one site check
the elements they actually change.

## For one site

Written by Claude Code through Claymod on the live sites, then tidied and tested. Keeping one asks
Chrome for access to that site only. Lists such as blocked sites, tags or muted words sit at the
top of the code, so you can change them before you import the mod.

| Mod | What it does |
| --- | --- |
| [duckduckgo-block-sites](duckduckgo-block-sites.json) | Hides results from sites you don't trust and says how many were hidden (JavaScript) |
| [duckduckgo-search-elsewhere](duckduckgo-search-elsewhere.json) | Buttons that run the same search on Google, Brave Search or Stack Overflow (JavaScript) |
| [pypi-stale-package-warning](pypi-stale-package-warning.json) | A red banner when a package's latest release is over two years old (JavaScript) |
| [github-repo-freshness](github-repo-freshness.json) | A green or red banner with the age of a repo's last commit (JavaScript) |
| [hacker-news-hide-low-score](hacker-news-hide-low-score.json) | Hides stories under 100 points (JavaScript) |
| [hacker-news-dark-mode](hacker-news-dark-mode.json) | A dark theme for Hacker News |
| [hacker-news-top-level-comments](hacker-news-top-level-comments.json) | Top-level comments only, replies hidden |
| [lobsters-hide-tags](lobsters-hide-tags.json) | Hides stories with tags you don't want and says how many (JavaScript) |
| [bbc-news-mute-words](bbc-news-mute-words.json) | Hides stories whose headline has a muted word (JavaScript) |
| [wikipedia-reading-mode](wikipedia-reading-mode.json) | No menus or sidebars, a centered serif column |

Sites change their pages. When one of these stops matching, its health check notices and Claymod
offers a **Repair**.

## Tests

- `mods.test.ts` (`bun test`): every file is a valid mod, ids are unique, file names are slugs,
  and each mod has a fixture test.
- `packages/extension/tests/e2e/starter-mods.e2e.ts` (`bun run e2e`): each mod for every website
  is applied to the synthetic page `packages/extension/tests/fixtures/starter.html` and must make
  its change.
- `packages/extension/tests/e2e/site-mods.e2e.ts`: each site mod is applied to a hand-written
  `site-<name>.html` page with that site's structure and must make its change.

To add one, see [CONTRIBUTING](../CONTRIBUTING.md) (Option A).
