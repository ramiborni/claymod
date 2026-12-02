# Changelog

Every Claymod release and what changed in it, newest first. Versions follow
[semantic versioning](https://semver.org/) and this file follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions marked [YANKED] were
withdrawn and can no longer be downloaded. Downloads for each version are on the
[releases page](https://github.com/ramiborni/claymod/releases).

## [Unreleased]

### Added

- Ten starter mods for specific sites: block sites and search elsewhere on DuckDuckGo, a stale
  package warning on PyPI, a repo freshness banner on GitHub, low-score filtering, dark mode and
  top-level comments on Hacker News, hidden tags on Lobsters, muted words on BBC News, and a
  reading mode for Wikipedia. Import them from `mods/`.

## [0.1.1] - 2026-12-02

### Fixed

- Creating a mod with Claude Code as the local agent failed with "--json-schema is not a valid
  JSON Schema" on current Claude Code versions.
- Versions 0.0.1, 0.0.2 and 0.1.0 are withdrawn because creating mods with Claude Code as the
  local agent fails in all of them. Their downloads are removed; use this version or newer.

## [0.1.0] - 2026-12-02 [YANKED]

### Added

- claymod-bridge works with Brave, Microsoft Edge, Vivaldi and Opera, and with the Flathub
  builds of Brave, Edge and Vivaldi. `install` registers every supported browser it finds and
  lists each one; `--browser brave` (repeatable) picks one.

### Changed

- claymod-bridge is now a native program of about 3 MB instead of over 100 MB, and the Linux
  build runs on every distribution, Alpine included. Commands, settings and the extension's
  setup stay the same; run `claymod-bridge install` once after updating.
- `install` no longer registers with Chrome for Testing unless you ask for it with
  `--browser chrome-for-testing`.
- `install` and `doctor` explain that Brave, Opera, Vivaldi and Chromium from Snap can't run
  claymod-bridge, and what to install instead. `doctor` lists every supported browser, so it's
  clear which ones are registered.
- An API key saved with claymod-bridge 0.0.2 or earlier may need saving again (Claymod settings >
  Local agent > Store in keychain, or `claymod-bridge keys set <agent>`).

## [0.0.2] - 2026-12-02 [YANKED]

### Added

- claymod-bridge packages for Linux: `.deb` (Debian, Ubuntu, Mint), `.rpm` (Fedora, openSUSE,
  RHEL) and Arch Linux, for x64 and ARM.
- claymod-bridge for Linux ARM (arm64) and Windows on ARM.
- claymod-bridge works with Chrome and Chromium installed from Flathub. `install` sets them up
  and tells you the one permission they need.

### Changed

- The x64 builds of claymod-bridge also run on older CPUs (before about 2013) instead of
  stopping with "Illegal instruction".
- `install` and `doctor` explain that Chromium from Snap can't run claymod-bridge, and what to
  use instead.

## [0.0.1] - 2026-12-02 [YANKED]

### Added

- Create a mod by describing a change in the side panel, optionally picking an element on the
  page. Preview it on the current tab, then keep or discard it.
- Model providers with your own key or local runtime: Ollama, LM Studio, OpenRouter, OpenAI and
  the Anthropic API. The settings page tests the connection and explains how to fix common
  setup problems.
- Kept mods apply on every visit, including single-page apps. Claymod checks that each mod still
  fits the page, flags mods that need repair (with a badge on the toolbar icon) and repairs them
  with your model, keeping the previous version so you can undo.
- Manage mods: enable, disable, rename, delete, view code, pause every mod on a site, and export
  or import mods. Imported JavaScript stays off until you have read it and enabled it.
- Local agents through the optional `claymod-bridge` app: create and repair mods with Claude
  Code, Codex, Gemini CLI or Antigravity CLI, using the CLI's own sign-in or an API key kept in
  your system keychain.
- MCP: let the agent you already use read the open page, list your mods, check their health and
  propose mods. Every preview and save waits for your approval in the side panel.
- On-device models (WebLLM): create mods with no API key. Claymod suggests the largest model that
  leaves about half your GPU memory free, downloads it once and checks every file against pinned
  hashes.
- Ten starter mods to import: hide cookie banners, comfortable reading width, larger text,
  underlined links, visible keyboard focus, reduce motion, hide newsletter pop-ups, hide share
  bars, a simple dark mode and stop autoplaying video.
- Downloadable releases with checksums and build provenance.

### Changed

- A new side panel: one big field to describe a change, the steps as they run, and the result
  right under your words with a Before/After switch. Your site's mods sit underneath with on/off
  switches and their last 10 visits. Fresh look in light and dark, with fonts built in.

### Security

- Provider API keys saved in Claymod are encrypted in the browser.

