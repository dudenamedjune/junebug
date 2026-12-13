import type { JbAbi } from "./junebug-host";

const ABI_NAME = "junebug-abi";
const V1_IMPORTS = ["jb_print", "jb_panic", "jb_paint", "jb_random"] as const;
const V1_EXPORTS = ["memory", "jb_entry", "jb_fail_ptr", "jb_fail_len", "jb_halt_code_get"] as const;

type Cursor = {
  readonly value: number;
  readonly next: number;
};

type ImportName = {
  readonly module: string;
  readonly name: string;
  readonly kind: number;
};

type Section = {
  readonly id: number;
  readonly body: Uint8Array;
  readonly next: number;
};

const textDecoder = new TextDecoder();

const readUlebAt = (bytes: Uint8Array, at: number, shift: number, acc: number): Cursor => {
  if (shift > 28) {
    throw new Error("uleb too wide");
  }
  const byte = bytes[at];
  if (byte === undefined) {
    throw new Error("truncated wasm");
  }
  const nextAcc = acc + (byte & 0x7f) * 2 ** shift;
  if ((byte & 0x80) === 0) {
    return { value: nextAcc, next: at + 1 };
  }
  return readUlebAt(bytes, at + 1, shift + 7, nextAcc);
};

const readUleb = (bytes: Uint8Array, at: number): Cursor => readUlebAt(bytes, at, 0, 0);

const readName = (bytes: Uint8Array, at: number): { readonly text: string; readonly next: number } => {
  const size = readUleb(bytes, at);
  const end = size.next + size.value;
  if (end > bytes.length) {
    throw new Error("truncated name");
  }
  return { text: textDecoder.decode(bytes.subarray(size.next, end)), next: end };
};

const skipLimits = (bytes: Uint8Array, at: number): number => {
  const flags = bytes[at];
  if (flags === undefined) {
    throw new Error("truncated limits");
  }
  const min = readUleb(bytes, at + 1);
  if ((flags & 0x01) === 0) {
    return min.next;
  }
  return readUleb(bytes, min.next).next;
};

const skipImportDesc = (bytes: Uint8Array, at: number): number => {
  const kind = bytes[at];
  if (kind === 0x00) {
    return readUleb(bytes, at + 1).next;
  }
  if (kind === 0x01) {
    return skipLimits(bytes, at + 2);
  }
  if (kind === 0x02) {
    return skipLimits(bytes, at + 1);
  }
  if (kind === 0x03) {
    return at + 3;
  }
  throw new Error("unknown import kind");
};

const readImport = (bytes: Uint8Array, at: number): { readonly item: ImportName; readonly next: number } => {
  const moduleName = readName(bytes, at);
  const field = readName(bytes, moduleName.next);
  const kind = bytes[field.next];
  if (kind === undefined) {
    throw new Error("truncated import");
  }
  return {
    item: { module: moduleName.text, name: field.text, kind },
    next: skipImportDesc(bytes, field.next),
  };
};

const readImports = (bytes: Uint8Array, at: number, left: number): readonly ImportName[] => {
  if (left === 0) {
    return [];
  }
  const one = readImport(bytes, at);
  return [one.item, ...readImports(bytes, one.next, left - 1)];
};

const readExportName = (bytes: Uint8Array, at: number): { readonly name: string; readonly next: number } => {
  const name = readName(bytes, at);
  return { name: name.text, next: readUleb(bytes, name.next + 1).next };
};

const readExportNames = (bytes: Uint8Array, at: number, left: number): readonly string[] => {
  if (left === 0) {
    return [];
  }
  const one = readExportName(bytes, at);
  return [one.name, ...readExportNames(bytes, one.next, left - 1)];
};

const readSection = (bytes: Uint8Array, at: number): Section | null => {
  if (at >= bytes.length) {
    return null;
  }
  const id = bytes[at];
  if (id === undefined) {
    return null;
  }
  const size = readUleb(bytes, at + 1);
  const end = size.next + size.value;
  if (end > bytes.length) {
    throw new Error("truncated section");
  }
  return { id, body: bytes.subarray(size.next, end), next: end };
};

const sectionsFrom = (bytes: Uint8Array, at: number): readonly Section[] => {
  const section = readSection(bytes, at);
  if (section === null) {
    return [];
  }
  return [section, ...sectionsFrom(bytes, section.next)];
};

const isWasm = (bytes: Uint8Array): boolean =>
  bytes.length >= 8 &&
  bytes[0] === 0x00 &&
  bytes[1] === 0x61 &&
  bytes[2] === 0x73 &&
  bytes[3] === 0x6d &&
  bytes[4] === 0x01 &&
  bytes[5] === 0x00 &&
  bytes[6] === 0x00 &&
  bytes[7] === 0x00;

