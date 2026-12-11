import assert from "node:assert/strict";
import test from "node:test";
import { label } from "./solution.ts";

test("a failure shows its detail", () => {
  assert.equal(label({ kind: "failed", detail: "offline" }), "offline");
});

test("saving and saved keep their words", () => {
  assert.equal(label({ kind: "saving" }), "saving");
  assert.equal(label({ kind: "saved" }), "saved");
});
