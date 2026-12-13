import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const sha256 = (relative: string): string => createHash("sha256").update(readFileSync(new URL(relative, import.meta.url))).digest("hex");

describe("wire contract bytes", () => {
  it("keeps contract.ts and wire.ts identical to the port bundle", () => {
    expect(sha256("../src/server/contract.ts")).toBe("4fa5809ab98b607fdf31db4e0730e6c1689b861f27fbc7a0f4cc4d4ea3bfbc6b");
    expect(sha256("../src/server/wire.ts")).toBe("8d15b3077241fab2b97cc6de89400250904b2e96ddf62375330c91057cad5222");
  });
});
