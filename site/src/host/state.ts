const STATE_VERSION = 0x01;

export class JbStateError extends Error {
  readonly name = "JbStateError";
  constructor(message: string) {
    super(message);
  }
}

export type CounterState = {
  readonly count: number;
  readonly step: number;
};

const outside = (memory: Uint8Array, start: number, size: number): boolean =>
  size < 1 || start > memory.length || size > memory.length - start;

export const copyStateBytes = (memory: Uint8Array, ptr: number, len: number): Uint8Array => {
  const start = ptr >>> 0;
  const size = len >>> 0;
  if (outside(memory, start, size)) {
    throw new JbStateError("state bytes are outside guest memory");
  }
  const copied = memory.slice(start, start + size);
  if (copied[0] !== STATE_VERSION) {
    throw new JbStateError("state version is not 1");
  }
  return copied;
};

export const decodeStateJson = (bytes: Uint8Array): unknown => {
  if (bytes.byteLength < 1 || bytes[0] !== STATE_VERSION) {
    throw new JbStateError("state version is not 1");
  }
  const text = new TextDecoder("utf-8", { fatal: true }).decode(bytes.subarray(1));
  return JSON.parse(text);
};

const wholeField = (record: object, fields: ReadonlyMap<string, unknown>, key: string): number => {
  if (!Object.hasOwn(record, key)) {
    throw new JbStateError(`state is missing ${key}`);
  }
  const raw = fields.get(key);
  if (typeof raw !== "number" || !Number.isInteger(raw)) {
    throw new JbStateError(`state ${key} is not a whole number`);
  }
  return raw;
};

export const readCounterState = (value: unknown): CounterState => {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    throw new JbStateError("state is not an object");
  }
  const fields = new Map(Object.entries(value));
  return {
    count: wholeField(value, fields, "count"),
    step: wholeField(value, fields, "step"),
  };
};
