import { describe, expect, it } from "vitest";
import { dynamoLedger, micros } from "../src/runtime/ledger";
import { memoryDynamo } from "./helpers/fakes";

const NOW = Date.UTC(2026, 0, 15, 12);
const MONTH = "spend#month#2026-01";
const DAY = "spend#day#2026-01-15";

const ledger = (store: ReturnType<typeof memoryDynamo>, monthly = 5, daily = 1) =>
  dynamoLedger({
    send: (command) => store.send(command),
    tableName: "ledger",
    monthlyCeilingUsd: monthly,
    dailyCeilingUsd: daily,
    now: () => NOW,
  });

const numbers = (store: ReturnType<typeof memoryDynamo>, name: string): readonly string[] => {
  const update = store.calls[0]?.input.TransactItems?.[0]?.Update?.ExpressionAttributeValues;
  return [update?.[name]?.N ?? ""];
};

describe("dynamo ledger", () => {
  it("rounds USD up to integer micro-USD", () => {
    expect(micros(1)).toBe(1_000_000);
    expect(micros(0.0000004)).toBe(1);
    expect(micros(1.2)).toBe(1_200_000);
  });

  it("reserves under the ceiling", async () => {
    const store = memoryDynamo();
    expect(await ledger(store).reserve(0.01)).toBe(true);
    expect(store.items.get(MONTH)?.committedMicros).toBe(micros(0.01));
    expect(store.items.get(DAY)?.committedMicros).toBe(micros(0.01));
    expect(store.items.get(MONTH)?.expiresAt).toBeTypeOf("number");
  });

  it("returns false at the ceiling and leaves the other item unchanged", async () => {
    const store = memoryDynamo();
    store.items.set(MONTH, { committedMicros: micros(5) });
    store.items.set(DAY, { committedMicros: 0 });
    expect(await ledger(store).reserve(0.01)).toBe(false);
    expect(store.items.get(DAY)?.committedMicros).toBe(0);
  });

  it("returns false with zero calls when the reserve itself exceeds a ceiling", async () => {
    const store = memoryDynamo();
    expect(await ledger(store, 5, 1).reserve(2)).toBe(false);
    expect(store.calls).toHaveLength(0);
  });

  it("returns false when only the day item is over its limit", async () => {
    const store = memoryDynamo();
    store.items.set(DAY, { committedMicros: micros(1) });
    expect(await ledger(store).reserve(0.01)).toBe(false);
    expect(store.items.has(MONTH)).toBe(false);
  });

  it("settles a negative delta and the actual spent micros", async () => {
    const store = memoryDynamo();
    await ledger(store).settle(1, 0.25);
    expect(numbers(store, ":delta")).toEqual([String(micros(0.25) - micros(1))]);
    expect(numbers(store, ":actual")).toEqual([String(micros(0.25))]);
    expect(store.items.get(MONTH)?.spentMicros).toBe(micros(0.25));
    expect(store.items.get(DAY)?.committedMicros).toBe(micros(0.25) - micros(1));
  });

  it("throws when the cancellation is not a condition failure", async () => {
    const store = memoryDynamo();
    store.throwNext(new Error("throttle"));
    await expect(ledger(store).reserve(0.01)).rejects.toThrow("throttle");
  });
});
