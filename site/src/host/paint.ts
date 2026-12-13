declare const actionBrand: unique symbol;

export type ActionId = string & { readonly [actionBrand]: "ActionId" };

export const asActionId = (value: string): ActionId => value as ActionId;

export type Role = "title" | "body" | "label" | "error" | "smallPrint" | "code";
export type Axis = "down" | "beside";

export type PaintNode =
  | { readonly kind: "text"; readonly text: string; readonly value: string; readonly role: Role }
  | { readonly kind: "stack"; readonly axis: Axis; readonly children: readonly PaintNode[] }
  | { readonly kind: "list"; readonly rows: readonly PaintRow[] }
  | { readonly kind: "button"; readonly text: string; readonly label: string; readonly enabled: boolean; readonly action: ActionId }
  | { readonly kind: "link"; readonly text: string; readonly label: string; readonly action: ActionId }
  | { readonly kind: "switch"; readonly field: string; readonly value: boolean; readonly label: string; readonly text: string }
  | { readonly kind: "picture"; readonly source: string; readonly description: string; readonly text: string }
  | { readonly kind: "gap"; readonly size: number }
  | { readonly kind: "scrolling"; readonly child: PaintNode }
  | { readonly kind: "waiting"; readonly text: string }
  | { readonly kind: "field"; readonly field: string; readonly value: string; readonly hint: string; readonly text: string }
  | { readonly kind: "rule" };

export type PaintRow = {
  readonly kind: "row";
  readonly key: string;
  readonly title: string;
  readonly text: string;
  readonly subtitle: string;
  readonly action: ActionId;
};

export class PaintError extends Error {
  readonly name = "PaintError";
  constructor(message: string) {
    super(message);
  }
}

const MAX_DEPTH = 32;
const MAX_NODES = 4096;

const textDecoder = new TextDecoder("utf-8");

const ROLES: Readonly<Record<string, Role>> = {
  title: "title",
  body: "body",
  label: "label",
  error: "error",
  smallPrint: "smallPrint",
  code: "code",
};

const AXES: Readonly<Record<string, Axis>> = {
  down: "down",
  beside: "beside",
};

type RecordValue = Readonly<Record<string, unknown>>;

type Decoded = {
  readonly node: PaintNode;
  readonly count: number;
};

type Frame = {
  readonly depth: number;
  readonly count: number;
};

type Decoder = (record: RecordValue, frame: Frame) => Decoded;

const asRecord = (value: unknown): RecordValue => {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    throw new PaintError("paint node is not an object");
  }
  return value as RecordValue;
};

const readString = (record: RecordValue, key: string): string => {
  const value = record[key];
  if (typeof value !== "string") {
    throw new PaintError(`${key} is not a string`);
  }
  return value;
};

const stringField = (record: RecordValue, key: string): string | null => {
  const value = record[key];
  if (typeof value !== "string") {
    return null;
  }
  return value;
};

const displayText = (record: RecordValue): string => {
  const text = stringField(record, "text");
  if (text !== null) {
    return text;
  }
  const value = stringField(record, "value");
  if (value !== null) {
    return value;
  }
  const label = stringField(record, "label");
  if (label !== null) {
    return label;
  }
  throw new PaintError("text is missing");
};

const readBoolean = (record: RecordValue, key: string): boolean => {
  const value = record[key];
  if (typeof value !== "boolean") {
    throw new PaintError(`${key} is not a boolean`);
  }
  return value;
};

const readNumber = (record: RecordValue, key: string): number => {
  const value = record[key];
  if (typeof value !== "number" || !Number.isFinite(value)) {
    throw new PaintError(`${key} is not a number`);
  }
  return value;
};

const readRole = (value: unknown): Role => {
  if (typeof value !== "string") {
    throw new PaintError("role is not a string");
  }
  const role = ROLES[value];
  if (role === undefined) {
    throw new PaintError(`unknown role ${value}`);
  }
  return role;
};

const readAxis = (record: RecordValue): Axis => {
  const axis = AXES[readString(record, "axis")];
  if (axis === undefined) {
    throw new PaintError("unknown axis");
  }
  return axis;
};

const readArray = (record: RecordValue, key: string): readonly unknown[] => {
  const value = record[key];
  if (!Array.isArray(value)) {
    throw new PaintError(`${key} is not an array`);
  }
  return value;
};

const parseJson = (text: string): unknown => {
  try {
    return JSON.parse(text);
  } catch (error) {
    const message = error instanceof Error ? error.message : "invalid json";
    throw new PaintError(message);
  }
};

const decodeRow = (value: unknown): PaintRow => {
  const record = asRecord(value);
  const kind = readString(record, "kind");
  if (kind !== "row") {
    throw new PaintError("row kind is not row");
  }
  return {
    kind: "row",
    key: readString(record, "key"),
    title: readString(record, "title"),
    text: displayText(record),
    subtitle: readString(record, "subtitle"),
    action: asActionId(readString(record, "action")),
  };
};

