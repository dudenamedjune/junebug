// One grounded query: reserve spend, stream the model through the gate, retry once, then fall back.
import { cell } from "../host/cell";
import type {
  CostGuardrailConfig,
  FallbackReason,
  GroundingStreamEvent,
  ModelAdapter,
  ModelPricing,
  QueryRecord,
  RetryCause,
  SpendLedger,
  TokenUsage,
} from "./contract";
import { openGate, type GateRules, type GateStop } from "./gate";
import { buildUserTurn } from "./prompt";

export type GroundDeps = {
  readonly model: ModelAdapter;
  readonly ledger: SpendLedger;
  readonly config: CostGuardrailConfig;
  readonly rules: GateRules;
  readonly system: string;
  readonly groundTruth: string;
  readonly groundTruthCommit: string;
  readonly queryHash: string;
  readonly record: (record: QueryRecord) => void;
  readonly now: () => number;
};

type Attempt = 1 | 2;

// What one attempt did. Telemetry and the retry decision both read this and nothing else.
type AttemptReport = {
  readonly attempt: Attempt;
  readonly result: "cleared" | "stopped" | "failed";
  readonly stop: GateStop | null;
  readonly failure: "model-unavailable" | "timeout" | null;
  readonly usage: TokenUsage | null;
  readonly statements: readonly string[];
  readonly firstWidgetMs: number | null;
};

const NO_USAGE: TokenUsage = { inputTokens: 0, outputTokens: 0 };

// An upper bound from characters. Measured on the facts card: 3.07 chars per o200k token, so 2.5 leaves margin.
export const CHARS_PER_TOKEN_FLOOR = 2.5;
export const estimateInputTokens = (text: string): number => Math.ceil(text.length / CHARS_PER_TOKEN_FLOOR);

export const costUsd = (pricing: ModelPricing, usage: TokenUsage): number =>
  (usage.inputTokens * pricing.inputUsdPerMTok + usage.outputTokens * pricing.outputUsdPerMTok) / 1_000_000;

export const worstCaseUsd = (pricing: ModelPricing, config: CostGuardrailConfig): number => {
  const { maxInputTokens, maxOutputTokensPerAttempt, maxAttempts } = config.budget;
  return costUsd(pricing, { inputTokens: maxInputTokens, outputTokens: maxOutputTokensPerAttempt }) * maxAttempts;
};

const addUsage = (left: TokenUsage, right: TokenUsage | null): TokenUsage =>
  right === null ? left : { inputTokens: left.inputTokens + right.inputTokens, outputTokens: left.outputTokens + right.outputTokens };

const statement = (text: string): GroundingStreamEvent => ({ type: "statement", text });

const runAttempt = async function* (
  deps: GroundDeps,
  query: string,
  attempt: Attempt,
  because: RetryCause | null,
  signal: AbortSignal,
  startedAt: number,
): AsyncGenerator<GroundingStreamEvent, AttemptReport> {
  const gate = openGate(deps.rules);
  const usage = cell<TokenUsage | null>(null);
  const emitted = cell<readonly string[]>([]);
  const firstWidgetMs = cell<number | null>(null);
  const cancel = new AbortController();
  const link = (): void => cancel.abort();
  signal.addEventListener("abort", link, { once: true });
  const report = (result: AttemptReport["result"], stop: GateStop | null, failure: AttemptReport["failure"]): AttemptReport => ({
    attempt,
    result,
    stop,
    failure,
    usage: usage.read(),
    statements: emitted.read(),
    firstWidgetMs: firstWidgetMs.read(),
  });
  const request = {
    system: deps.system,
    groundTruth: deps.groundTruth,
    userTurn: buildUserTurn(query, because),
    maxOutputTokens: deps.config.budget.maxOutputTokensPerAttempt,
    signal: cancel.signal,
  };
  try {
    for await (const chunk of deps.model.stream(request)) {
      if (chunk.kind === "usage") {
        usage.put(chunk.usage);
        continue;
      }
      if (chunk.kind === "stop" && (chunk.reason === "refusal" || chunk.reason === "error")) {
        return report("failed", null, "model-unavailable");
      }
      const step = chunk.kind === "text" ? gate.push(chunk.text) : gate.end();
      emitted.put([...emitted.read(), ...step.emit]);
      firstWidgetMs.put(firstWidgetMs.read() ?? (emitted.read().length > 1 ? deps.now() - startedAt : null));
      yield* step.emit.map(statement);
      if (step.stop !== null) {
        cancel.abort();
        return report("stopped", step.stop, null);
      }
      if (step.complete) {
        return report("cleared", null, null);
      }
    }
    return report("failed", null, "model-unavailable");
  } catch {
    return report("failed", null, signal.aborted ? "timeout" : "model-unavailable");
  } finally {
    signal.removeEventListener("abort", link);
  }
};

