# Contributing to Claymod

Thanks for helping. Read [docs/architecture.md](docs/architecture.md) first to see how the pieces fit.

## Setup (one command)

You need [Bun](https://bun.sh) 1.2 or newer, [Rust](https://rustup.rs) 1.88 or newer (for
claymod-bridge) and Git.

```bash
bun install && bun run check && bun test
```

That installs everything, lints, type-checks and runs the unit tests. Other commands:

| Command | What it does |
| --- | --- |
| `bun dev` | Runs the extension in Chrome with live reload |
| `bun run check` | Biome lint/format check and TypeScript across all packages, `cargo fmt --check` and Clippy for the bridge |
| `bun run check:fix` | Applies Biome's safe fixes and formatting |
| `bun test` | Unit tests (no network) and the bridge's end-to-end tests |
| `bun run test:rust` | The bridge's Rust unit tests (`cargo test`) |
| `bun run e2e` | Builds the extension and runs Playwright tests against synthetic fixture pages |
| `bun run cypress` | Builds the extension and runs Cypress UI tests for the side panel and options page (`bun run --cwd packages/extension cypress:open` for the interactive runner) |
| `SCREENSHOTS_DIR=… bun run --cwd packages/extension screenshots` | Captures the UI in light and dark mode |
| `bun run build` | Builds every package |
| `bun run bridge:compile` | Builds an optimised claymod-bridge for this machine into `packages/bridge/dist/` |
| `bun run release <patch\|minor\|major\|x.y.z>` | Cuts a release from main (maintainers, see [docs/releasing.md](docs/releasing.md)) |

The first time you run `bun run e2e` locally, install the browser with
`cd packages/extension && bunx playwright install chromium`. Cypress downloads its binary on
`bun install`; if it didn't, run `cd packages/extension && bunx cypress install`.

## Your first PR in 15 minutes

Pick one of these. Both are self-contained and reviewed quickly.

### Option A: add a starter mod

1. Create `mods/<what-it-does>.json` following the [mod format](docs/mod-format.md).
   Use match patterns as narrow as the change allows, and at least one check selector.
2. Give it a **synthetic** fixture page with the structure your selectors rely on: extend
   `packages/extension/tests/fixtures/starter.html` for a mod that runs on every site, or add
   `site-<name>.html` for a mod written for one site. Write it by hand: never copy a real
   site's HTML.
3. Add a test showing the mod makes its change on the fixture, in
   `packages/extension/tests/e2e/starter-mods.e2e.ts` (every site) or `site-mods.e2e.ts` (one
   site). `mods/mods.test.ts` fails until you do.
4. Run `bun run check && bun test`, describe the change in CHANGELOG.md, open a PR.

### Option B: add a model provider

1. Add one file in `packages/core/src/providers/` that wraps a LangChain chat model
   (`@langchain/<vendor>`) as a `ModelProvider` using `completeWithLangChain` (see `anthropic.ts`
   for a complete example). Pass the injected `fetch` to the vendor SDK, pick a structured-output
   method the vendor's current models accept, add the settings to `providers/config.ts` and
   register it in `providers/index.ts`. Error messages must tell the user what to do next.
2. Record a real response once and save it in `packages/core/tests/recordings/<provider>/`
   (see the README there). Test against it with `replayFetch` from `tests/helpers.ts`.
   Unit tests can't reach the network: `fetch` is blocked in the test setup.
3. Only support access the vendor allows: the user's own API key or a local runtime.
   Never a consumer subscription login.
4. Run `bun run check && bun test`, describe the change in CHANGELOG.md, open a PR.

### Option C: add a local agent

1. Check the vendor's current terms for third-party use of its CLI and sign-in, and note them in
   your PR (see [ADR 0004](docs/decisions/0004-local-agents.md)).
2. Add its id, label and command in `packages/core/src/bridge/protocol.ts`, then run
   `bun run --cwd packages/bridge shared` to update `shared/protocol.json`.
3. Add one Rust file in `packages/bridge/src/runners/` with the headless invocation (arguments,
   environment, files) and output parsing, all pure. Prefer no tools or a read-only sandbox,
   and isolate the home folder in API-key mode. Register it in `runners/mod.rs` and add it to
   `AgentId` in `src/protocol.rs`.
4. Add unit tests in the runner's file, and teach `tests/fixtures/fake-agent.ts` the CLI's
   documented output so the integration test covers it.
5. Run `bun run check && bun run test:rust && bun test`, describe the change in CHANGELOG.md,
   open a PR.

## Pull requests

- Keep PRs small and focused. Use [conventional commits](https://www.conventionalcommits.org/)
  (`feat:`, `fix:`, `docs:`, `chore:` ...).
- Every bug fix includes a test that fails without the fix.
- Every user-visible change is described under `## [Unreleased]` in [CHANGELOG.md](CHANGELOG.md).
- Update docs in the same PR when behaviour changes.
- Open an issue first before adding a dependency, changing the mod schema or widening the
  extension's permissions.
