import assert from "node:assert/strict";
import test from "node:test";
import { classify } from "./solution.ts";

test("the decision is one flat list", () => {
  assert.equal(classify(1001), "huge");
  assert.equal(classify(101), "big");
  assert.equal(classify(10), "small");
});
