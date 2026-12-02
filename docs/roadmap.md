# Roadmap

The MVP is built one milestone at a time. Each milestone ends with `bun run check` and all tests
passing, and a short summary of what changed, how to try it, and what's left.

## M0 — Foundation ✅

- Bun workspaces monorepo: `packages/core`, `packages/extension` (WXT, MV3), `packages/bridge`,
  `mods/`, `docs/`.
- Shared strict `tsconfig`, Biome, `bun test`, Playwright smoke test that loads the built extension.
- GitHub Actions CI on pull requests and `main`: install (frozen lockfile), check, unit tests,
  build, e2e.
- README, CONTRIBUTING, SECURITY, CODE_OF_CONDUCT, LICENSE, architecture, mod format, roadmap,
  ADR 0001.
- Issue templates (bug, mod request, new provider), PR template, CHANGELOG.md.

**Done when:** a fresh clone passes `bun install && bun run check && bun test`, and CI is green.

## M1 — Core ✅

- Mod schema v1 in Zod, JSON Schema export script, validation helpers.
- Snapshot type: URL, title, picked element (selector + truncated outerHTML), simplified DOM
  outline capped at about 30 KB.
- Prompt builders for create and repair; the model answers with JSON matching the schema.
- `ModelProvider` interface with `openai-compatible` and `anthropic` adapters.
- Parse → validate → one retry that feeds the validation errors back.
- Pure health evaluator (3 consecutive failures → `needs-repair` by default).

**Done when:** unit tests cover the schema, prompts, both adapters (recorded responses), the retry
and the evaluator, with no network access.

## M2 — Create flow ✅

- Side panel: request box, Pick element, Generate, preview with Keep / Discard / View code.
- Content script: element picker and snapshot builder.
- Options page: provider, base URL, model, API key, Test connection with actionable errors
  (including the Ollama `OLLAMA_ORIGINS` fix with the real extension ID).
- Keep requests host permission for that site only; Discard fully reverts the preview.

**Done when:** an e2e test on a fixture page creates a mod with a mocked provider, previews it,
keeps it, and finds it in storage.

## M3 — Apply, health, manage, share ✅

- CSS injected at `document_start`; JS registered with `chrome.userScripts` and synced with
  storage; clear instructions when user scripts are switched off.
- SPA support: debounced `MutationObserver` and history-navigation hooks.
- Per-mod check results, needs-repair badge, Repair (new version, max 5 kept), Undo.
- Mod manager (this site / all sites), per-site kill switch, export / import (imported JS disabled
  until reviewed).

**Done when:** e2e tests show a mod surviving a reload, re-applying on an SPA fixture, a changed
fixture triggering needs-repair, and imports requiring review.

## M4 — Bridge and local agents ✅

- `claymod-bridge` binaries for macOS (arm64, x64), Linux x64, Windows x64.
- `install` / `uninstall` / `doctor` / `keys`; native messaging manifest limited to the Claymod
  extension ID (Chrome, Chromium, Chrome for Testing; Windows registry).
- `host`: length-prefixed JSON framing, request IDs, timeouts, cancellation.
- `AgentRunner` with Claude Code, Codex, Gemini CLI and Antigravity CLI runners, each with the
  CLI's own sign-in or an API key in the OS keychain ([ADR 0004](decisions/0004-local-agents.md)).
- Extension provider "Local agent" with optional `nativeMessaging`; provider API keys encrypted
  at rest. Setup: [bridge.md](bridge.md).

**Done when:** framing is unit-tested, an integration test runs against a fake agent binary, and
the manual setup is documented.

## M5 — MCP: agents drive Claymod ✅

- `claymod-bridge mcp` with `get_active_page`, `list_mods`, `preview_mod`, `save_mod`,
  `get_mod_status`, reaching the host over a user-only local socket with a random token.
- `preview_mod` and `save_mod` need confirmation in the side panel.
- Docs for Claude Code, Codex and OpenCode ([mcp.md](mcp.md)); opt-in switch in settings.

**Done when:** an integration test passes against a mocked host and the manual demo is documented.

## M6 — On-device models (WebLLM) ✅

- Provider "On this device (WebLLM)": Qwen2.5 Coder 1.5B / 3B / 7B on the GPU via WebGPU, run in
  the background service worker; no key, no server ([on-device.md](on-device.md)).
- Model libraries ship inside the extension, fetched at build time and checked against pinned
  hashes; weights pinned to a Hugging Face commit, config and tokenizer SRI-checked.
- GPU-aware suggestion that leaves about half the GPU memory free; unload after 3 idle minutes;
  downloads only from settings, with progress; smaller page budget for small context windows.
- Decisions: [ADR 0005](decisions/0005-on-device-webllm.md).

**Done when:** the provider is unit-tested with a mocked engine, and an e2e test (or a documented
manual check where CI has no GPU) creates a mod on-device. CI has no GPU, so real inference is
the manual check in on-device.md; e2e covers the real service worker and settings.

## M7 — UI polish ✅

- Layout G, chosen from seven explored layouts: the command field on top (with fixed starter
  ideas, no AI call), steps and the result in place under your words with a Before/After switch,
  agent requests as one line, then the site you're on and its mods with switches and a strip of
  the last 10 visits. Details, code and actions open from a mod's name.
- The "Framed sheet" look: tinted frame, white sheet, teal on what matters, IBM Plex shipped with
  the extension (no font requests), light and dark. The settings page uses the same frame.
- Three review rounds on screenshots fixed wrapping buttons, overflowing chips, contradictory
  empty states and Chrome's 75% body font on extension pages.

## M8 — Starter mods and releases ✅

- Ten site-independent starter mods in `mods/`, validated in CI and each tested on a synthetic
  fixture page (one test caught a compounding font size, now fixed).
- `release.yml`: `bun run release` tags vX.Y.Z → check and tests → `release:artifacts`
  (extension zip, four bridge binaries, `SHA256SUMS`) → build provenance attestations → GitHub
  Release. "Run workflow" is a dry run. Chrome Web Store upload documented in
  [releasing.md](releasing.md). Extension icons.
- Final README.

**Done when:** a dry-run release on a fork produces all artifacts. The local dry run
(`bun run release:artifacts`) produces and verifies them; the GitHub run needs the repository's
Actions (see releasing.md).

## Out of scope for the MVP

Tauri desktop app, Firefox build, hosted mod registry, accounts, telemetry, automatic repair
without a user click.
