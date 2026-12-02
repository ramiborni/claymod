/**
 * The bridge is written in Rust, but its protocol is defined once, in packages/core (Zod).
 * This builds shared/protocol.json, which the Rust code embeds: constants, agent names, MCP tool
 * schemas, the mod rules, and sample messages with Zod's verdict, which Rust's own validation
 * must match. `bun run --cwd packages/bridge shared` rewrites it; shared.test.ts fails while
 * it is stale.
 */
import { MOD_RULES, modDraftJsonSchema } from "@claymod/core";
import {
  AGENT_APPROVAL_TIMEOUT_MS,
  AGENT_COMMANDS,
  AGENT_IDS,
  AGENT_LABELS,
  AGENT_TOOL_NAMES,
  agentToolArgs,
  BRIDGE_ERROR_KINDS,
  BRIDGE_HOST_NAME,
  BRIDGE_PROTOCOL_VERSION,
  bridgeRequestSchema,
  DEFAULT_AGENT_TIMEOUT_MS,
  MAX_AGENT_TIMEOUT_MS,
  MAX_HOST_MESSAGE_BYTES,
} from "@claymod/core/bridge-protocol";
import * as z from "zod";

const prompt = { system: "S", messages: [{ role: "user", content: "U" }] };
const generate = { type: "generate", id: "g", agent: "codex", auth: "cli", prompt };

/** Requests on both sides of every rule the Rust parser re-implements. */
const SAMPLE_REQUESTS: unknown[] = [
  { type: "hello", id: "h" },
  { type: "hello", id: "" },
  { type: "hello", id: "x".repeat(64) },
  { type: "hello", id: "x".repeat(65) },
  { type: "hello", id: "h", extra: 1 },
  { type: "nope", id: "n" },
  { id: "missing-type" },
  "not an object",
  null,
  generate,
  { ...generate, agent: "rm -rf" },
  { ...generate, auth: "token" },
  { ...generate, model: "claude-opus-5-5" },
  { ...generate, model: "gpt/6:mini@latest+x" },
  { ...generate, model: "bad model" },
  { ...generate, model: "" },
  { ...generate, model: "m".repeat(201) },
  { ...generate, prompt: { system: "S", messages: [] } },
  { ...generate, prompt: { system: "S", messages: [{ role: "system", content: "x" }] } },
  { ...generate, prompt: { system: "S", messages: [{ role: "user", content: "x", extra: 1 }] } },
  { ...generate, prompt: { messages: [{ role: "user", content: "x" }] } },
  { ...generate, responseSchema: { type: "object" } },
  { ...generate, responseSchema: ["not", "an", "object"] },
  { ...generate, timeoutMs: 999 },
  { ...generate, timeoutMs: 1000 },
  { ...generate, timeoutMs: MAX_AGENT_TIMEOUT_MS },
  { ...generate, timeoutMs: MAX_AGENT_TIMEOUT_MS + 1 },
  { ...generate, timeoutMs: 1500.5 },
  { type: "cancel", id: "c", target: "g" },
  { type: "cancel", id: "c" },
  { type: "setKey", id: "s", agent: "gemini", key: "k" },
  { type: "setKey", id: "s", agent: "gemini", key: "" },
  { type: "setKey", id: "s", agent: "gemini", key: "k".repeat(4097) },
  { type: "deleteKey", id: "d", agent: "antigravity" },
  { type: "serve", id: "s" },
  { type: "agentResult", id: "r", callId: "c", result: { ok: true, value: { a: 1 } } },
  { type: "agentResult", id: "r", callId: "c", result: { ok: true } },
  { type: "agentResult", id: "r", callId: "c", result: { ok: false, error: "no" } },
  { type: "agentResult", id: "r", callId: "c", result: { ok: false, error: 1 } },
  { type: "agentResult", id: "r", callId: "", result: { ok: true, value: 1 } },
];

export function buildShared() {
  return {
    hostName: BRIDGE_HOST_NAME,
    protocolVersion: BRIDGE_PROTOCOL_VERSION,
    maxHostMessageBytes: MAX_HOST_MESSAGE_BYTES,
    defaultAgentTimeoutMs: DEFAULT_AGENT_TIMEOUT_MS,
    maxAgentTimeoutMs: MAX_AGENT_TIMEOUT_MS,
    agentApprovalTimeoutMs: AGENT_APPROVAL_TIMEOUT_MS,
    agents: AGENT_IDS.map((id) => ({ id, label: AGENT_LABELS[id], command: AGENT_COMMANDS[id] })),
    errorKinds: BRIDGE_ERROR_KINDS,
    modRules: MOD_RULES,
    modDraftSchema: modDraftJsonSchema(),
    tools: AGENT_TOOL_NAMES.map((name) => ({
      name,
      inputSchema: z.toJSONSchema(agentToolArgs[name]),
    })),
    samples: SAMPLE_REQUESTS.map((message) => ({
      message,
      valid: bridgeRequestSchema.safeParse(message).success,
    })),
  };
}

export const SHARED_FILE = new URL("../shared/protocol.json", import.meta.url).pathname;

export const sharedText = () => `${JSON.stringify(buildShared(), null, 2)}\n`;

if (import.meta.main) {
  await Bun.write(SHARED_FILE, sharedText());
  console.log(`✓ wrote ${SHARED_FILE}`);
}
