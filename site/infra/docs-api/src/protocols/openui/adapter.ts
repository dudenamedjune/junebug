// OpenUI Lang stream -> drafts, through the official @openuidev/lang-core streaming parser.
import { createStreamingParser, type ElementNode, type ParseResult } from "@openuidev/lang-core";
import { ROOT_KIND, type Draft } from "../../catalog/spec";
import { cell } from "../../host/cell";
import type { ProtocolAdapter, ProtocolError, ProtocolStream, Snapshot } from "../types";
import { OPENUI_LIBRARY } from "./library";

const isElement = (value: unknown): value is ElementNode =>
  typeof value === "object" && value !== null && (value as { type?: unknown }).type === "element";

const toDraft = (node: ElementNode): Draft => ({
  id: String(node.statementId ?? node.componentId ?? ""),
  kind: node.typeName,
  props: { ...node.props },
});

// spec/language.md §4 and §8.3: the in-flight statement is provisional, and errors are final at stream end.
// lang-core 1.3.0 reports missing-required for the implicitly closed tail, so the tail's errors wait.
const pendingStatement = (text: string): string | null => {
  const tail = text.slice(text.lastIndexOf("\n") + 1);
  return /^\s*([$\w]+)\s*=/.exec(tail)?.[1] ?? null;
};

const toSnapshot = (result: ParseResult, ended: boolean, pending: string | null): Snapshot => {
  const children: readonly unknown[] = Array.isArray(result.root?.props.children) ? result.root.props.children : [];
  const drafts = children.filter(isElement).filter((node) => !node.partial).map(toDraft);
  const errors: readonly ProtocolError[] = result.meta.errors
    .filter((error) => ended || pending === null || error.statementId !== pending)
    .map((error) => ({
    layer: "protocol",
    code: String(error.code),
    detail: String(error.message),
  }));
  const complete =
    ended && result.root !== null && !result.meta.incomplete && result.meta.unresolved.length === 0 && drafts.length === children.length;
  return { drafts, errors, complete };
};

const openOpenui = (): ProtocolStream => {
  const parser = createStreamingParser(OPENUI_LIBRARY, ROOT_KIND);
  const text = cell("");
  const push = (chunk: string): Snapshot => {
    const all = text.put(text.read() + chunk);
    return toSnapshot(parser.set(all, false), false, pendingStatement(all));
  };
  const end = (): Snapshot => toSnapshot(parser.set(text.read(), true), true, null);
  return { push, end };
};

export const openuiAdapter: ProtocolAdapter = { name: "openui", open: openOpenui };
