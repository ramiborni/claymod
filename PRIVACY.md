# Privacy policy

_Last updated: December 3, 2026_

Claymod is a browser extension that changes how websites look and work, plus an optional helper
program, claymod-bridge. This policy covers both.

**In short:** Claymod has no servers and collects nothing. Your mods and settings stay in your
browser. Page content leaves your device only when you ask Claymod to create or repair a mod, and
then only to the AI provider you chose. With an on-device model, nothing leaves at all.

## What Claymod keeps on your device

- **Your mods:** each mod's name, description, code (CSS and JavaScript), the sites it runs on,
  up to five earlier versions, and whether its checks passed on the last 10 visits.
- **Your settings:** the provider you picked, its address and model, and your switches.
- **Your API key**, if you enter one, encrypted with a key that never leaves the browser.

These are kept in the extension's local storage (`chrome.storage.local` and IndexedDB). They are
not synced to your Google account and never sent to Claymod's developers. Removing the extension
deletes them.

claymod-bridge keeps its settings in your user folder and any API keys you give it in your
system keychain (macOS Keychain, Windows Credential Manager, or libsecret/KWallet on Linux).

## What leaves your device, and when

Applying a saved mod involves no AI and no network request. Claymod sends page content only when
you click **Generate** or **Repair**, to the provider you configured in settings, and sends:

- what you typed;
- the page's address and title;
- a short outline of the page: its structure and short pieces of visible text (about 30 KB at
  most);
- the HTML of the element you picked, if you picked one, cut to 8 KB at most;
- for a repair, the current mod and which of its checks failed.

**The outline can include anything visible on the page**, such as your name or the subjects in an
inbox. Create mods on pages without sensitive content where you can, or pick the element you mean
so that part is the focus.

Where it goes depends on the provider you choose:

| Provider | Where your request goes |
| --- | --- |
| An API provider (Anthropic, OpenAI, OpenRouter or any OpenAI-compatible address) | Directly to that address, with your API key. That provider's privacy policy applies. |
| A local server such as Ollama or LM Studio | To that server, usually on your own computer. |
| A local agent (Claude Code, Codex, Gemini CLI, Antigravity CLI) | To claymod-bridge on your computer, which runs your installed CLI. The CLI sends it to its vendor under that vendor's terms and privacy policy. |
| On this device (WebLLM) | Nowhere. The model runs on your GPU inside the browser. |

## Other network requests

- **On-device model downloads.** When you download a model in settings, its files come from
  Hugging Face. Hugging Face sees an ordinary download request (such as your IP address). Nothing
  about your pages is sent.
- **Provider checks.** **Test connection** sends a small test request to the provider you
  configured.

Claymod makes no other requests. It loads no remote code, fonts or images, and has no analytics,
crash reporting, telemetry or ads.

## Agents connected over MCP

If you turn on **Agents (MCP)** in settings, AI agents you connect to claymod-bridge on your
computer can read the address, title and outline of your active tab, and your list of mods. That
works only on pages Claymod can already read. Those agents may send what they read to their own
vendor. Agents can't change anything without your approval in the side panel. MCP is off until
you switch it on.

## What Claymod never does

- Sell, share or transfer your data to anyone, or use it for advertising or credit decisions.
- Read your cookies, saved passwords or browsing history.
- Read, store or forward your login or session tokens for an AI service. Local agents use the
  sign-in you set up in the vendor's own CLI.
- Access a website before you click the Claymod icon on it or keep a mod for it.

Claymod's use of data complies with the
[Chrome Web Store User Data Policy](https://developer.chrome.com/docs/webstore/program-policies/user-data-faq),
including the Limited Use requirements. Page content is used only to write or repair the mod you
asked for.

## Permissions

Each browser permission and why Claymod needs it is listed in
[docs/releasing.md](docs/releasing.md#chrome-web-store-manual). In short: no site access at
install, the current page only after you click the icon, and lasting access per site only when
you keep a mod there.

## Deleting your data

- Delete a mod from the side panel, or remove the extension to delete everything it stored.
- Run `claymod-bridge uninstall` to remove the bridge's registration, settings and saved keys
  (or `claymod-bridge keys delete <agent>` for one key).
- Requests already sent to an AI provider are kept or deleted under that provider's policy.
  Claymod can't delete them for you.

## Children

Claymod is not directed at children under 13 and collects no personal information from anyone.

## Changes

Changes to this policy are made in this file. Its history is public in
[the repository](https://github.com/ramiborni/claymod/commits/main/PRIVACY.md), and the date at
the top is updated with each change.

## Contact

Questions: open an issue at [github.com/ramiborni/claymod/issues](https://github.com/ramiborni/claymod/issues).
Security problems: report them privately as described in [SECURITY.md](SECURITY.md).
