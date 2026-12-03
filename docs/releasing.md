# Releasing

Releases are cut with `bun run release` and published by `.github/workflows/release.yml`.
Every version, from 0.0.1 on, has a section in [CHANGELOG.md](../CHANGELOG.md) saying what
changed, and the same text is the GitHub Release's notes. Uploading to the Chrome Web Store is a
manual step.

## What a release ships

`bun run release:artifacts` (the workflow runs the same script) writes to `dist/release/`:

| File | What it is |
| --- | --- |
| `claymod-extension-<version>-chrome.zip` | The extension (`wxt zip`), including the IBM Plex fonts and the on-device model libraries, verified against their pinned hashes |
| `claymod-bridge-<version>-darwin-arm64` / `-darwin-x64` / `-linux-arm64` / `-linux-x64` / `-windows-arm64.exe` / `-windows-x64.exe` | claymod-bridge, built with cargo on one native runner per target (about 3 MB each; Linux binaries link musl statically). Targets and runners are in `packages/bridge/scripts/targets.ts` |
| `claymod-bridge_<version>-1_amd64.deb` / `-1_arm64.deb`, `claymod-bridge-<version>-1.x86_64.rpm` / `.aarch64.rpm`, `claymod-bridge-<version>-1-x86_64.pkg.tar.zst` / `-aarch64.pkg.tar.zst` | Linux packages built with [nFPM](https://nfpm.goreleaser.com) (`scripts/linux-packages.ts`): `/usr/bin/claymod-bridge` plus a message on what to run next. The workflow installs a pinned, checksum-verified nFPM; locally they're skipped if `nfpm` isn't installed |
| `SHA256SUMS` | Checksums of the files above |

and `dist/release-notes.md`, this version's section of `CHANGELOG.md`.

## Writing down changes

Every user-visible change adds a line under `## [Unreleased]` in `CHANGELOG.md`, in the same PR,
under one of these headings: **Added**, **Changed**, **Deprecated**, **Removed**, **Fixed**,
**Security**. Write for users: what they can do now, not how it was built.

```markdown
## [Unreleased]

### Fixed

- The element picker works inside iframes.
```

## Cutting a release

1. On an up-to-date, clean `main`, run one of:

   ```bash
   bun run release patch   # 1.0.4 -> 1.0.5  fixes only
   bun run release minor   # 1.0.4 -> 1.1.0  new features
   bun run release major   # 1.0.4 -> 2.0.0  breaking changes (mod format, removed features)
   bun run release 1.2.0   # an explicit version, greater than the current one
   ```

   It refuses if nothing is written under `## [Unreleased]`. Otherwise it moves those notes
   under `## [x.y.z] - <today>`, sets the version in every `packages/*/package.json` (the
   extension's manifest takes it from there), commits `chore: release vx.y.z` and tags `vx.y.z`.
2. Publish it: `git push --follow-tags`.
3. The tag runs the release workflow: check and unit tests, `bun run release:artifacts`,
   [build provenance attestations](https://docs.github.com/actions/security-for-github-actions/using-artifact-attestations)
   for every file, then a GitHub Release "Claymod x.y.z" with the files attached and that
   version's changelog section as its notes. It fails if the tag doesn't match the package
   version or the changelog has no section for it.

Made a mistake before pushing? `git tag -d vx.y.z && git reset --hard HEAD~1` undoes the release
commit and tag.

## Dry run

- **Locally:** `RELEASE_DRY_RUN=1 bun run release:artifacts`, then
  `cd dist/release && sha256sum -c SHA256SUMS`. Without `RELEASE_DRY_RUN=1` it stops if the
  current version has no changelog section. It packages the claymod-bridge binaries found in
  `packages/bridge/dist/` (`bun run --cwd packages/bridge compile --target <name>` builds one)
  and skips the others; on GitHub every target is built on its own runner first.
- **On GitHub (a fork works):** Actions → Release → **Run workflow**. It builds, attests and uploads everything as a workflow artifact named `claymod-<version>`, and
  creates no tag or release. Releases are only published from a pushed tag.

Check a downloaded file's provenance with `gh attestation verify <file> --repo ramiborni/claymod`.

## Chrome Web Store (manual)

1. Download `claymod-extension-<version>-chrome.zip` from the GitHub Release (don't rebuild it:
   the attested zip is the one to ship).
2. In the [Chrome Web Store Developer Dashboard](https://chrome.google.com/webstore/devconsole),
   open Claymod (or **New item** the first time) and upload the zip under **Package**.
3. **Store listing:** the description from the README's first paragraph, the 128 px icon
   (`packages/extension/public/icon/128.png`), and screenshots at 1280×800 or 640×400 (start from
   `docs/screenshots/`).
4. **Privacy practices:**
   - Single purpose: "Change how websites look and work with small mods you describe."
   - Permission justifications:
     - `storage`: saves mods and settings in the browser.
     - `sidePanel`: the main interface.
     - `activeTab`: reads the current page after you click the icon.
     - `scripting`: previews and applies CSS mods.
     - `userScripts`: runs reviewed JavaScript mods in Chrome's isolated user-script world.
     - Optional `nativeMessaging`: talks to claymod-bridge, only if you choose a local agent or MCP.
     - Optional host permissions: requested per site when you keep a mod.
   - Remote code: **No**. All code ships in the package, including the WebAssembly libraries for
     on-device models. Model weights are data.
   - Data use: page snapshots go only to the AI provider the user configures; Claymod collects
     nothing. Tick **Website content** (snapshots sent when creating or repairing a mod) and
     **Authentication information** (the user's own provider API key, stored encrypted), and
     certify the three disclosures.
   - Privacy policy URL: `https://github.com/ramiborni/claymod/blob/main/PRIVACY.md`.
5. Submit for review. Once published, put the store link in the README's **Install** section and,
   if the store ID differs from the one used in `claymod-bridge install`, mention it in
   [bridge.md](bridge.md).
