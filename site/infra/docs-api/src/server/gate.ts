// Statement gate. Model text goes in. Only canonical, validated statements come out.
// A statement leaves the gate when it is newline-terminated, parsed by the official OpenUI parser,
// and accepted by the deterministic grounding validator. Nothing else is ever relayed.
import { isWidgetKind, ROOT_KIND, type Draft, type Widget, type WidgetKind } from "../catalog/spec";
import { validateDraft, type Rejection } from "../grounding/validator";
import { cell } from "../host/cell";
import { openuiAdapter } from "../protocols/openui/adapter";
import { encodeRoot, encodeStatement } from "../protocols/openui/encode";
import type { ProtocolStream, Snapshot } from "../protocols/types";
import type { RetryCause } from "./contract";

export type GateRules = { readonly enabled: ReadonlySet<WidgetKind>; readonly maxWidgets: number };
export type GateStop = { readonly cause: RetryCause; readonly widgetId: string | null; readonly rejections: readonly Rejection[] };
export type GateStep = { readonly emit: readonly string[]; readonly stop: GateStop | null; readonly complete: boolean };
export type Gate = { readonly push: (chunk: string) => GateStep; readonly end: () => GateStep };

type State = {
  readonly pending: string;
  readonly head: string | null;
  readonly planned: readonly string[] | null;
  readonly cleared: readonly string[];
  readonly stop: GateStop | null;
};

type Input = { readonly kind: "chunk"; readonly text: string } | { readonly kind: "end" };
type Advance = { readonly state: State; readonly step: GateStep };
type Judged = { readonly widgets: readonly Widget[]; readonly stop: GateStop | null };

const START: State = { pending: "", head: null, planned: null, cleared: [], stop: null };

const ID = "[a-z][a-z0-9_]{0,15}";
const ROOT_LINE = new RegExp(`^root\\s*=\\s*${ROOT_KIND}\\(\\[\\s*(${ID}(?:\\s*,\\s*${ID})*)\\s*\\]\\)$`);

const stopped = (cause: RetryCause, widgetId: string | null = null, rejections: readonly Rejection[] = []): GateStop => ({ cause, widgetId, rejections });

// The plan is the root statement: distinct ids, at most maxWidgets.
const parseRoot = (line: string, rules: GateRules): readonly string[] | null => {
  const ids = ROOT_LINE.exec(line.trim())?.[1]?.split(",").map((id) => id.trim()) ?? [];
  const distinct = new Set(ids).size === ids.length;
  return ids.length > 0 && ids.length <= rules.maxWidgets && distinct ? ids : null;
};

const toDraft = (widget: Widget): Draft => {
  const { id, kind, ...props } = widget;
  return { id, kind, props };
};

// Problems that are about the plan, not about the claims.
const planProblem = (draft: Draft, planned: readonly string[], rules: GateRules): GateStop | null => {
  if (!planned.includes(draft.id)) {
    return stopped("root-invalid", draft.id);
  }
  if (isWidgetKind(draft.kind) && !rules.enabled.has(draft.kind)) {
    return stopped("unknown-widget", draft.id, [{ code: "unknown-widget", widgetId: draft.id, detail: `${draft.kind} is not enabled` }]);
  }
  return null;
};

const claimProblem = (draft: Draft): { readonly widget: Widget | null; readonly stop: GateStop | null } => {
  const verdict = validateDraft(draft);
  return verdict.ok
    ? { widget: verdict.widget, stop: null }
    : { widget: null, stop: stopped(verdict.rejections[0]?.code ?? "bad-shape", draft.id, verdict.rejections) };
};

const judgeOne = (judged: Judged, draft: Draft, planned: readonly string[], rules: GateRules): Judged => {
  if (judged.stop !== null) {
    return judged;
  }
  const plan = planProblem(draft, planned, rules);
  const claim = plan === null ? claimProblem(draft) : { widget: null, stop: plan };
  return claim.widget === null ? { widgets: judged.widgets, stop: claim.stop } : { widgets: [...judged.widgets, claim.widget], stop: null };
};

const judge = (drafts: readonly Draft[], planned: readonly string[], rules: GateRules): Judged =>
  drafts.reduce((judged, draft) => judgeOne(judged, draft, planned, rules), { widgets: [], stop: null } as Judged);

const firstLine = (text: string): string => (text.includes("\n") ? text.slice(0, text.indexOf("\n")) : text);

const idle = (state: State, emit: readonly string[] = []): Advance => ({ state, step: { emit, stop: state.stop, complete: false } });
const halt = (state: State, stop: GateStop, emit: readonly string[] = []): Advance => idle({ ...state, stop }, emit);

const withPlan = (state: State, planned: readonly string[], rules: GateRules, snapshot: Snapshot, ended: boolean, rootEmit: readonly string[]): Advance => {
  const drafts = snapshot.drafts.filter((draft) => !state.cleared.includes(draft.id));
  const judged = judge(drafts, planned, rules);
  const emit = [...rootEmit, ...judged.widgets.map((widget) => encodeStatement(toDraft(widget)))];
  const cleared = [...state.cleared, ...judged.widgets.map((widget) => widget.id)];
  const next: State = { ...state, planned, cleared };
  const complete = ended && snapshot.complete && cleared.length === planned.length;
  const stop = judged.stop ?? (ended && !complete ? stopped("incomplete") : null);
  return stop === null ? { state: next, step: { emit, stop: null, complete } } : halt(next, stop, emit);
};

const advance = (state: State, rules: GateRules, stream: ProtocolStream, input: Input): Advance => {
  if (state.stop !== null) {
    return idle(state);
  }
  const ended = input.kind === "end";
  const buffered = state.pending + (input.kind === "chunk" ? input.text : "");
  const cut = ended ? buffered.length : buffered.lastIndexOf("\n") + 1;
  const feed = buffered.slice(0, cut);
  const head = state.head ?? (feed.length > 0 ? firstLine(feed) : null);
  const base: State = { ...state, pending: buffered.slice(cut), head };
  if (head === null) {
    return ended ? halt(base, stopped("incomplete")) : idle(base);
  }
  const planned = base.planned ?? parseRoot(head, rules);
  if (planned === null) {
    return halt(base, stopped("root-invalid"));
  }
  const rootEmit = base.planned === null ? [encodeRoot(planned)] : [];
  const snapshot = ended ? (stream.push(feed), stream.end()) : stream.push(feed);
  if (snapshot.errors.length > 0) {
    return halt(base, stopped("protocol"), rootEmit);
  }
  return withPlan(base, planned, rules, snapshot, ended, rootEmit);
};

export const openGate = (rules: GateRules): Gate => {
  const stream = openuiAdapter.open();
  const state = cell<State>(START);
  const run = (input: Input): GateStep => {
    const next = advance(state.read(), rules, stream, input);
    state.put(next.state);
    return next.step;
  };
  return { push: (text) => run({ kind: "chunk", text }), end: () => run({ kind: "end" }) };
};
