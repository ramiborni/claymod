# @claymod/extension

## 0.1.0

### Minor Changes

- 6256ff1: Create your first mod: describe a change in the side panel, optionally pick an element on the
  page, generate it with your own model provider, preview it on the current tab, then keep or
  discard it. Provider settings (Ollama, LM Studio, OpenRouter, OpenAI or the Anthropic API) live
  in the options page, with a connection test that explains how to fix common setup problems.
- ed98ea6: Kept mods now apply on every visit, including single-page apps. Claymod checks that each mod
  still fits the page, flags mods that need repair (with a badge on the toolbar icon), and can
  repair them with your model, keeping the previous version so you can undo. A new Mods tab lets
  you enable, disable, rename, delete, view code, pause every mod on a site, and export or import
  mods. Imported JavaScript stays off until you have read it and enabled it.
- 9a22668: Create and repair mods with an agent CLI you already use: Claude Code, Codex, Gemini CLI or
  Antigravity CLI, through the new optional `claymod-bridge` app. Choose Local agent in settings,
  run the install command it shows, and pick the CLI's own sign-in or an API key kept in your
  system keychain. Google's CLIs default to an API key, with a clear warning before using their
  sign-in. Provider API keys saved in Claymod are now encrypted in the browser.
- 0a3ebcf: Let the AI agent you already use drive Claymod over MCP. Turn on “Let agents use Claymod (MCP)”
  in settings and add `claymod-bridge mcp` to Claude Code, Codex or OpenCode: the agent can read
  the page you have open, list your mods and check their health, and propose mods. Every preview
  and save waits for your approval in the side panel.
- 18e533f: Create mods with no API key: choose “On this device (WebLLM)” and a small coding model runs on
  your GPU. Claymod looks at your GPU, suggests the largest model that leaves about half its
  memory free for your other apps, downloads it once with progress, and frees the GPU after a few
  idle minutes. Model code ships inside the extension and every downloaded file is checked
  against pinned hashes.
- 88a6e6a: A new side panel: describe a change in one big field at the top (or start from an idea), watch
  the steps, and see the result right under your words with a Before/After switch to flip the
  page. Your site's mods sit underneath with on/off switches and a strip showing the last 10
  visits; open a mod's name for its code and actions. Fresh look in light and dark, with fonts
  built in (nothing is downloaded), and the settings page to match.
- eb131e2: Ten starter mods to import (hide cookie banners, comfortable reading width, larger text,
  underlined links, visible keyboard focus, reduce motion, hide newsletter pop-ups, hide share bars,
  a simple dark mode, stop autoplaying video), an extension icon, and downloadable releases with
  checksums and build provenance.

### Patch Changes

- Updated dependencies [6256ff1]
- Updated dependencies [ed98ea6]
- Updated dependencies [9a22668]
- Updated dependencies [0a3ebcf]
- Updated dependencies [18e533f]
  - @claymod/core@0.1.0
