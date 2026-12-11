import assert from "node:assert/strict";
import test from "node:test";
import { cityMissing } from "./solution.ts";

test("spaces are a missing city", () => {
  assert.equal(cityMissing("   "), true);
});

test("ada is a city", () => {
  assert.equal(cityMissing("ada"), false);
});
