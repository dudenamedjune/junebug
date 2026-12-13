// The closed widget catalog as an OpenUI Lang library JSON Schema (spec/prompt.md §2).
import type { LibraryJSONSchema } from "@openuidev/lang-core";
import { ADAPTER_STATUSES, CATALOG, HOST_LANGS, ROOT_KIND, WIDGET_KINDS, type PropSpec } from "../../catalog/spec";

type JsonSchema = Readonly<Record<string, unknown>>;

const PROP_SCHEMAS: { readonly [T in PropSpec["type"]]: (prop: PropSpec) => JsonSchema } = {
  string: () => ({ type: "string" }),
  integer: () => ({ type: "integer" }),
  enum: (prop) => ({ type: "string", enum: "values" in prop ? prop.values : [] }),
  "string-list": () => ({ type: "array", items: { type: "string" } }),
  "enum-list": (prop) => ({ type: "array", items: { type: "string", enum: "values" in prop ? prop.values : [] } }),
  "adapter-rows": () => ({
    type: "array",
    items: {
      type: "object",
      properties: {
        lang: { type: "string", enum: HOST_LANGS },
        status: { type: "string", enum: ADAPTER_STATUSES },
        platform: { type: "string" },
        command: { type: "string" },
      },
      required: ["lang", "status", "platform", "command"],
    },
  }),
};

const widgetDef = (props: readonly PropSpec[]): JsonSchema => ({
  type: "object",
  properties: Object.fromEntries(props.map((prop) => [prop.name, PROP_SCHEMAS[prop.type](prop)])),
  required: props.map((prop) => prop.name),
});

const defs = {
  [ROOT_KIND]: {
    type: "object",
    properties: { children: { type: "array", items: { anyOf: WIDGET_KINDS.map((kind) => ({ $ref: `#/$defs/${kind}` })) } } },
    required: ["children"],
  },
  ...Object.fromEntries(WIDGET_KINDS.map((kind) => [kind, widgetDef(CATALOG[kind])])),
};

export const OPENUI_LIBRARY = {
  $defs: defs,
  properties: Object.fromEntries(Object.keys(defs).map((name) => [name, { $ref: `#/$defs/${name}` }])),
} as unknown as LibraryJSONSchema;
