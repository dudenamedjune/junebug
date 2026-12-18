import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { WIDGET_KINDS, type WidgetKind } from "../src/catalog/spec";
import { validateDraft } from "../src/grounding/validator";
import { openuiAdapter } from "../src/protocols/openui/adapter";
import { encodeOpenui, encodeStatement } from "../src/protocols/openui/encode";
import { openGate, type GateRules, type GateStep } from "../src/server/gate";
import { INTENTS } from "./fixtures/intents";

const payloads = JSON.parse(readFileSync(new URL("./fixtures/payloads.json", import.meta.url), "utf8")) as {
  readonly openui: Readonly<Record<string, readonly string[]>>;
};
const RULES: GateRules = { enabled: new Set<WidgetKind>(WIDGET_KINDS), maxWidgets: 8 };
const oui = (intent: string, attempt: number): string => payloads.openui[intent]?.[attempt] ?? "";

const pieces = (text: string, size: number): readonly string[] => text.match(new RegExp(`[\\s\\S]{1,${size}}`, "g")) ?? [];

const run = (text: string, size: number, rules: GateRules = RULES) => {
  const gate = openGate(rules);
  const steps: readonly GateStep[] = [...pieces(text, size).map((piece) => gate.push(piece)), gate.end()];
  return {
    emitted: steps.flatMap((step) => step.emit),
    stop: steps.find((step) => step.stop !== null)?.stop ?? null,
    complete: steps.some((step) => step.complete),
  };
};

const emittedIsGrounded = (emitted: readonly string[]): boolean => {
  const stream = openuiAdapter.open();
  const snapshot = (stream.push(emitted.join("\n") + "\n"), stream.end());
  return snapshot.drafts.every((draft) => validateDraft(draft).ok);
};

const SEEDED = INTENTS.filter((intent) => intent.attempts.length > 1);
const CLEAN = INTENTS.map((intent) => ({ intent: intent.id, final: intent.attempts.length - 1, drafts: intent.attempts.at(-1) ?? [] }));

describe("statement gate on clean answers", () => {
  it("emits the original bytes of a benign body that NFKC would alter", () => {
    const body = "Junebug checks a program before it emits a module. \uFF28\uFF45\uFF4C\uFF4C\uFF4F \u2460 \uFB01 \u2122 \u200B";
    const draft = { id: "w1", kind: "Callout", props: { tone: "info", title: "t", body, cites: ["SPEC.md"] } };
    const source = encodeOpenui([draft]);
    const out = run(source, source.length);
    expect(validateDraft(draft).ok).toBe(true);
    expect(out.stop).toBeNull();
    expect(out.complete).toBe(true);
    expect(out.emitted.join("\n") + "\n").toBe(source);
    expect(out.emitted[1]).toBe(encodeStatement(draft));
  });

  it.each([1, 7, 64, 100000])("clears every clean answer fed %i chars at a time, as canonical statements", (size) => {
    const results = CLEAN.map(({ intent, final, drafts }) => {
      const out = run(oui(intent, final), size);
      return { intent, ok: out.complete && out.stop === null && out.emitted.join("\n") + "\n" === encodeOpenui(drafts) };
    });
    expect(results.filter((result) => !result.ok)).toEqual([]);
  });

  it("emits the first widget before the stream ends", () => {
    const text = oui("hello-browser", 0);
    const gate = openGate(RULES);
    const cutAfterW1 = text.indexOf("\nw2") + 1;
    const early = gate.push(text.slice(0, cutAfterW1));
    expect(early.emit.map((line) => line.split(" = ")[0])).toEqual(["root", "w1"]);
  });

  it("holds an unterminated line until its newline arrives", () => {
    const text = oui("hello-browser", 0);
    const gate = openGate(RULES);
    const mid = gate.push(text.slice(0, text.indexOf("\nw2") - 3));
    expect(mid.emit.map((line) => line.split(" = ")[0])).toEqual(["root"]);
  });
});

describe("statement gate on seeded bad answers", () => {
  it.each(SEEDED.map((intent) => intent.id))("%s: stops on the first ungrounded statement and relays nothing ungrounded", (id) => {
    const out = run(oui(id, 0), 64);
    expect(out.stop?.cause).toBeDefined();
    expect(out.complete).toBe(false);
    expect(emittedIsGrounded(out.emitted)).toBe(true);
    expect(out.emitted.join("\n")).not.toContain(out.stop?.widgetId === null ? "<none>" : `\n${out.stop?.widgetId} =`);
  });

  it("reports the exact causes the bake-off measured", () => {
    const causes = Object.fromEntries(SEEDED.map((intent) => [intent.id, run(oui(intent.id, 0), 64).stop?.cause]));
    expect(causes).toMatchInlineSnapshot(`
      {
        "bad-cli": "unknown-cli",
        "capability-bag": "abi-mismatch",
        "crypto-hybrid": "unshipped-feature",
        "ios-hardware": "unknown-cli",
      }
    `);
  });
});

describe("statement gate never relays model bytes", () => {
  const safe = oui("hello-browser", 0);

  it("drops statements that the root does not name", () => {
    const planted = safe + 'zz = Callout("info", "x", "<script>alert(1)</script>", [])\n';
    const out = run(planted, 16);
    expect(out.complete).toBe(true);
    expect(out.emitted.join("\n")).not.toContain("<script>");
    expect(out.emitted.join("\n")).not.toContain("zz =");
    expect(out.emitted.join("\n") + "\n").toBe(run(safe, 16).emitted.join("\n") + "\n");
  });

  it("rejects a first line that is not a root statement", () => {
    const out = run('w1 = Callout("info", "a", "b", [])\n', 8);
    expect(out.stop?.cause).toBe("root-invalid");
    expect(out.emitted).toEqual([]);
  });

  it("rejects a root with more ids than the widget cap", () => {
    const out = run("root = Doc([w1, w2, w3])\n", 8, { ...RULES, maxWidgets: 2 });
    expect(out.stop?.cause).toBe("root-invalid");
  });

  it("rejects a widget kind that is not enabled in this phase", () => {
    const phaseOne: GateRules = { ...RULES, enabled: new Set<WidgetKind>(["WasmDemo", "AdapterRecipeDiff", "DiagnosticExplainer"]) };
    const out = run(oui("hello-browser", 0), 32, phaseOne);
    expect(out.stop?.cause).toBe("unknown-widget");
    expect(out.emitted).toEqual(["root = Doc([w1, w2, w3])"]);
  });

  it("stops a stream cut inside a statement as a protocol error, with only grounded statements relayed", () => {
    const text = oui("hello-browser", 0);
    const out = run(text.slice(0, Math.floor(text.length * 0.6)), 32);
    expect(out.stop?.cause).toBe("protocol");
    expect(emittedIsGrounded(out.emitted)).toBe(true);
  });

  it("stops a stream cut between statements as incomplete", () => {
    const text = oui("hello-browser", 0);
    const out = run(text.slice(0, text.indexOf("\nw3") + 1), 32);
    expect(out.stop?.cause).toBe("incomplete");
    expect(out.emitted.map((line) => line.split(" = ")[0])).toEqual(["root", "w1", "w2"]);
  });

  it("stops on an empty stream", () => {
    expect(run("", 8).stop?.cause).toBe("incomplete");
  });
});
