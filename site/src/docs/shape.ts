import {
  ADAPTER_ROW_FIELDS,
  ADAPTER_STATUSES,
  CAPABILITIES,
  CATALOG,
  DEMO_IDS,
  HOST_LANGS,
  TONES,
  isWidgetKind,
  type AdapterRow,
  type AdapterStatus,
  type Capability,
  type DemoId,
  type Draft,
  type HostLang,
  type PropSpec,
  type Tone,
  type Widget,
  type WidgetKind,
} from "./spec";

const readRecord = (value: unknown): Readonly<Record<string, unknown>> | null => {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    return null;
  }
  return value as Readonly<Record<string, unknown>>;
};

const readString = (value: unknown): string | null => {
  if (typeof value !== "string") {
    return null;
  }
  return value;
};

const readInteger = (value: unknown): number | null => {
  if (typeof value !== "number" || !Number.isInteger(value)) {
    return null;
  }
  return value;
};

const readEnum = <T extends string>(value: unknown, values: readonly T[]): T | null => {
  if (typeof value !== "string") {
    return null;
  }
  return values.find((item) => item === value) ?? null;
};

const readStringList = (value: unknown): readonly string[] | null => {
  if (!Array.isArray(value) || !value.every((item) => typeof item === "string")) {
    return null;
  }
  return value.filter((item): item is string => typeof item === "string");
};

const readEnumList = <T extends string>(value: unknown, values: readonly T[]): readonly T[] | null => {
  const items = readStringList(value);
  if (items === null) {
    return null;
  }
  const mapped = items.map((item) => readEnum(item, values));
  if (mapped.some((item) => item === null)) {
    return null;
  }
  return mapped.filter((item): item is T => item !== null);
};

const exactKeys = (props: Readonly<Record<string, unknown>>, spec: readonly PropSpec[]): boolean => {
  const names = spec.map((item) => item.name);
  const keys = Object.keys(props);
  if (keys.length !== names.length) {
    return false;
  }
  return names.every((name) => keys.includes(name));
};

const readRow = (value: unknown): AdapterRow | null => {
  const record = readRecord(value);
  if (record === null) {
    return null;
  }
  const keys = Object.keys(record);
  if (keys.length !== ADAPTER_ROW_FIELDS.length) {
    return null;
  }
  if (!ADAPTER_ROW_FIELDS.every((field) => keys.includes(field))) {
    return null;
  }
  const lang = readEnum<HostLang>(record.lang, HOST_LANGS);
  const status = readEnum<AdapterStatus>(record.status, ADAPTER_STATUSES);
  const platform = readString(record.platform);
  const command = readString(record.command);
  if (lang === null || status === null || platform === null || command === null) {
    return null;
  }
  return { lang, status, platform, command };
};

const readRows = (value: unknown): readonly AdapterRow[] | null => {
  if (!Array.isArray(value)) {
    return null;
  }
  const rows = value.map(readRow);
  if (rows.some((row) => row === null)) {
    return null;
  }
  return rows.filter((row): row is AdapterRow => row !== null);
};

const shapeCallout = (id: string, props: Readonly<Record<string, unknown>>): Widget | null => {
  if (!exactKeys(props, CATALOG.Callout)) {
    return null;
  }
  const tone = readEnum<Tone>(props.tone, TONES);
  const title = readString(props.title);
  const body = readString(props.body);
  const cites = readStringList(props.cites);
  if (tone === null || title === null || body === null || cites === null) {
    return null;
  }
  return { kind: "Callout", id, tone, title, body, cites };
};

const shapeSpec = (id: string, props: Readonly<Record<string, unknown>>): Widget | null => {
  if (!exactKeys(props, CATALOG.SpecReference)) {
    return null;
  }
  const file = readString(props.file);
  const section = readString(props.section);
  const quote = readString(props.quote);
  if (file === null || section === null || quote === null) {
    return null;
  }
  return { kind: "SpecReference", id, file, section, quote };
};

const shapeWasm = (id: string, props: Readonly<Record<string, unknown>>): Widget | null => {
  if (!exactKeys(props, CATALOG.WasmDemo)) {
    return null;
  }
  const demo = readEnum<DemoId>(props.demo, DEMO_IDS);
  const command = readString(props.command);
  const expect = readString(props.expect);
  if (demo === null || command === null || expect === null) {
    return null;
  }
  return { kind: "WasmDemo", id, demo, command, expect };
};

const shapeBag = (id: string, props: Readonly<Record<string, unknown>>): Widget | null => {
  if (!exactKeys(props, CATALOG.CapabilityBagInspector)) {
    return null;
  }
  const demo = readEnum<DemoId>(props.demo, DEMO_IDS);
  const abiMajor = readInteger(props.abiMajor);
  const abiMinor = readInteger(props.abiMinor);
  const capabilities = readEnumList<Capability>(props.capabilities, CAPABILITIES);
  if (demo === null || abiMajor === null || abiMinor === null || capabilities === null) {
    return null;
  }
  return { kind: "CapabilityBagInspector", id, demo, abiMajor, abiMinor, capabilities };
};

const shapeDiagnostic = (id: string, props: Readonly<Record<string, unknown>>): Widget | null => {
  if (!exactKeys(props, CATALOG.DiagnosticExplainer)) {
    return null;
  }
  const code = readString(props.code);
  const summary = readString(props.summary);
  const bad = readString(props.bad);
  const fixed = readString(props.fixed);
  const source = readString(props.source);
  if (code === null || summary === null || bad === null || fixed === null || source === null) {
    return null;
  }
  return { kind: "DiagnosticExplainer", id, code, summary, bad, fixed, source };
};

const shapeRows = (id: string, props: Readonly<Record<string, unknown>>): Widget | null => {
  if (!exactKeys(props, CATALOG.AdapterRecipeDiff)) {
    return null;
  }
  const rows = readRows(props.rows);
  if (rows === null) {
    return null;
  }
  return { kind: "AdapterRecipeDiff", id, rows };
};

const BUILDERS: Readonly<Record<WidgetKind, (id: string, props: Readonly<Record<string, unknown>>) => Widget | null>> = {
  Callout: shapeCallout,
  SpecReference: shapeSpec,
  WasmDemo: shapeWasm,
  CapabilityBagInspector: shapeBag,
  DiagnosticExplainer: shapeDiagnostic,
  AdapterRecipeDiff: shapeRows,
};

export const parseShape = (draft: Draft): Widget | null => {
  if (draft.id.length === 0 || !isWidgetKind(draft.kind)) {
    return null;
  }
  return BUILDERS[draft.kind](draft.id, draft.props);
};
