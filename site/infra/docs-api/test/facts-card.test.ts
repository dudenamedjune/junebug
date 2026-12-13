import { describe, expect, it } from "vitest";
import { groundTruth } from "../src/grounding/registry";
import { factsCard } from "../src/runtime/facts-card";

describe("factsCard", () => {
  it("names ABI 2.0, the plugin draft, and the retired UI names", () => {
    const card = factsCard(groundTruth);
    expect(card).toBe(factsCard(groundTruth));
    expect(card).toContain(`commit ${groundTruth.commit}`);
    expect(card).toContain("abi 2.0");
    expect(card).toContain("accepts 2.0");
    expect(card).toContain("rejects 1.0 1.1 2.1 3.0");
    expect(card).toContain(groundTruth.cliUsage);
    expect(card).toContain("plugin draft 0.2 status draft onMain false");
    expect(card).toContain("live log.print log.panic random store.snapshot");
    expect(card).toContain("specified-only effect.get effect.wait effect.save effect.load");
    expect(card).toContain("retired std.ui jb_paint ui.paint PaintTree Role Axis Node jbScreenInit jbScreenOn view");
    expect(card).toContain("verified ts headless WebKit hosts/web/screen-proof.mjs");
  });
});
