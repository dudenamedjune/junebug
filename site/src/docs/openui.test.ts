import { describe, expect, it } from "vitest";
import { FALLBACK_ENTRIES } from "./facts";
import { feedProgram, parseDocsProgram } from "./openui";
import { PHASE_ONE } from "./replay.mjs";

describe("docs openui adapter", () => {
  it("parses every offline entry and a six-widget program", () => {
    const parsed = FALLBACK_ENTRIES.map((entry) => parseDocsProgram(entry.statements.join("\n"), true));
    expect(parsed.every((result) => result.ok)).toBe(true);
    const phase = parseDocsProgram(PHASE_ONE.join("\n"), true);
    expect(phase.ok).toBe(true);
    if (phase.ok) {
      expect(phase.widgets.map((widget) => widget.kind)).toEqual([
        "Callout",
        "SpecReference",
        "WasmDemo",
        "CapabilityBagInspector",
        "DiagnosticExplainer",
        "AdapterRecipeDiff",
      ]);
    }
  });

  it("feeds a program in chunks and rejects an unknown widget", () => {
    const source = PHASE_ONE.join("\n");
    const mid = Math.floor(source.length / 2);
    const fed = feedProgram([source.slice(0, mid), source.slice(mid)]);
    expect(fed.ok).toBe(true);
    const unknown = parseDocsProgram('root = Doc([w1])\nw1 = Mystery("no")\n', true);
    expect(unknown).toEqual({ ok: false, reason: "invalid-statement" });
    const extra = parseDocsProgram(
      'root = Doc([w1])\nw1 = Callout("info", "Hello", "Body", [], "extra")\n',
      true,
    );
    expect(extra).toEqual({ ok: false, reason: "invalid-statement" });
  });
});
