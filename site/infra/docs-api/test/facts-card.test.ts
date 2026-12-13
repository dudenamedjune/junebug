import { describe, expect, it } from "vitest";
import { groundTruth } from "../src/grounding/registry";
import { factsCard } from "../src/runtime/facts-card";

describe("factsCard", () => {
  it("is deterministic and names the commit and ABI 2.0", () => {
    const card = factsCard(groundTruth);
    expect(card).toBe(factsCard(groundTruth));
    expect(card).toContain(`commit ${groundTruth.commit}`);
    expect(card).toContain("abi 2.0");
    expect(card).toContain(groundTruth.cli.usage);
    expect(card).not.toContain("std.ui");
  });
});
