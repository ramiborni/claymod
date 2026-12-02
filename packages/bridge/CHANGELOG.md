# @claymod/bridge

## 0.1.0

### Minor Changes

- 9a22668: Create and repair mods with an agent CLI you already use: Claude Code, Codex, Gemini CLI or
  Antigravity CLI, through the new optional `claymod-bridge` app. Choose Local agent in settings,
  run the install command it shows, and pick the CLI's own sign-in or an API key kept in your
  system keychain. Google's CLIs default to an API key, with a clear warning before using their
  sign-in. Provider API keys saved in Claymod are now encrypted in the browser.
- 0a3ebcf: Let the AI agent you already use drive Claymod over MCP. Turn on “Let agents use Claymod (MCP)”
  in settings and add `claymod-bridge mcp` to Claude Code, Codex or OpenCode: the agent can read
  the page you have open, list your mods and check their health, and propose mods. Every preview
  and save waits for your approval in the side panel.

### Patch Changes

- Updated dependencies [6256ff1]
- Updated dependencies [ed98ea6]
- Updated dependencies [9a22668]
- Updated dependencies [0a3ebcf]
- Updated dependencies [18e533f]
  - @claymod/core@0.1.0
