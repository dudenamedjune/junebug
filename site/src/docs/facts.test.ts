import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { FALLBACK_ENTRIES, GROUND_TRUTH_COMMIT } from "./facts";
import { INTENTS } from "./intents";
import { parseDocsProgram } from "./openui";
import { parseShape } from "./shape";
import type { Widget } from "./spec";

const flat = (widget: Widget): string => JSON.stringify(widget);

describe("docs ground truth", () => {
  it("pins both files to the same main commit and ten entries", () => {
    expect(GROUND_TRUTH_COMMIT).toBe("ad042948d5ce18582658b3aa4c9322f3b4005592");
    expect(FALLBACK_ENTRIES.map((entry) => entry.id)).toEqual([
      "hello-browser",
      "pq-browser",
      "secrets",
      "host-adapters",
      "capability-bag",
      "jb-pkg",
      "ios-hardware",
      "crypto-hybrid",
      "bad-cli",
      "words-faults",
    ]);
  });

  it("has no stale catalog tokens in the published json", () => {
    const text = ["client-facts.json", "fallback-manifest.json"]
      .map((name) => readFileSync(join(import.meta.dirname, "generated", name), "utf8"))
      .join("\n");
    expect(text).not.toMatch(/std\.ui/);
    expect(text).not.toMatch(/jb_paint/);
    expect(text).not.toMatch(/ABI 1\.0/);
  });

  it("matches each repaired intent attempt to the offline entry", () => {
    const compared = FALLBACK_ENTRIES.map((entry) => {
      const intent = INTENTS.find((item) => item.id === entry.id);
      const program = parseDocsProgram(entry.statements.join("\n"), true);
      const last = intent?.attempts.at(-1) ?? [];
      const drafts = last.map(parseShape);
      return {
        id: entry.id,
        program: program.ok ? program.widgets.map(flat) : [],
        drafts: drafts.map((widget) => (widget === null ? "invalid" : flat(widget))),
      };
    });
    expect(compared.every((item) => item.program.length > 0 && item.program.join("|") === item.drafts.join("|"))).toBe(
      true,
    );
  });
});