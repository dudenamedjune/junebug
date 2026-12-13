const WASM_HEADER = [0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00] as const;
const PAINT_PONG = 160;
const EVENT_BUFFER = 320;
export const SCREEN_EVENT_CAP = 32;

const I32 = 0x7f;
const END = 0x0b;
const CALL = 0x10;
const LOCAL_GET = 0x20;
const I32_LOAD8_U = 0x2d;
const IF = 0x04;
const ELSE = 0x05;
const EMPTY_BLOCK = 0x40;
const I32_CONST = 0x41;
const I32_EQ = 0x46;
const I32_ADD = 0x6a;
const I32_AND = 0x71;

const join = (...parts: readonly (readonly number[])[]): readonly number[] =>
  parts.reduce<readonly number[]>((all, part) => [...all, ...part], []);

const uleb = (value: number): readonly number[] => {
  const byte = value & 0x7f;
  const rest = Math.floor(value / 128);
  if (rest === 0) {
    return [byte];
  }
  return [byte | 0x80, ...uleb(rest)];
};

const sleb = (value: number): readonly number[] => {
  const byte = value & 0x7f;
  const next = value >> 7;
  const finished = (next === 0 && (byte & 0x40) === 0) || (next === -1 && (byte & 0x40) !== 0);
  if (finished) {
    return [byte];
  }
  return [byte | 0x80, ...sleb(next)];
};

const utf8 = (text: string): readonly number[] => [...new TextEncoder().encode(text)];

const sized = (bytes: readonly number[]): readonly number[] => join(uleb(bytes.length), bytes);

const nameBytes = (text: string): readonly number[] => sized(utf8(text));

const section = (id: number, body: readonly number[]): readonly number[] => join([id], uleb(body.length), body);

const vector = (items: readonly (readonly number[])[]): readonly number[] => join(uleb(items.length), ...items);

const i32const = (value: number): readonly number[] => join([I32_CONST], sleb(value));

const paintBytes = (text: string): readonly number[] => [
  0x01,
  ...utf8(JSON.stringify([{ kind: "text", text, value: text, role: "title" }])),
];

const fits = (bytes: readonly number[], at: number, limit: number): readonly number[] => {
  if (at + bytes.length > limit) {
    throw new Error("screen fixture paints overlap");
  }
  return bytes;
};

const overlay = (base: readonly number[], at: number, bytes: readonly number[]): readonly number[] =>
  base.map((byte, index) => {
    const placed = bytes[index - at];
    if (placed === undefined) {
      return byte;
    }
    return placed;
  });

const codeEntry = (instructions: readonly number[]): readonly number[] =>
  join(uleb(instructions.length + 1), [0x00], instructions);

const byteEquals = (offset: number, charCode: number): readonly number[] =>
  join([LOCAL_GET, 0x00], i32const(offset), [I32_ADD, I32_LOAD8_U, 0x00, 0x00], i32const(charCode), [I32_EQ]);

const pingCheck = (): readonly number[] =>
  [
    join([LOCAL_GET, 0x01], i32const(9), [I32_EQ]),
    byteEquals(5, 112),
    byteEquals(6, 105),
    byteEquals(7, 110),
    byteEquals(8, 103),
  ].reduce<readonly number[]>((acc, check, index) => {
    if (index === 0) {
      return check;
    }
    return join(acc, check, [I32_AND]);
  }, []);

const importFunc = (field: string): readonly number[] => join(nameBytes("jb"), nameBytes(field), [0x00, 0x00]);

const exportFunc = (field: string, index: number): readonly number[] => join(nameBytes(field), [0x00], uleb(index));

const exportMemory = (): readonly number[] => join(nameBytes("memory"), [0x02], uleb(0));

export const abiShapeModule = (extraExports: readonly string[]): Uint8Array => {
  const imports = section(2, vector([importFunc("jb_print"), importFunc("jb_panic")]));
  const required = ["jb_entry", "jb_fail_ptr", "jb_fail_len", "jb_halt_code_get"];
  const names = [...required, ...extraExports];
  const exports = section(
    7,
    vector([exportMemory(), ...names.map((field, index) => exportFunc(field, index))]),
  );
  return Uint8Array.from(join(WASM_HEADER, imports, exports));
};

export const screenModule = (): Uint8Array => {
  const ready = fits(paintBytes("ready"), 0, PAINT_PONG);
  const pong = fits(paintBytes("pong"), PAINT_PONG, EVENT_BUFFER);
  const types = section(
    1,
    vector([
      join([0x60], uleb(2), [I32, I32], uleb(0)),
      join([0x60], uleb(0), uleb(1), [I32]),
    ]),
  );
  const imports = section(
    2,
    vector([importFunc("jb_print"), importFunc("jb_panic"), importFunc("jb_paint")]),
  );
  const functions = section(3, join(uleb(7), [1, 1, 1, 1, 1, 1, 0]));
  const memory = section(5, join(uleb(1), [0x00, 0x01]));
  const exports = section(
    7,
    vector([
      exportMemory(),
      exportFunc("jb_entry", 3),
      exportFunc("jb_fail_ptr", 4),
      exportFunc("jb_fail_len", 5),
      exportFunc("jb_halt_code_get", 6),
      exportFunc("jb_event_buf_ptr", 7),
      exportFunc("jb_event_buf_cap", 8),
      exportFunc("jb_event", 9),
    ]),
  );
  const paintCall = (at: number, length: number): readonly number[] =>
    join(i32const(at), i32const(length), [CALL, 0x02]);
  const returnsZero = codeEntry(join(i32const(0), [END]));
  const entry = codeEntry(join(paintCall(0, ready.length), i32const(0), [END]));
  const event = codeEntry(
    join(
      pingCheck(),
      [IF, EMPTY_BLOCK],
      paintCall(PAINT_PONG, pong.length),
      [ELSE],
      paintCall(0, ready.length),
      [END, END],
    ),
  );
  const code = section(
    10,
    join(
      uleb(7),
      entry,
      returnsZero,
      returnsZero,
      returnsZero,
      codeEntry(join(i32const(EVENT_BUFFER), [END])),
      codeEntry(join(i32const(SCREEN_EVENT_CAP), [END])),
      event,
    ),
  );
  const dataBytes = overlay(overlay(Array.from({ length: EVENT_BUFFER + SCREEN_EVENT_CAP }, () => 0), 0, ready), PAINT_PONG, pong);
  const data = section(11, join(uleb(1), [0x00], i32const(0), [END], uleb(dataBytes.length), dataBytes));
  return Uint8Array.from(join(WASM_HEADER, types, imports, functions, memory, exports, code, data));
};
