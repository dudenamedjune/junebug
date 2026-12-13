import { CATALOG, isWidgetKind, ROOT_KIND, type Draft } from "../../catalog/spec";

// OpenUI Lang literals (spec/language.md §1.3, §1.5): JSON-escaped strings, [..] lists, {key: value} objects.
const literal = (value: unknown): string => {
  if (Array.isArray(value)) {
    return `[${value.map(literal).join(", ")}]`;
  }
  if (typeof value === "object" && value !== null) {
    return `{${Object.entries(value).map(([key, item]) => `${key}: ${literal(item)}`).join(", ")}}`;
  }
  return JSON.stringify(value);
};

// Known widgets use catalog prop order. A seeded unknown widget keeps its own key order.
const args = (draft: Draft): readonly unknown[] =>
  isWidgetKind(draft.kind) ? CATALOG[draft.kind].map((prop) => draft.props[prop.name]) : Object.values(draft.props);

export const encodeRoot = (ids: readonly string[]): string => `root = ${ROOT_KIND}([${ids.join(", ")}])`;

export const encodeStatement = (draft: Draft): string => `${draft.id} = ${draft.kind}(${args(draft).map(literal).join(", ")})`;

export const encodeOpenui = (drafts: readonly Draft[]): string =>
  [encodeRoot(drafts.map((draft) => draft.id)), ...drafts.map(encodeStatement)].join("\n") + "\n";
