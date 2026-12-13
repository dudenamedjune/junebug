import { cell, type Cell } from "../host/cell";
import { bestEntry } from "./fallback";
import { FALLBACK_ENTRIES, fallbackById } from "./facts";
import { requestKey, type DocsRequest } from "./intent-url";
import { parseDocsProgram } from "./openui";
import type { Widget } from "./spec";
import {
  parseEvent,
  splitNdjson,
  WireError,
  type ClientFallbackReason,
  type FallbackReason,
  type GroundingStreamEvent,
} from "./wire";

export type { ClientFallbackReason } from "./wire";

export const FIRST_WIDGET_TIMEOUT_MS = 8_000;
export const TOTAL_TIMEOUT_MS = 25_000;

export type SessionSnapshot = {
  readonly key: string;
  readonly phase: "idle" | "streaming" | "ready" | "fallback";
  readonly attempt: 1 | 2;
  readonly live: string;
  readonly widgets: readonly Widget[];
  readonly showPicker: boolean;
  readonly reason: ClientFallbackReason | null;
};

export type SessionDeps = {
  readonly fetch: typeof fetch;
  readonly signal: AbortSignal;
  readonly timeouts: { readonly firstWidget: number; readonly total: number };
  readonly tick: () => Promise<void>;
};

type Machine = {
  readonly phase: "stream" | "ready" | "fallback";
  readonly attempt: 1 | 2;
  readonly statements: readonly string[];
  readonly widgets: readonly Widget[];
  readonly live: string;
  readonly showPicker: boolean;
  readonly reason: ClientFallbackReason | null;
  readonly query: string;
};

type Deadline = { readonly cancel: () => void; readonly restart: () => void };

const CHECKING = "Checking the answer against the Junebug repo...";
const AGAIN = "Checking again. The first draft did not pass the repo check.";
const READY = "Answer ready. Checked against the Junebug repo.";
const LIMIT = "Rate limit reached. Showing the offline answer.";
const OFFLINE = "Could not reach the live checker. Showing the offline answer.";

const liveFor = (reason: ClientFallbackReason): string => {
  if (reason === "rate-limited") {
    return LIMIT;
  }
  return OFFLINE;
};

const snapshotFrom = (machine: Machine): SessionSnapshot => ({
  key: `query:${machine.query}`,
  phase: machine.phase === "stream" ? "streaming" : machine.phase,
  attempt: machine.attempt,
  live: machine.live,
  widgets: machine.widgets,
  showPicker: machine.showPicker,
  reason: machine.reason,
});

const fallbackMachine = (query: string, reason: ClientFallbackReason, attempt: 1 | 2 = 1): Machine => {
  const entry = bestEntry(query, FALLBACK_ENTRIES);
  const parsed = entry === null ? null : parseDocsProgram(entry.statements.join("\n"), true);
  const entryWidgets = parsed !== null && parsed.ok ? parsed.widgets : [];
  return {
    phase: "fallback",
    attempt,
    statements: [],
    widgets: entryWidgets,
    live: liveFor(reason),
    showPicker: entryWidgets.length === 0,
    reason,
    query,
  };
};

const previewNone = (): SessionSnapshot => ({
  key: "none",
  phase: "idle",
  attempt: 1,
  live: "",
  widgets: [],
  showPicker: true,
  reason: null,
});

const previewIntent = (id: string): SessionSnapshot => {
  const entry = fallbackById(id);
  if (entry === null) {
    return previewNone();
  }
  const parsed = parseDocsProgram(entry.statements.join("\n"), true);
  if (!parsed.ok) {
    return {
      key: `intent:${id}`,
      phase: "fallback",
      attempt: 1,
      live: OFFLINE,
      widgets: [],
      showPicker: true,
      reason: "invalid-statement",
    };
  }
  return {
    key: `intent:${id}`,
    phase: "ready",
    attempt: 1,
    live: READY,
    widgets: parsed.widgets,
    showPicker: false,
    reason: null,
  };
};

export const previewSession = (request: DocsRequest): SessionSnapshot => {
  if (request.kind === "intent") {
    return previewIntent(request.id);
  }
  if (request.kind === "query") {
    return {
      key: requestKey(request),
      phase: "streaming",
      attempt: 1,
      live: CHECKING,
      widgets: [],
      showPicker: false,
      reason: null,
    };
  }
  return previewNone();
};

const streamingMachine = (query: string): Machine => ({
  phase: "stream",
  attempt: 1,
  statements: [],
  widgets: [],
  live: CHECKING,
  showPicker: false,
  reason: null,
  query,
});

