import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, sep } from "node:path";
import { describe, expect, it } from "vitest";
import { fileHits, sourceHits, sourceNames } from "./code-bar";

const siteRoot = join(import.meta.dirname, "..", "..");

const sample = [
  "export const run = (items: readonly number[]): readonly number[] => {",
  "  if (items.length > 0) {",
  "    if (items[0] === 1) {",
  "      return items;",
  "    }",
  "  }",
  "  let extra = 0;",
  "  const copy = [...items];",
  "  copy.push(extra);",
  "  const ordered = [...items];",
  "  ordered.sort();",
  "  return ordered;",
  "};",
  "",
].join("\n");

describe("compiler code bar", () => {
  it("keeps site source free of nested if, rebinding, push, and in-place sort", () => {
    expect(sourceHits(siteRoot)).toEqual([]);
  });

  it("scans site/src/docs with the same code bar", () => {
    const names = sourceNames(siteRoot);
    expect(names.some((name) => name.includes(`${sep}docs${sep}`))).toBe(true);
    expect(sourceHits(siteRoot)).toEqual([]);
  });

  it("reports a nested if, a rebind, a push, and an in-place sort", () => {
    const dir = mkdtempSync(join(tmpdir(), "jb-bar-"));
    const file = join(dir, "bad.ts");
    writeFileSync(file, sample);
    const hits = fileHits(file);
    rmSync(dir, { recursive: true, force: true });
    expect(hits.some((hit) => hit.startsWith("nested if"))).toBe(true);
    expect(hits.some((hit) => hit.startsWith("rebind"))).toBe(true);
    expect(hits.some((hit) => hit.startsWith("push call"))).toBe(true);
    expect(hits.some((hit) => hit.startsWith("sort call"))).toBe(true);
  });
});