const decodeList = (
  values: readonly unknown[],
  depth: number,
  count: number,
): { readonly nodes: readonly PaintNode[]; readonly count: number } =>
  values.reduce<{ readonly nodes: readonly PaintNode[]; readonly count: number }>((state, value) => {
    const decoded = decodeNode(value, depth, state.count);
    return { nodes: [...state.nodes, decoded.node], count: decoded.count };
  }, { nodes: [], count });

const decodeText = (record: RecordValue, frame: Frame): Decoded => {
  const text = displayText(record);
  return {
    node: { kind: "text", text, value: stringField(record, "value") ?? text, role: readRole(record.role) },
    count: frame.count,
  };
};

const decodeStack = (record: RecordValue, frame: Frame): Decoded => {
  const children = decodeList(readArray(record, "children"), frame.depth + 1, frame.count);
  return { node: { kind: "stack", axis: readAxis(record), children: children.nodes }, count: children.count };
};

const decodeRows = (record: RecordValue, frame: Frame): Decoded => ({
  node: { kind: "list", rows: readArray(record, "rows").map(decodeRow) },
  count: frame.count,
});

const decodeButton = (record: RecordValue, frame: Frame): Decoded => {
  const text = displayText(record);
  return {
    node: {
      kind: "button",
      text,
      label: stringField(record, "label") ?? text,
      enabled: readBoolean(record, "enabled"),
      action: asActionId(readString(record, "action")),
    },
    count: frame.count,
  };
};

const decodeLink = (record: RecordValue, frame: Frame): Decoded => {
  const text = displayText(record);
  return {
    node: {
      kind: "link",
      text,
      label: stringField(record, "label") ?? text,
      action: asActionId(readString(record, "action")),
    },
    count: frame.count,
  };
};

const decodeSwitch = (record: RecordValue, frame: Frame): Decoded => {
  const text = displayText(record);
  return {
    node: {
      kind: "switch",
      field: readString(record, "field"),
      value: readBoolean(record, "value"),
      label: stringField(record, "label") ?? text,
      text,
    },
    count: frame.count,
  };
};

const decodePicture = (record: RecordValue, frame: Frame): Decoded => {
  const text = displayText(record);
  return {
    node: {
      kind: "picture",
      source: readString(record, "source"),
      description: stringField(record, "description") ?? text,
      text,
    },
    count: frame.count,
  };
};

const decodeGap = (record: RecordValue, frame: Frame): Decoded => ({
  node: { kind: "gap", size: readNumber(record, "size") },
  count: frame.count,
});

const decodeScrolling = (record: RecordValue, frame: Frame): Decoded => {
  const child = decodeNode(record.child, frame.depth + 1, frame.count);
  return { node: { kind: "scrolling", child: child.node }, count: child.count };
};

const decodeWaiting = (record: RecordValue, frame: Frame): Decoded => ({
  node: { kind: "waiting", text: displayText(record) },
  count: frame.count,
});

const decodeField = (record: RecordValue, frame: Frame): Decoded => ({
  node: {
    kind: "field",
    field: readString(record, "field"),
    value: stringField(record, "value") ?? "",
    hint: stringField(record, "hint") ?? "",
    text: displayText(record),
  },
  count: frame.count,
});

const decodeRule = (record: RecordValue, frame: Frame): Decoded => {
  const kind = readString(record, "kind");
  if (kind !== "rule") {
    throw new PaintError(`unknown paint kind ${kind}`);
  }
  return { node: { kind: "rule" }, count: frame.count };
};

const DECODERS: Readonly<Record<string, Decoder>> = {
  text: decodeText,
  stack: decodeStack,
  list: decodeRows,
  button: decodeButton,
  link: decodeLink,
  switch: decodeSwitch,
  picture: decodePicture,
  gap: decodeGap,
  scrolling: decodeScrolling,
  waiting: decodeWaiting,
  field: decodeField,
  rule: decodeRule,
};

const decodeNode = (value: unknown, depth: number, count: number): Decoded => {
  if (depth > MAX_DEPTH) {
    throw new PaintError("paint nesting is deeper than 32");
  }
  if (count >= MAX_NODES) {
    throw new PaintError("paint has more than 4096 nodes");
  }
  const record = asRecord(value);
  const kind = readString(record, "kind");
  const decode = DECODERS[kind];
  if (decode === undefined) {
    throw new PaintError(`unknown paint kind ${kind}`);
  }
  return decode(record, { depth, count: count + 1 });
};

export const decodePaint = (bytes: Uint8Array): readonly PaintNode[] => {
  const layout = bytes[0];
  if (layout !== 0x01) {
    throw new PaintError("jb_paint byte 0 is not layout 1");
  }
  const parsed = parseJson(textDecoder.decode(bytes.subarray(1)));
  if (!Array.isArray(parsed)) {
    throw new PaintError("paint is not an array");
  }
  return decodeList(parsed, 1, 0).nodes;
};
