import { describe, expect, it } from "vitest";
import { counterAction, encodeEvent } from "./event";

const bytes = (action: string): readonly number[] => [...encodeEvent(action)];

describe("encodeEvent", () => {
  it("encodes an action name as version 1 plus a little-endian length", () => {
    expect(bytes("increment")).toEqual([0x01, 9, 0, 0, 0, 105, 110, 99, 114, 101, 109, 101, 110, 116]);
    expect(bytes("decrement")).toEqual([0x01, 9, 0, 0, 0, 100, 101, 99, 114, 101, 109, 101, 110, 116]);
    expect(bytes("reset")).toEqual([0x01, 5, 0, 0, 0, 114, 101, 115, 101, 116]);
  });

  it("counts multi-byte utf-8 action names in bytes", () => {
    expect(bytes("你")).toEqual([0x01, 3, 0, 0, 0, 0xe4, 0xbd, 0xa0]);
    expect(bytes("café")).toEqual([0x01, 5, 0, 0, 0, 99, 97, 102, 0xc3, 0xa9]);
  });

  it("accepts only the counter actions the store exports", () => {
    expect(counterAction("increment")).toBe("increment");
    expect(counterAction("decrement")).toBe("decrement");
    expect(counterAction("reset")).toBe("reset");
    expect(() => counterAction("new step")).toThrow(/unknown counter action/);
  });
});
