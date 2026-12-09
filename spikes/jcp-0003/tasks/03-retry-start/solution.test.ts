import assert from "node:assert/strict";
import test from "node:test";
import { retryFrom } from "./solution.ts";

test("retrying starts from lamp", () => {
  assert.equal(retryFrom(), "lamp");
});
