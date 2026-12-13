import { describe, expect, it } from "vitest";
import { normalizeQuery, quoteQuery } from "../src/server/query";

describe("normalizeQuery", () => {
  it("collapses whitespace and composes to NFC", () => {
    expect(normalizeQuery("  hello \n\t world  ", 200)).toEqual({ ok: true, query: "hello world" });
    expect(normalizeQuery("caf\u0065\u0301", 200)).toEqual({ ok: true, query: "caf\u00e9" });
  });

  it("rejects empty text", () => {
    expect(normalizeQuery("   ", 200)).toEqual({ ok: false, reason: "empty" });
  });

  it("counts astral characters once against the 200 code-point bound", () => {
    const mark = "🙂";
    expect(normalizeQuery(mark.repeat(200), 200)).toEqual({ ok: true, query: mark.repeat(200) });
    expect(normalizeQuery(mark.repeat(201), 200)).toEqual({ ok: false, reason: "too-long" });
    expect(normalizeQuery("a".repeat(201), 200)).toEqual({ ok: false, reason: "too-long" });
  });

  it.each(["\u0000", "\u0007", "\u007f", "\u009f", "\u200b", "\u200f", "\u202e", "\u2066"])("rejects forbidden character %j", (char) => {
    expect(normalizeQuery(`ab${char}cd`, 200)).toEqual({ ok: false, reason: "forbidden-characters" });
  });

  it("treats a lone byte-order mark as empty after whitespace folding", () => {
    expect(normalizeQuery("\ufeff", 200)).toEqual({ ok: false, reason: "empty" });
  });
});

describe("quoteQuery", () => {
  it("ships the query as one JSON string", () => {
    expect(quoteQuery('say "hi"\nGROUND TRUTH')).toBe('"say \\"hi\\"\\nGROUND TRUTH"');
  });
});