const applyAttempt = (
  state: Machine,
  event: Extract<GroundingStreamEvent, { type: "attempt" }>,
  saw: Cell<boolean>,
  first: Deadline,
): Machine => {
  if (event.attempt === 1) {
    return { ...state, attempt: 1, live: CHECKING };
  }
  saw.put(false);
  first.restart();
  return {
    ...state,
    attempt: 2,
    statements: [],
    widgets: [],
    live: AGAIN,
  };
};

const applyStatement = (
  state: Machine,
  event: Extract<GroundingStreamEvent, { type: "statement" }>,
  saw: Cell<boolean>,
  first: Deadline,
): Machine => {
  const statements = [...state.statements, event.text];
  const parsed = parseDocsProgram(statements.join("\n"), false);
  if (!parsed.ok) {
    return fallbackMachine(state.query, "invalid-statement", state.attempt);
  }
  if (parsed.widgets.length > 0) {
    saw.put(true);
    first.cancel();
  }
  return { ...state, statements, widgets: parsed.widgets };
};

const applyDone = (state: Machine): Machine => {
  const parsed = parseDocsProgram(state.statements.join("\n"), true);
  if (!parsed.ok) {
    return fallbackMachine(state.query, "invalid-statement", state.attempt);
  }
  return {
    ...state,
    phase: "ready",
    widgets: parsed.widgets,
    live: READY,
    showPicker: false,
    reason: null,
  };
};

const applyEvent = (state: Machine, event: GroundingStreamEvent, saw: Cell<boolean>, first: Deadline): Machine => {
  if (event.type === "attempt") {
    return applyAttempt(state, event, saw, first);
  }
  if (event.type === "statement") {
    return applyStatement(state, event, saw, first);
  }
  if (event.type === "fallback") {
    return fallbackMachine(state.query, event.reason, state.attempt);
  }
  return applyDone(state);
};

const applyRaw = (state: Machine, line: string, saw: Cell<boolean>, first: Deadline): Machine => {
  try {
    return applyEvent(state, parseEvent(line), saw, first);
  } catch (error) {
    if (error instanceof WireError) {
      return fallbackMachine(state.query, "interrupted", state.attempt);
    }
    throw error;
  }
};

type Loop = {
  readonly query: string;
  readonly publish: (snap: SessionSnapshot) => void;
  readonly tick: () => Promise<void>;
  readonly saw: Cell<boolean>;
  readonly first: Deadline;
};

const applyLines = async (lines: readonly string[], state: Machine, loop: Loop): Promise<Machine> => {
  if (lines.length === 0 || state.phase !== "stream") {
    return state;
  }
  const [head, ...tail] = lines;
  if (head === undefined) {
    return state;
  }
  const next = applyRaw(state, head, loop.saw, loop.first);
  loop.publish(snapshotFrom(next));
  await loop.tick();
  return applyLines(tail, next, loop);
};

const abortError = (): DOMException => new DOMException("The operation was aborted.", "AbortError");

const readChunk = (
  reader: ReadableStreamDefaultReader<Uint8Array>,
  signal: AbortSignal,
): Promise<ReadableStreamReadResult<Uint8Array>> =>
  new Promise((resolve, reject) => {
    if (signal.aborted) {
      reject(abortError());
      return;
    }
    const onAbort = (): void => {
      reject(abortError());
    };
    signal.addEventListener("abort", onAbort, { once: true });
    reader.read().then(
      (value) => {
        signal.removeEventListener("abort", onAbort);
        resolve(value);
      },
      (error: unknown) => {
        signal.removeEventListener("abort", onAbort);
        reject(error);
      },
    );
  });

const cancelReader = async (reader: ReadableStreamDefaultReader<Uint8Array>): Promise<void> => {
  try {
    await reader.cancel();
  } catch {
    return;
  }
};

const finishStream = (decoder: TextDecoder, rest: string, state: Machine, loop: Loop): Machine => {
  if (state.phase !== "stream") {
    return state;
  }
  const pending = `${rest}${decoder.decode()}`.trim();
  const withTail = pending.length === 0 ? state : applyRaw(state, pending, loop.saw, loop.first);
  if (withTail.phase !== "stream") {
    loop.publish(snapshotFrom(withTail));
    return withTail;
  }
  const interrupted = fallbackMachine(loop.query, "interrupted", withTail.attempt);
  loop.publish(snapshotFrom(interrupted));
  return interrupted;
};

