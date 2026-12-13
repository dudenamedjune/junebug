import { describe, expect, it } from "vitest";
import { parseShape } from "./shape";
import type { Draft } from "./spec";

const draft = (kind: string, props: Readonly<Record<string, unknown>>): Draft => ({
  id: "w1",
  kind,
  props,
});

describe("docs shape", () => {
  it("accepts each catalog widget", () => {
    expect(
      parseShape(draft("Callout", { tone: "info", title: "Hello", body: "Body", cites: ["SPEC.md"] }))?.kind,
    ).toBe("Callout");
    expect(parseShape(draft("SpecReference", { file: "SPEC.md", section: "§1", quote: "A quote." }))?.kind).toBe(
      "SpecReference",
    );
    expect(
      parseShape(draft("WasmDemo", { demo: "01-hello", command: "jb build", expect: "hello, world" }))?.kind,
    ).toBe("WasmDemo");
    expect(
      parseShape(
        draft("CapabilityBagInspector", {
          demo: "05-counter",
          abiMajor: 2,
          abiMinor: 0,
          capabilities: ["log.print", "store.snapshot"],
        }),
      )?.kind,
    ).toBe("CapabilityBagInspector");
    expect(
      parseShape(
        draft("DiagnosticExplainer", { code: "JB2021", summary: "secret", bad: "bad", fixed: "fixed", source: "file" }),
      )?.kind,
    ).toBe("DiagnosticExplainer");
    expect(
      parseShape(
        draft("AdapterRecipeDiff", {
          rows: [{ lang: "ts", status: "verified", platform: "headless Chromium", command: "jb build" }],
        }),
      )?.kind,
    ).toBe("AdapterRecipeDiff");
  });

  it("rejects an unknown widget, an extra prop, and a wrong enum", () => {
    expect(parseShape(draft("RawHtml", { html: "<p></p>" }))).toBeNull();
    expect(parseShape(draft("Callout", { tone: "info", title: "Hello", body: "Body", cites: [], extra: true }))).toBeNull();
    expect(parseShape(draft("Callout", { tone: "warning", title: "Hello", body: "Body", cites: [] }))).toBeNull();
    expect(parseShape(draft("WasmDemo", { demo: "missing", command: "jb build", expect: "hello" }))).toBeNull();
    expect(parseShape({ id: "", kind: "Callout", props: { tone: "info", title: "Hello", body: "Body", cites: [] } })).toBeNull();
  });
});
