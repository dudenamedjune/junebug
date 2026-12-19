import { describe, expect, it } from "vitest";
import { parseEvent, splitNdjson, WireError, type RetryCause } from "./wire";

const line = (value: unknown): string => JSON.stringify(value);

const RETRY_CAUSES: readonly RetryCause[] = [
  "unknown-widget",
  "bad-shape",
  "raw-markup",
  "unknown-cli",
  "abi-mismatch",
  "unknown-diagnostic",
  "unshipped-feature",
  "unverified-platform",
  "ungrounded-citation",
  "wrong-demo-output",
  "root-invalid",
  "protocol",
  "incomplete",
  "model-error",
  "over-budget",
];

describe("docs wire", () => {
  it("reads a valid NDJSON event", () => {
    expect(parseEvent(line({ type: "attempt", attempt: 1, because: null }))).toEqual({
      type: "attempt",
      attempt: 1,
      because: null,
    });
    expect(parseEvent(line({ type: "attempt", attempt: 2, because: "bad-shape" }))).toEqual({
      type: "attempt",
      attempt: 2,
      because: "bad-shape",
    });
    expect(parseEvent(line({ type: "statement", text: "root = Doc([])" }))).toEqual({
      type: "statement",
      text: "root = Doc([])",
    });
    expect(parseEvent(line({ type: "fallback", reason: "kill-switch" }))).toEqual({
      type: "fallback",
      reason: "kill-switch",
    });
    expect(parseEvent(line({ type: "done", attempts: 1, widgets: 6 }))).toEqual({
      type: "done",
      attempts: 1,
      widgets: 6,
    });
  });

  it("keeps a line split across chunks and drops blanks", () => {
    const first = splitNdjson("", '{"type":"statement","text":"hel');
    expect(first.lines).toEqual([]);
    const second = splitNdjson(first.rest, 'lo"}\n\n{"type":"done","attempts":1,"widgets":1}\n');
    expect(second.lines).toEqual([
      '{"type":"statement","text":"hello"}',
      '{"type":"done","attempts":1,"widgets":1}',
    ]);
    expect(second.rest).toBe("");
    expect(second.lines.map(parseEvent)).toEqual([
      { type: "statement", text: "hello" },
      { type: "done", attempts: 1, widgets: 1 },
    ]);
  });

  it("rejects malformed json, an unknown type, and a client-only reason", () => {
    expect(() => parseEvent("{")).toThrow(WireError);
    expect(() => parseEvent(line({ type: "mystery" }))).toThrow(/unknown event/);
    expect(() => parseEvent(line({ type: "attempt", attempt: 3, because: null }))).toThrow(/bad attempt/);
    expect(() => parseEvent(line({ type: "attempt", attempt: 2, because: "bad-cli" }))).toThrow(/bad attempt/);
    expect(() => parseEvent(line({ type: "fallback", reason: "offline" }))).toThrow(/bad fallback/);
    expect(() => parseEvent(line({ type: "done", attempts: 1.5, widgets: 1 }))).toThrow(/bad done/);
    expect(() => parseEvent(line({ type: "statement", text: 1 }))).toThrow(/bad statement/);
  });

  it.each(RETRY_CAUSES)("accepts retry cause %s", (because) => {
    expect(parseEvent(line({ type: "attempt", attempt: 2, because }))).toEqual({
      type: "attempt",
      attempt: 2,
      because,
    });
  });
});