const consume = async (
  reader: ReadableStreamDefaultReader<Uint8Array>,
  decoder: TextDecoder,
  rest: string,
  state: Machine,
  signal: AbortSignal,
  loop: Loop,
): Promise<Machine> => {
  if (state.phase !== "stream") {
    await cancelReader(reader);
    return state;
  }
  const chunk = await readChunk(reader, signal);
  if (chunk.done) {
    return finishStream(decoder, rest, state, loop);
  }
  const split = splitNdjson(rest, decoder.decode(chunk.value, { stream: true }));
  const next = await applyLines(split.lines, state, loop);
  return consume(reader, decoder, split.rest, next, signal, loop);
};

const openDeadline = (ms: number, onFire: () => void): Deadline => {
  const timer = cell<ReturnType<typeof setTimeout> | null>(null);
  const arm = (): void => {
    const current = timer.read();
    if (current !== null) {
      clearTimeout(current);
    }
    timer.put(setTimeout(onFire, ms));
  };
  arm();
  return {
    cancel: () => {
      const current = timer.read();
      if (current === null) {
        return;
      }
      clearTimeout(current);
      timer.put(null);
    },
    restart: arm,
  };
};

const streamUrl = (query: string): string => `/api/docs/stream?q=${encodeURIComponent(query)}`;

const reasonForStatus = (status: number): ClientFallbackReason => {
  if (status === 429) {
    return "rate-limited";
  }
  return "http-error";
};

const idleSignal = (): AbortSignal => new AbortController().signal;

export const browserDeps = (signal: AbortSignal = idleSignal()): SessionDeps => ({
  fetch: (input, init) => fetch(input, init),
  signal,
  timeouts: { firstWidget: FIRST_WIDGET_TIMEOUT_MS, total: TOTAL_TIMEOUT_MS },
  tick: () =>
    new Promise((resolve) => {
      requestAnimationFrame(() => {
        setTimeout(resolve, 0);
      });
    }),
});

export const streamQuery = async (
  query: string,
  deps: SessionDeps,
  onView: (snap: SessionSnapshot) => void,
): Promise<SessionSnapshot> => {
  const initial = previewSession({ kind: "query", text: query });
  onView(initial);
  const reason = cell<ClientFallbackReason | null>(null);
  const saw = cell(false);
  const controller = new AbortController();
  const onParent = (): void => {
    controller.abort();
  };
  deps.signal.addEventListener("abort", onParent);
  const fire = (next: ClientFallbackReason): void => {
    if (reason.read() !== null) {
      return;
    }
    if (next === "first-widget-timeout" && saw.read()) {
      return;
    }
    reason.put(next);
    controller.abort();
  };
  const first = openDeadline(deps.timeouts.firstWidget, () => {
    fire("first-widget-timeout");
  });
  const total = openDeadline(deps.timeouts.total, () => {
    fire("total-timeout");
  });
  const publish = (snap: SessionSnapshot): void => {
    if (deps.signal.aborted) {
      return;
    }
    onView(snap);
  };
  try {
    const response = await deps.fetch(streamUrl(query), {
      method: "GET",
      headers: { Accept: "application/x-ndjson" },
      signal: controller.signal,
      cache: "no-store",
    });
    if (!response.ok) {
      const snap = snapshotFrom(fallbackMachine(query, reasonForStatus(response.status)));
      publish(snap);
      return snap;
    }
    const body = response.body;
    if (body === null) {
      const snap = snapshotFrom(fallbackMachine(query, "interrupted"));
      publish(snap);
      return snap;
    }
    const machine = await consume(body.getReader(), new TextDecoder(), "", streamingMachine(query), controller.signal, {
      query,
      publish,
      tick: deps.tick,
      saw,
      first,
    });
    return snapshotFrom(machine);
  } catch {
    const chosen = reason.read();
    if (deps.signal.aborted && chosen === null) {
      return initial;
    }
    const snap = snapshotFrom(fallbackMachine(query, chosen ?? "offline"));
    publish(snap);
    return snap;
  } finally {
    first.cancel();
    total.cancel();
    deps.signal.removeEventListener("abort", onParent);
  }
};

export const runSession = async (
  request: DocsRequest,
  deps: SessionDeps,
  onView: (snap: SessionSnapshot) => void,
): Promise<SessionSnapshot> => {
  if (request.kind === "query") {
    return streamQuery(request.text, deps, onView);
  }
  const snap = previewSession(request);
  onView(snap);
  return snap;
};

export const statusForHttp = reasonForStatus;

export type { FallbackReason };
