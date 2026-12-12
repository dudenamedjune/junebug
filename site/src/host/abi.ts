const WASM_MAGIC = [0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00] as const;
const ABI_MAJOR_FROM_SHAPE = 1;
const ALLOWED_IMPORTS = new Set(["jb_print", "jb_panic", "jb_paint", "jb_random"]);
const REQUIRED_EXPORTS = ["memory", "jb_entry", "jb_fail_ptr", "jb_fail_len", "jb_halt_code_get"] as const;

const IMPORT_KIND: Readonly<Record<number, string>> = {
  0: "func",
  1: "table",
  2: "memory",
  3: "global",
};

type Cursor = { readonly at: number; readonly value: number };
type Named = { readonly at: number; readonly text: string };
type Section = { readonly id: number; readonly body: Uint8Array };
type ImportItem = { readonly module: string; readonly name: string; readonly kind: string };
type ExportItem = { readonly name: string };
type ReadOne<T> = (bytes: Uint8Array, at: number) => { readonly at: number; readonly item: T };

const readUleb = (bytes: Uint8Array, at: number, shift = 0, acc = 0): Cursor => {
  const byte = bytes[at];
  if (byte === undefined || shift > 28) {
    throw new Error("uleb");
  }
  const value = acc + (byte & 0x7f) * 2 ** shift;
  if ((byte & 0x80) === 0) {
    return { at: at + 1, value };
  }
  return readUleb(bytes, at + 1, shift + 7, value);
};

const readName = (bytes: Uint8Array, at: number): Named => {
  const size = readUleb(bytes, at);
  const end = size.at + size.value;
  if (end > bytes.length) {
    throw new Error("name");
  }
  return { at: end, text: new TextDecoder().decode(bytes.subarray(size.at, end)) };
};

const skipLimits = (bytes: Uint8Array, at: number): number => {
  const flags = bytes[at] ?? 0;
  const minimum = readUleb(bytes, at + 1);
  if ((flags & 1) === 0) {
    return minimum.at;
  }
  return readUleb(bytes, minimum.at).at;
};

const skipAfterKind = (bytes: Uint8Array, at: number, kind: number): number => {
  if (kind === 0) {
    return readUleb(bytes, at).at;
  }
  if (kind === 1) {
    return skipLimits(bytes, at + 1);
  }
  if (kind === 2) {
    return skipLimits(bytes, at);
  }
  if (kind === 3) {
    return at + 2;
  }
  throw new Error(`import kind ${kind}`);
};

const readImport = (bytes: Uint8Array, at: number): { readonly at: number; readonly item: ImportItem } => {
  const moduleName = readName(bytes, at);
  const field = readName(bytes, moduleName.at);
  const kind = bytes[field.at];
  const label = kind === undefined ? undefined : IMPORT_KIND[kind];
  if (kind === undefined || label === undefined) {
    throw new Error(`import kind ${String(kind)}`);
  }
  return {
    at: skipAfterKind(bytes, field.at + 1, kind),
    item: { module: moduleName.text, name: field.text, kind: label },
  };
};

const readExport = (bytes: Uint8Array, at: number): { readonly at: number; readonly item: ExportItem } => {
  const name = readName(bytes, at);
  const index = readUleb(bytes, name.at + 1);
  return { at: index.at, item: { name: name.text } };
};

const readCounted = <T>(bytes: Uint8Array, at: number, count: number, readOne: ReadOne<T>): readonly T[] => {
  if (count <= 0) {
    return [];
  }
  const next = readOne(bytes, at);
  return [next.item, ...readCounted(bytes, next.at, count - 1, readOne)];
};

const parseImports = (body: Uint8Array): readonly ImportItem[] => {
  const count = readUleb(body, 0);
  return readCounted(body, count.at, count.value, readImport);
};

const parseExports = (body: Uint8Array): readonly ExportItem[] => {
  const count = readUleb(body, 0);
  return readCounted(body, count.at, count.value, readExport);
};

const readSections = (bytes: Uint8Array, at: number): readonly Section[] => {
  if (at >= bytes.length) {
    return [];
  }
  const id = bytes[at];
  if (id === undefined) {
    return [];
  }
  const size = readUleb(bytes, at + 1);
  const end = size.at + size.value;
  if (end > bytes.length) {
    throw new Error("section");
  }
  return [{ id, body: bytes.subarray(size.at, end) }, ...readSections(bytes, end)];
};

const customMajor = (body: Uint8Array): number | null => {
  const name = readName(body, 0);
  const rest = body.subarray(name.at);
  if (name.text !== "junebug-abi" || rest.length < 4) {
    return null;
  }
  const b0 = rest[0] ?? 0;
  const b1 = rest[1] ?? 0;
  const b2 = rest[2] ?? 0;
  const b3 = rest[3] ?? 0;
  return (b0 | (b1 << 8) | (b2 << 16) | (b3 << 24)) >>> 0;
};

const hasWasmHeader = (bytes: Uint8Array): boolean =>
  WASM_MAGIC.every((byte, index) => bytes[index] === byte);

const isV1 = (imports: readonly ImportItem[], exports: readonly ExportItem[]): boolean => {
  const importsMatch = imports.every(
    (item) => item.module === "jb" && item.kind === "func" && ALLOWED_IMPORTS.has(item.name),
  );
  const names = new Set(imports.map((item) => item.name));
  const exportNames = new Set(exports.map((item) => item.name));
  if (!importsMatch || !names.has("jb_print") || !names.has("jb_panic")) {
    return false;
  }
  return REQUIRED_EXPORTS.every((name) => exportNames.has(name));
};

const majorFromSections = (sections: readonly Section[]): number => {
  const tagged = sections.flatMap((section) => {
    if (section.id !== 0) {
      return [];
    }
    const major = customMajor(section.body);
    if (major === null) {
      return [];
    }
    return [major];
  });
  const first = tagged[0];
  if (first !== undefined) {
    return first;
  }
  const imports = sections.flatMap((section) => (section.id === 2 ? parseImports(section.body) : []));
  const exports = sections.flatMap((section) => (section.id === 7 ? parseExports(section.body) : []));
  if (isV1(imports, exports)) {
    return ABI_MAJOR_FROM_SHAPE;
  }
  return 0;
};

/** Major from a `junebug-abi` custom section, or 1 when the import and export shape is ABI 1. Otherwise 0. */
export const moduleAbiMajor = (bytes: Uint8Array): number => {
  if (!hasWasmHeader(bytes)) {
    return 0;
  }
  try {
    return majorFromSections(readSections(bytes, 8));
  } catch {
    return 0;
  }
};