const namedPayload = (body: Uint8Array, wanted: string): Uint8Array | null => {
  if (body.length === 0) {
    return null;
  }
  const name = readName(body, 0);
  if (name.text !== wanted) {
    return null;
  }
  return body.subarray(name.next);
};

const abiPayload = (list: readonly Section[]): Uint8Array | null => {
  const found = list.find((section) => section.id === 0 && namedPayload(section.body, ABI_NAME) !== null);
  if (found === undefined) {
    return null;
  }
  return namedPayload(found.body, ABI_NAME);
};

const u32 = (bytes: Uint8Array, at: number): number => {
  const b0 = bytes[at] ?? 0;
  const b1 = bytes[at + 1] ?? 0;
  const b2 = bytes[at + 2] ?? 0;
  const b3 = bytes[at + 3] ?? 0;
  return (b0 | (b1 << 8) | (b2 << 16) | (b3 << 24)) >>> 0;
};

const EVENT_BUFFER_EXPORTS = ["jb_event_buf_ptr", "jb_event_buf_cap"] as const;

const minorFromExports = (names: readonly string[]): number => {
  const sawBuffer = EVENT_BUFFER_EXPORTS.some((name) => names.includes(name));
  if (sawBuffer) {
    return 1;
  }
  return 0;
};

const minorFromTag = (payload: Uint8Array, fromExports: number): number => {
  if (payload.length < 8) {
    return fromExports;
  }
  const tagged = u32(payload, 4);
  if (tagged > fromExports) {
    return tagged;
  }
  return fromExports;
};

const importNames = (list: readonly Section[]): readonly ImportName[] => {
  const section = list.find((item) => item.id === 2);
  if (section === undefined) {
    return [];
  }
  const count = readUleb(section.body, 0);
  return readImports(section.body, count.next, count.value);
};

const exportNames = (list: readonly Section[]): readonly string[] => {
  const section = list.find((item) => item.id === 7);
  if (section === undefined) {
    return [];
  }
  const count = readUleb(section.body, 0);
  return readExportNames(section.body, count.next, count.value);
};

const allowedImport = (item: ImportName): boolean =>
  item.module === "jb" && item.kind === 0 && V1_IMPORTS.some((name) => name === item.name);

const hasV1Shape = (list: readonly Section[]): boolean => {
  const imports = importNames(list);
  const foreign = imports.some((item) => !allowedImport(item));
  const sawPrint = imports.some((item) => item.module === "jb" && item.name === "jb_print");
  const sawPanic = imports.some((item) => item.module === "jb" && item.name === "jb_panic");
  const names = exportNames(list);
  const exportsOk = V1_EXPORTS.every((name) => names.includes(name));
  return !foreign && sawPrint && sawPanic && exportsOk;
};

export const readModuleAbi = (bytes: Uint8Array): JbAbi | null => {
  if (!isWasm(bytes)) {
    return null;
  }
  const list = sectionsFrom(bytes, 8);
  const fromExports = minorFromExports(exportNames(list));
  const tagged = abiPayload(list);
  if (tagged !== null && tagged.length >= 4) {
    return { major: u32(tagged, 0), minor: minorFromTag(tagged, fromExports) };
  }
  if (hasV1Shape(list)) {
    return { major: 1, minor: fromExports };
  }
  return null;
};

export const guestImportNames = (bytes: Uint8Array): readonly string[] => {
  if (!isWasm(bytes)) {
    return [];
  }
  return importNames(sectionsFrom(bytes, 8)).map((item) => `${item.module}.${item.name}`);
};

const ulebBytes = (value: number): readonly number[] => {
  const byte = value & 0x7f;
  const rest = Math.floor(value / 128);
  if (rest === 0) {
    return [byte];
  }
  return [byte | 0x80, ...ulebBytes(rest)];
};

const u32Bytes = (value: number): readonly number[] => [
  value & 0xff,
  (value >>> 8) & 0xff,
  (value >>> 16) & 0xff,
  (value >>> 24) & 0xff,
];

export const withAbiSection = (bytes: Uint8Array, major: number, minor: number): Uint8Array => {
  const name = [...new TextEncoder().encode(ABI_NAME)];
  const payload = [...u32Bytes(major), ...u32Bytes(minor)];
  const body = [...ulebBytes(name.length), ...name, ...payload];
  const section = [0, ...ulebBytes(body.length), ...body];
  return Uint8Array.from([...bytes, ...section]);
};
