import "./zod-csp";
import { createLibrary, createStreamingParser, defineComponent, isElementNode } from "@openuidev/lang-core";
import type { ElementNode, LibraryJSONSchema, ParseResult } from "@openuidev/lang-core";
import { config, z } from "zod";

// Zod's JIT compiler uses eval, which the site CSP rejects.
config({ jitless: true });
import { parseShape } from "./shape";
import {
  ADAPTER_STATUSES,
  CAPABILITIES,
  DEMO_IDS,
  HOST_LANGS,
  ROOT_KIND,
  TONES,
  type Draft,
  type Widget,
} from "./spec";

const marker = "docs";

const rowSchema = z.object({
  lang: z.enum(HOST_LANGS),
  status: z.enum(ADAPTER_STATUSES),
  platform: z.string(),
  command: z.string(),
});

const Callout = defineComponent({
  name: "Callout",
  description: "A status, caveat, or refusal.",
  component: marker,
  props: z.object({
    tone: z.enum(TONES),
    title: z.string(),
    body: z.string(),
    cites: z.array(z.string()),
  }),
});

const SpecReference = defineComponent({
  name: "SpecReference",
  description: "A citation into the language record.",
  component: marker,
  props: z.object({
    file: z.string(),
    section: z.string(),
    quote: z.string(),
  }),
});

const WasmDemo = defineComponent({
  name: "WasmDemo",
  description: "A precompiled browser module and the command that produced it.",
  component: marker,
  props: z.object({
    demo: z.enum(DEMO_IDS),
    command: z.string(),
    expect: z.string(),
  }),
});

const CapabilityBagInspector = defineComponent({
  name: "CapabilityBagInspector",
  description: "The host capability bag for one demo.",
  component: marker,
  props: z.object({
    demo: z.enum(DEMO_IDS),
    abiMajor: z.number().int(),
    abiMinor: z.number().int(),
    capabilities: z.array(z.enum(CAPABILITIES)),
  }),
});

const DiagnosticExplainer = defineComponent({
  name: "DiagnosticExplainer",
  description: "A diagnostic code with the bad text and a fixed text.",
  component: marker,
  props: z.object({
    code: z.string(),
    summary: z.string(),
    bad: z.string(),
    fixed: z.string(),
    source: z.string(),
  }),
});

const AdapterRecipeDiff = defineComponent({
  name: "AdapterRecipeDiff",
  description: "Host adapter commands side by side.",
  component: marker,
  props: z.object({
    rows: z.array(rowSchema),
  }),
});

const Doc = defineComponent({
  name: ROOT_KIND,
  description: "The root of a docs article.",
  component: marker,
  props: z.object({
    children: z.array(
      z.union([
        Callout.ref,
        SpecReference.ref,
        WasmDemo.ref,
        CapabilityBagInspector.ref,
        DiagnosticExplainer.ref,
        AdapterRecipeDiff.ref,
      ]),
    ),
  }),
});

const library = createLibrary({
  components: [Doc, Callout, SpecReference, WasmDemo, CapabilityBagInspector, DiagnosticExplainer, AdapterRecipeDiff],
  root: ROOT_KIND,
  id: "junebug-docs",
});

export const OPENUI_LIBRARY: LibraryJSONSchema = library.toJSONSchema();

export type ProgramParse =
  | { readonly ok: true; readonly widgets: readonly Widget[] }
  | { readonly ok: false; readonly reason: "invalid-statement" };

const invalid = (): ProgramParse => ({ ok: false, reason: "invalid-statement" });

const draftFromElement = (node: ElementNode): Draft => ({
  id: node.statementId ?? node.componentId ?? "",
  kind: node.typeName,
  props: node.props,
});

const widgetsFromDrafts = (nodes: readonly ElementNode[]): ProgramParse => {
  const widgets = nodes.map((node) => parseShape(draftFromElement(node)));
  if (widgets.some((widget) => widget === null)) {
    return invalid();
  }
  return { ok: true, widgets: widgets.filter((widget): widget is Widget => widget !== null) };
};

const childNodes = (root: ElementNode, complete: boolean): readonly ElementNode[] | null => {
  const children = root.props.children;
  if (!Array.isArray(children)) {
    return null;
  }
  if (complete && children.some((child) => !isElementNode(child))) {
    return null;
  }
  const nodes = children.filter(isElementNode);
  if (complete && nodes.some((node) => node.partial)) {
    return null;
  }
  if (complete) {
    return nodes;
  }
  return nodes.filter((node) => !node.partial);
};

const fromResult = (result: ParseResult, complete: boolean): ProgramParse => {
  if (result.meta.errors.length > 0) {
    return invalid();
  }
  if (complete && (result.meta.unresolved.length > 0 || result.meta.incomplete || result.root === null)) {
    return invalid();
  }
  if (result.root === null) {
    return { ok: true, widgets: [] };
  }
  if (result.root.typeName !== ROOT_KIND) {
    return invalid();
  }
  const nodes = childNodes(result.root, complete);
  if (nodes === null) {
    return invalid();
  }
  return widgetsFromDrafts(nodes);
};

export const parseDocsProgram = (source: string, complete: boolean): ProgramParse => {
  const parser = createStreamingParser(OPENUI_LIBRARY, ROOT_KIND);
  return fromResult(parser.set(source, complete), complete);
};

export const feedProgram = (chunks: readonly string[]): ProgramParse => {
  const parser = createStreamingParser(OPENUI_LIBRARY, ROOT_KIND);
  const deliver = (chunk: string, complete: boolean): ParseResult => parser["push"](chunk, complete);
  const [first, ...rest] = chunks;
  if (first === undefined) {
    return { ok: true, widgets: [] };
  }
  const started = deliver(first, rest.length === 0);
  const final = rest.reduce((prior, chunk, index) => {
    void prior;
    return deliver(chunk, index === rest.length - 1);
  }, started);
  return fromResult(final, true);
};
