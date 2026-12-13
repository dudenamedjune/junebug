import { describe, expect, it } from "vitest";
import { dynamoRateLimiter } from "../src/runtime/rate-limit";
import { memoryDynamo } from "./helpers/fakes";

const NOW = Date.UTC(2026, 0, 15, 12, 30, 0);
const WINDOWS = [
  { limit: 10, windowSeconds: 3600 },
  { limit: 40, windowSeconds: 86400 },
] as const;

const start = (windowSeconds: number): number => Math.floor(NOW / 1000 / windowSeconds) * windowSeconds;

const limiter = (store: ReturnType<typeof memoryDynamo>) =>
  dynamoRateLimiter({ send: (command) => store.send(command), tableName: "ledger", windows: WINDOWS });

describe("per-IP rate limiter", () => {
  it("admits the 10th request in the hour and denies the 11th without burning a daily slot", async () => {
    const store = memoryDynamo();
    const admit = limiter(store);
    const results = await Promise.all(Array.from({ length: 10 }, () => admit.admit("203.0.113.9", NOW)));
    expect(results.every(Boolean)).toBe(true);
    const dayKey = `rate#203.0.113.9#86400#${start(86400)}`;
    expect(store.items.get(dayKey)?.count).toBe(10);
    expect(await admit.admit("203.0.113.9", NOW)).toBe(false);
    expect(store.items.get(dayKey)?.count).toBe(10);
  });

  it("denies the 41st request of the day", async () => {
    const store = memoryDynamo();
    const hour = `rate#203.0.113.9#3600#${start(3600)}`;
    const day = `rate#203.0.113.9#86400#${start(86400)}`;
    store.items.set(hour, { count: 0 });
    store.items.set(day, { count: 40 });
    expect(await limiter(store).admit("203.0.113.9", NOW)).toBe(false);
    expect(store.items.get(hour)?.count).toBe(0);
  });

  it("keys the window start and sets a TTL an hour after the window ends", async () => {
    const store = memoryDynamo();
    await limiter(store).admit("203.0.113.9", NOW);
    const hour = start(3600);
    const key = `rate#203.0.113.9#3600#${hour}`;
    expect(store.items.get(key)?.count).toBe(1);
    expect(store.items.get(key)?.expiresAt).toBe(hour + 3600 + 3600);
  });

  it("throws when DynamoDB fails for a reason other than the condition", async () => {
    const store = memoryDynamo();
    store.throwNext(new Error("down"));
    await expect(limiter(store).admit("203.0.113.9", NOW)).rejects.toThrow("down");
  });
});