const causeOf = (report: AttemptReport): RetryCause => report.stop?.cause ?? "model-error";

const retryable = (report: AttemptReport): boolean => report.result === "stopped" || (report.result === "failed" && report.failure === "model-unavailable");

const attempts = async function* (
  deps: GroundDeps,
  query: string,
  signal: AbortSignal,
  startedAt: number,
  attempt: Attempt,
  because: RetryCause | null,
  before: readonly AttemptReport[],
): AsyncGenerator<GroundingStreamEvent, readonly AttemptReport[]> {
  yield { type: "attempt", attempt, because };
  const report = yield* runAttempt(deps, query, attempt, because, signal, startedAt);
  const reports = [...before, report];
  const again = attempt < deps.config.budget.maxAttempts && retryable(report) && !signal.aborted;
  return again ? yield* attempts(deps, query, signal, startedAt, 2, causeOf(report), reports) : reports;
};

const FAILURE_FALLBACK: Readonly<Record<"model-unavailable" | "timeout", FallbackReason>> = { "model-unavailable": "model-unavailable", timeout: "timeout" };

const fallbackReason = (last: AttemptReport | undefined): FallbackReason => last?.failure ? FAILURE_FALLBACK[last.failure] : "attempts-exhausted";

const kindOf = (text: string): string => /^\w+\s*=\s*(\w+)\(/.exec(text)?.[1] ?? "unknown";

const summarize = (deps: GroundDeps, query: string, reports: readonly AttemptReport[], reserved: number, startedAt: number): QueryRecord => {
  const last = reports.at(-1);
  const cleared = last?.result === "cleared";
  const unknown: TokenUsage = { inputTokens: deps.config.budget.maxInputTokens, outputTokens: deps.config.budget.maxOutputTokensPerAttempt };
  const usage = reports.reduce((total, report) => addUsage(total, report.usage ?? unknown), NO_USAGE);
  const widgets = cleared ? (last?.statements.slice(1) ?? []) : [];
  return {
    queryHash: deps.queryHash,
    queryChars: [...query].length,
    modelId: deps.model.id,
    groundTruthCommit: deps.groundTruthCommit,
    attempts: reports.length,
    outcome: cleared ? "rendered" : "fallback",
    fallbackReason: cleared ? null : fallbackReason(last),
    rejections: reports.flatMap((report) =>
      report.stop === null ? [] : [{ attempt: report.attempt, cause: report.stop.cause, widgetId: report.stop.widgetId, codes: report.stop.rejections.map((r) => r.code) }],
    ),
    widgetKinds: widgets.reduce<Record<string, number>>((counts, text) => ({ ...counts, [kindOf(text)]: (counts[kindOf(text)] ?? 0) + 1 }), {}),
    firstStatementMs: last?.firstWidgetMs ?? null,
    totalMs: deps.now() - startedAt,
    usage,
    usdReserved: reserved,
    usdActual: costUsd(deps.model.pricing, usage),
  };
};

export const groundedStream = async function* (deps: GroundDeps, query: string, signal: AbortSignal): AsyncGenerator<GroundingStreamEvent> {
  const startedAt = deps.now();
  const reserved = worstCaseUsd(deps.model.pricing, deps.config);
  if (!(await deps.ledger.reserve(reserved))) {
    yield { type: "fallback", reason: "budget-exhausted" };
    deps.record({ ...summarize(deps, query, [], reserved, startedAt), fallbackReason: "budget-exhausted", usdReserved: 0 });
    return;
  }
  const reports = yield* attempts(deps, query, signal, startedAt, 1, null, []);
  const record = summarize(deps, query, reports, reserved, startedAt);
  yield record.outcome === "rendered"
    ? { type: "done", attempts: record.attempts, widgets: Object.values(record.widgetKinds).reduce((a, b) => a + b, 0) }
    : { type: "fallback", reason: record.fallbackReason ?? "attempts-exhausted" };
  await deps.ledger.settle(reserved, record.usdActual);
  deps.record(record);
};
