// tests live next to the code they check (node:test)
import { test } from "node:test";
import assert from "node:assert/strict";

export function clamp(value: number, low: number, high: number): number {
  if (value < low) return low;
  if (value > high) return high;
  return value;
}

export function mean(values: number[]): number | undefined {
  if (values.length === 0) return undefined;
  return values.reduce((sum, value) => sum + value, 0) / values.length;
}

test("clamp keeps values inside the range", () => {
  assert.equal(clamp(5, 0, 10), 5);
  assert.equal(clamp(-3, 0, 10), 0);
  assert.equal(clamp(42, 0, 10), 10);
});

test("mean of no values is nothing", () => {
  assert.equal(mean([]), undefined);
});

test("mean of values", () => {
  assert.equal(mean([1, 2, 6]), 3);
});
