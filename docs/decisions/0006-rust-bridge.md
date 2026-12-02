# 0006. claymod-bridge in Rust

- Status: accepted
- Date: 2026-12-02
- Supersedes the bridge part of [ADR 0001](0001-typescript-first.md) (a Bun CLI compiled with
  `bun build --compile`) and the `Bun.secrets` keychain of [ADR 0004](0004-local-agents.md);
  everything else in ADR 0004 still holds.

## Context

claymod-bridge started as a Bun CLI compiled into a single binary. That binary embeds the Bun
runtime, so every download was 100–120 MB for a program whose own code is under 2 MB, and the
Linux builds needed glibc. Users notice the size, and a native messaging host should start fast
and use little memory, because the browser starts one per connection.

The bridge is small and stable: native messaging framing, spawning agent CLIs, a local socket,
an MCP stdio server, the OS keychain and browser registration files. None of it needs the
TypeScript in `packages/core` at runtime; it only needs the same protocol definitions.

## Decision

- **Rewrite the bridge in Rust**, with the same commands, messages, files and error texts, in
  `packages/bridge` (a cargo crate inside the Bun workspace). Rust over Go for a smaller binary
  with no garbage collector, an official MCP SDK (`rmcp`), and the maintainer's preference.
- **One source of truth for the protocol.** `scripts/shared.ts` exports the values core defines
  with Zod (protocol constants, agent ids, the MCP tools' JSON Schemas, the mod rules and draft
  schema, and sample requests with Zod's verdict) to `shared/protocol.json`, which the binary
  embeds. Tests fail when the file is stale or when the Rust request parser disagrees with Zod
  on any sample.
- **Few, mainstream dependencies:** tokio (processes, stdio, sockets), serde/serde_json, rmcp
  (MCP server, stdio only), keyring (macOS Keychain, Windows Credential Manager, Secret Service
  through pure-Rust D-Bus), getrandom and rpassword.
- **Native builds per target** in the release workflow (Linux x64/arm64 static musl, macOS
  arm64/x64, Windows x64/arm64), then the same packaging as before (nFPM, checksums,
  attestations).
- **Same tests from the outside.** The end-to-end tests stay in TypeScript and run the built
  binary, with an independent framing implementation and the official MCP TypeScript SDK as the
  client, so they check the Rust bridge against what Chrome and real agents send.

## Consequences

- Downloads are about 3 MB, and one Linux binary runs on every distribution.
- Contributors who change the bridge need Rust 1.88+; `bun run check` runs rustfmt and Clippy.
- Adding an agent touches core (id, label, command) and one Rust runner file.
- Keys saved in the keychain by the Bun bridge may not be found by the Rust one (the two
  libraries label Secret Service and Credential Manager entries differently); saving the key
  again in Claymod settings fixes it.
