import { describe, expect, it } from "vitest";
import { encodeEvent } from "./event";
import { asActionId } from "./paint";

const bytes = (id: string): readonly number[] => [...encodeEvent(asActionId(id))];

describe("encodeEvent", () => {
  it("encodes an ascii action id", () => {
    expect(bytes("ping")).toEqual([0x01, 4, 0, 0, 0, 112, 105, 110, 103]);
  });

  it("counts multi-byte utf-8 action ids in bytes", () => {
    expect(bytes("你")).toEqual([0x01, 3, 0, 0, 0, 0xe4, 0xbd, 0xa0]);
    expect(bytes("café")).toEqual([0x01, 5, 0, 0, 0, 99, 97, 102, 0xc3, 0xa9]);
  });
});
