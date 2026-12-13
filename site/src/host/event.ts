import type { ActionId } from "./paint";

const encoder = new TextEncoder();

const header = (length: number): readonly number[] => [
  0x01,
  length & 0xff,
  (length >>> 8) & 0xff,
  (length >>> 16) & 0xff,
  (length >>> 24) & 0xff,
];

export const encodeEvent = (id: ActionId): Uint8Array => {
  const encoded = encoder.encode(id);
  return Uint8Array.from([...header(encoded.byteLength), ...encoded]);
};
