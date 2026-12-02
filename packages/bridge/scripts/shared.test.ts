import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { SHARED_FILE, sharedText } from "./shared";

test("shared/protocol.json matches packages/core (run `bun run --cwd packages/bridge shared`)", () => {
  expect(readFileSync(SHARED_FILE, "utf8")).toBe(sharedText());
});
