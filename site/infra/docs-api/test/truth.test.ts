import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { parseGroundTruth } from "../src/grounding/truth";

const shipped = (): Record<string, unknown> => JSON.parse(readFileSync(new URL("../data/ground-truth.json", import.meta.url), "utf8")) as Record<string, unknown>;

describe("parseGroundTruth", () => {
  it("accepts the shipped ABI 2.0 file and the plugin draft", () => {
    const truth = parseGroundTruth(shipped());
    expect(truth.abi).toEqual({ major: 2, minor: 0 });
    expect(truth.hostAbi.accepts).toEqual(["2.0"]);
    expect(truth.hostAbi.rejects).toEqual(["1.0", "1.1", "2.1", "3.0"]);
    expect(truth.hostAbi.retired).toEqual(["std.ui", "jb_paint", "ui.paint", "PaintTree", "Role", "Axis", "Node", "jbScreenInit", "jbScreenOn", "view"]);
    expect(truth.pluginContract).toMatchObject({
      status: "draft",
      draft: "0.2",
      onMain: false,
      sha256: "9aea866966fef57f5a0a025cbf448a32eaf313d2a9c41dd2557a5d8a99119811",
      liveCapabilities: ["log.print", "log.panic", "random", "store.snapshot"],
      specifiedOnlyCapabilities: ["effect.get", "effect.wait", "effect.save", "effect.load"],
      queueBoundPerOuterDispatch: 64,
      rejectedHooks: ["beforeEvent", "afterEvent"],
      taps: ["onState", "onEvent", "onTrap"],
    });
  });

  it("names the JSON path when a field is missing", () => {
    const doc = shipped();
    delete doc.commit;
    expect(() => parseGroundTruth(doc)).toThrow("commit: missing");
  });

  it("names the JSON path when a plugin digest is not hex", () => {
    const doc = shipped();
    const plugin = doc.pluginContract as Record<string, unknown>;
    plugin.sha256 = "not-a-digest";
    expect(() => parseGroundTruth(doc)).toThrow("pluginContract.sha256: expected 64 hex characters");
  });

  it("names the JSON path when a host ABI cap is not an integer", () => {
    const doc = shipped();
    const host = doc.hostAbi as Record<string, unknown>;
    host.eventBufCapBytes = "65536";
    expect(() => parseGroundTruth(doc)).toThrow("hostAbi.eventBufCapBytes: expected a non-negative integer");
  });

  it("rejects an abi major that is not an integer", () => {
    const doc = shipped();
    doc.abi = { ...(doc.abi as Record<string, unknown>), major: "2" };
    expect(() => parseGroundTruth(doc)).toThrow("abi.major: expected a non-negative integer");
  });
});
