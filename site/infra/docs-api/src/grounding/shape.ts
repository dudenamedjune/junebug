import {
  ADAPTER_ROW_FIELDS,
  ADAPTER_STATUSES,
  CATALOG,
  HOST_LANGS,
  isWidgetKind,
  type Draft,
  type PropSpec,
  type Widget,
} from "../catalog/spec";
import type { Rejection } from "./types";

const isString = (value: unknown): value is string => typeof value === "string";
const isRecord = (value: unknown): value is Readonly<Record<string, unknown>> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

const oneOf = (values: readonly string[], value: unknown): boolean => isString(value) && values.includes(value);

const rowProblem = (row: unknown): string | null => {
  const keys = isRecord(row) ? Object.keys(row).sort().join(",") : "";
  const wanted = [...ADAPTER_ROW_FIELDS].sort().join(",");
  const fieldsOk =
    isRecord(row) &&
    keys === wanted &&
    oneOf(HOST_LANGS, row.lang) &&
    oneOf(ADAPTER_STATUSES, row.status) &&
    isString(row.platform) &&
    isString(row.command);
  return fieldsOk ? null : "adapter row needs exactly lang, status, platform, command with catalog values";
};

const PROP_CHECKS: { readonly [T in PropSpec["type"]]: (spec: PropSpec, value: unknown) => string | null } = {
  string: (_spec, value) => (isString(value) ? null : "expected text"),
  integer: (_spec, value) => (Number.isInteger(value) ? null : "expected an integer"),
  enum: (spec, value) => ("values" in spec && oneOf(spec.values, value) ? null : "value is not in the catalog enum"),
  "string-list": (_spec, value) => (Array.isArray(value) && value.every(isString) ? null : "expected a list of text"),
  "enum-list": (spec, value) =>
    "values" in spec && Array.isArray(value) && value.every((item) => oneOf(spec.values, item))
      ? null
      : "list has a value outside the catalog enum",
  "adapter-rows": (_spec, value) =>
    Array.isArray(value) && value.length > 0
      ? (value.map(rowProblem).find((problem) => problem !== null) ?? null)
      : "expected at least one adapter row",
};

export type ShapeResult = { readonly ok: true; readonly widget: Widget } | { readonly ok: false; readonly rejections: readonly Rejection[] };

const reject = (draft: Draft, code: Rejection["code"], detail: string): Rejection => ({ code, widgetId: draft.id, detail });

export const parseShape = (draft: Draft): ShapeResult => {
  if (!isWidgetKind(draft.kind)) {
    return { ok: false, rejections: [reject(draft, "unknown-widget", `${draft.kind} is not in the closed catalog`)] };
  }
  const specs = CATALOG[draft.kind];
  const known = new Set(specs.map((spec) => spec.name));
  const extra = Object.keys(draft.props)
    .filter((name) => !known.has(name))
    .map((name) => reject(draft, "bad-shape", `${draft.kind} has no prop ${name}`));
  const wrong = specs.flatMap((spec) => {
    const problem = PROP_CHECKS[spec.type](spec, draft.props[spec.name]);
    return problem === null ? [] : [reject(draft, "bad-shape", `${draft.kind}.${spec.name}: ${problem}`)];
  });
  const rejections = [...extra, ...wrong];
  if (rejections.length > 0) {
    return { ok: false, rejections };
  }
  // Every prop was checked against CATALOG above; this is the parse boundary.
  return { ok: true, widget: { kind: draft.kind, id: draft.id, ...draft.props } as Widget };
};
