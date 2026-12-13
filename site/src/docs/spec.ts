// The closed widget catalog. One source for the A2UI catalog, the OpenUI library, and the validator.

export const WIDGET_KINDS = [
  "Callout",
  "SpecReference",
  "WasmDemo",
  "CapabilityBagInspector",
  "DiagnosticExplainer",
  "AdapterRecipeDiff",
] as const;
export type WidgetKind = (typeof WIDGET_KINDS)[number];

export const ROOT_KIND = "Doc";

export const DEMO_IDS = ["01-hello", "06-words", "05-counter", "pq-browser"] as const;
export type DemoId = (typeof DEMO_IDS)[number];

export const CAPABILITIES = ["log.print", "log.panic", "random", "store.snapshot"] as const;
export type Capability = (typeof CAPABILITIES)[number];

export const HOST_LANGS = ["ts", "c", "py", "swift", "kt"] as const;
export type HostLang = (typeof HOST_LANGS)[number];

export const ADAPTER_STATUSES = ["verified", "emitted-only"] as const;
export type AdapterStatus = (typeof ADAPTER_STATUSES)[number];

export const TONES = ["info", "caveat", "refusal"] as const;
export type Tone = (typeof TONES)[number];

export type PropSpec =
  | { readonly name: string; readonly type: "string" }
  | { readonly name: string; readonly type: "integer" }
  | { readonly name: string; readonly type: "enum"; readonly values: readonly string[] }
  | { readonly name: string; readonly type: "string-list" }
  | { readonly name: string; readonly type: "enum-list"; readonly values: readonly string[] }
  | { readonly name: string; readonly type: "adapter-rows" };

export const ADAPTER_ROW_FIELDS = ["lang", "status", "platform", "command"] as const;

// Prop order is the OpenUI positional argument order.
export const CATALOG: { readonly [K in WidgetKind]: readonly PropSpec[] } = {
  Callout: [
    { name: "tone", type: "enum", values: TONES },
    { name: "title", type: "string" },
    { name: "body", type: "string" },
    { name: "cites", type: "string-list" },
  ],
  SpecReference: [
    { name: "file", type: "string" },
    { name: "section", type: "string" },
    { name: "quote", type: "string" },
  ],
  WasmDemo: [
    { name: "demo", type: "enum", values: DEMO_IDS },
    { name: "command", type: "string" },
    { name: "expect", type: "string" },
  ],
  CapabilityBagInspector: [
    { name: "demo", type: "enum", values: DEMO_IDS },
    { name: "abiMajor", type: "integer" },
    { name: "abiMinor", type: "integer" },
    { name: "capabilities", type: "enum-list", values: CAPABILITIES },
  ],
  DiagnosticExplainer: [
    { name: "code", type: "string" },
    { name: "summary", type: "string" },
    { name: "bad", type: "string" },
    { name: "fixed", type: "string" },
    { name: "source", type: "string" },
  ],
  AdapterRecipeDiff: [{ name: "rows", type: "adapter-rows" }],
};

export type AdapterRow = {
  readonly lang: HostLang;
  readonly status: AdapterStatus;
  readonly platform: string;
  readonly command: string;
};

type Base<K extends WidgetKind> = { readonly kind: K; readonly id: string };

export type Callout = Base<"Callout"> & {
  readonly tone: Tone;
  readonly title: string;
  readonly body: string;
  readonly cites: readonly string[];
};
export type SpecReference = Base<"SpecReference"> & {
  readonly file: string;
  readonly section: string;
  readonly quote: string;
};
export type WasmDemo = Base<"WasmDemo"> & {
  readonly demo: DemoId;
  readonly command: string;
  readonly expect: string;
};
export type CapabilityBagInspector = Base<"CapabilityBagInspector"> & {
  readonly demo: DemoId;
  readonly abiMajor: number;
  readonly abiMinor: number;
  readonly capabilities: readonly Capability[];
};
export type DiagnosticExplainer = Base<"DiagnosticExplainer"> & {
  readonly code: string;
  readonly summary: string;
  readonly bad: string;
  readonly fixed: string;
  readonly source: string;
};
export type AdapterRecipeDiff = Base<"AdapterRecipeDiff"> & {
  readonly rows: readonly AdapterRow[];
};

export type Widget =
  | Callout
  | SpecReference
  | WasmDemo
  | CapabilityBagInspector
  | DiagnosticExplainer
  | AdapterRecipeDiff;

// What a protocol adapter hands the validator: untrusted until validated.
export type Draft = {
  readonly id: string;
  readonly kind: string;
  readonly props: Readonly<Record<string, unknown>>;
};

export const isWidgetKind = (kind: string): kind is WidgetKind =>
  (WIDGET_KINDS as readonly string[]).includes(kind);
