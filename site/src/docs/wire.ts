export type RetryCause =
  | "unknown-widget"
  | "bad-shape"
  | "raw-markup"
  | "unknown-cli"
  | "abi-mismatch"
  | "unknown-diagnostic"
  | "unshipped-feature"
  | "unverified-platform"
  | "ungrounded-citation"
  | "wrong-demo-output"
  | "root-invalid"
  | "protocol"
  | "incomplete"
  | "model-error"
  | "over-budget";

export type FallbackReason =
  | "attempts-exhausted"
  | "model-unavailable"
  | "timeout"
  | "budget-exhausted"
  | "rate-limited"
  | "kill-switch";

export type ClientFallbackReason =
  | FallbackReason
  | "offline"
  | "http-error"
  | "interrupted"
  | "invalid-statement"
  | "first-widget-timeout"
  | "total-timeout";

export type GroundingStreamEvent =
  | { readonly type: "attempt"; readonly attempt: 1 | 2; readonly because: RetryCause | null }
  | { readonly type: "statement"; readonly text: string }
  | { readonly type: "fallback"; readonly reason: FallbackReason }
  | { readonly type: "done"; readonly attempts: number; readonly widgets: number };

export class WireError extends Error {
  readonly name = "WireError";
  constructor(message: string) {
    super(message);
  }
}

const RETRY_CAUSES: readonly RetryCause[] = [
  "unknown-widget",
  "bad-shape",
  "raw-markup",
  "unknown-cli",
  "abi-mismatch",
  "unknown-diagnostic",
  "unshipped-feature",
  "unverified-platform",
  "ungrounded-citation",
  "wrong-demo-output",
  "root-invalid",
  "protocol",
  "incomplete",
  "model-error",
  "over-budget",
];

const FALLBACK_REASONS: readonly FallbackReason[] = [
  "attempts-exhausted",
  "model-unavailable",
  "timeout",
  "budget-exhausted",
  "rate-limited",
  "kill-switch",
];

const isRecord = (value: unknown): value is Readonly<Record<string, unknown>> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

const readJson = (line: string): unknown => {
  try {
    return JSON.parse(line) as unknown;
  } catch {
    throw new WireError("malformed json");
  }
};

const readCause = (value: unknown): RetryCause | null | undefined => {
  if (value === null) {
    return null;
  }
  if (typeof value !== "string") {
    return undefined;
  }
  return RETRY_CAUSES.find((cause) => cause === value);
};

const readAttempt = (value: unknown): 1 | 2 | null => {
  if (value === 1) {
    return 1;
  }
  if (value === 2) {
    return 2;
  }
  return null;
};

const readWhole = (value: unknown): number | null => {
  if (typeof value !== "number" || !Number.isInteger(value) || value < 0) {
    return null;
  }
  return value;
};

const readAttemptEvent = (record: Readonly<Record<string, unknown>>): GroundingStreamEvent => {
  const attempt = readAttempt(record.attempt);
  const because = readCause(record.because);
  if (attempt === null || because === undefined) {
    throw new WireError("bad attempt");
  }
  return { type: "attempt", attempt, because };
};

const readStatementEvent = (record: Readonly<Record<string, unknown>>): GroundingStreamEvent => {
  if (typeof record.text !== "string") {
    throw new WireError("bad statement");
  }
  return { type: "statement", text: record.text };
};

const readFallbackEvent = (record: Readonly<Record<string, unknown>>): GroundingStreamEvent => {
  if (typeof record.reason !== "string") {
    throw new WireError("bad fallback");
  }
  const reason = FALLBACK_REASONS.find((item) => item === record.reason);
  if (reason === undefined) {
    throw new WireError("bad fallback");
  }
  return { type: "fallback", reason };
};

const readDoneEvent = (record: Readonly<Record<string, unknown>>): GroundingStreamEvent => {
  const attempts = readWhole(record.attempts);
  const widgets = readWhole(record.widgets);
  if (attempts === null || widgets === null) {
    throw new WireError("bad done");
  }
  return { type: "done", attempts, widgets };
};

const readEvent = (value: unknown): GroundingStreamEvent => {
  if (!isRecord(value)) {
    throw new WireError("unknown event");
  }
  if (value.type === "attempt") {
    return readAttemptEvent(value);
  }
  if (value.type === "statement") {
    return readStatementEvent(value);
  }
  if (value.type === "fallback") {
    return readFallbackEvent(value);
  }
  if (value.type === "done") {
    return readDoneEvent(value);
  }
  throw new WireError("unknown event");
};

export const parseEvent = (line: string): GroundingStreamEvent => readEvent(readJson(line));

export const splitNdjson = (
  buffer: string,
  chunk: string,
): { readonly lines: readonly string[]; readonly rest: string } => {
  const parts = `${buffer}${chunk}`.split("\n");
  const rest = parts.at(-1) ?? "";
  const lines = parts
    .slice(0, -1)
    .map((line) => line.trim())
    .filter((line) => line.length > 0);
  return { lines, rest };
};
