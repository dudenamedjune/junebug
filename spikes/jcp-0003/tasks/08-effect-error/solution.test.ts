import assert from "node:assert/strict";
import test from "node:test";
import { afterHearing } from "./solution.ts";

test("hearing while saving records the failure", () => {
  assert.deepEqual(afterHearing({ kind: "saving" }, "offline"), { kind: "failed", detail: "offline" });
});

test("hearing while failed or saved keeps the save", () => {
  const failed = { kind: "failed" as const, detail: "old" };
  assert.deepEqual(afterHearing(failed, "new"), failed);
  assert.deepEqual(afterHearing({ kind: "saved" }, "new"), { kind: "saved" });
});
