const encoder = new TextEncoder();

const header = (length: number): readonly number[] => [
  0x01,
  length & 0xff,
  (length >>> 8) & 0xff,
  (length >>> 16) & 0xff,
  (length >>> 24) & 0xff,
];

export const encodeEvent = (action: string): Uint8Array => {
  const encoded = encoder.encode(action);
  return Uint8Array.from([...header(encoded.byteLength), ...encoded]);
};

export const COUNTER_ACTIONS = ["increment", "decrement", "reset"] as const;
export type CounterAction = (typeof COUNTER_ACTIONS)[number];

const ACTION_NAMES = new Map<string, CounterAction>(COUNTER_ACTIONS.map((name) => [name, name]));

export const counterAction = (name: string): CounterAction => {
  const found = ACTION_NAMES.get(name);
  if (found === undefined) {
    throw new Error(`unknown counter action ${name}`);
  }
  return found;
};
