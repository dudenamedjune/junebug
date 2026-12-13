import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { parseGroundTruth } from "../src/grounding/truth";

const shipped = (): Record<string, unknown> => JSON.parse(readFileSync(new URL("../data/ground-truth.json", import.meta.url), "utf8")) as Record<string, unknown>;

const cli = (doc: Record<string, unknown>): Record<string, unknown> => doc.cli as Record<string, unknown>;
const commands = (doc: Record<string, unknown>): Record<string, Record<string, unknown>> => cli(doc).commands as Record<string, Record<string, unknown>>;

describe("parseGroundTruth", () => {
  it("accepts the shipped file", () => {
    const truth = parseGroundTruth(shipped());
    expect(truth.schemaVersion).toBe(2);
    expect(truth.abi).toEqual({ major: 2, minor: 0 });
    expect(truth.cli.commands.pkg?.positionals).toBe("unbounded");
  });

  it("names the JSON path when a field is missing", () => {
    const doc = shipped();
    delete doc.commit;
    expect(() => parseGroundTruth(doc)).toThrow("commit: missing");
  });

  it("names the JSON path when a pattern does not compile", () => {
    const doc = shipped();
    const rows = doc.unshipped as Record<string, unknown>[];
    rows[0] = { ...rows[0], pattern: "(" };
    expect(() => parseGroundTruth(doc)).toThrow(/unshipped\[0\]\.pattern/);
  });

  it("rejects Infinity where a command wants unbounded", () => {
    const doc = shipped();
    commands(doc).pkg = { ...commands(doc).pkg, positionals: Number.POSITIVE_INFINITY };
    expect(() => parseGroundTruth(doc)).toThrow("cli.commands.pkg.positionals:");
  });

  it("rejects an abi major that is not an integer", () => {
    const doc = shipped();
    doc.abi = { ...(doc.abi as Record<string, unknown>), major: "2" };
    expect(() => parseGroundTruth(doc)).toThrow("abi.major: expected a non-negative integer");
  });
});
