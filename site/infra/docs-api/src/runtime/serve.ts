import { createHash } from "node:crypto";
import type { LambdaFunctionURLEvent } from "aws-lambda";
import type { FallbackReason, QueryRecord } from "../server/contract";
import type { GroundDeps } from "../server/ground";
import { groundedStream } from "../server/ground";
import { rateKey } from "../server/request";
import { encodeEvent, ndjson } from "../server/wire";
import type { KillSwitch } from "./kill-switch";
import type { RateLimiter } from "./rate-limit";
import { emfLine } from "./record";
import { route, type HttpStatus, type Sink } from "./http";

export type ServeDeps = GroundDeps & {
  readonly maxQueryChars: number;
  readonly wallClockMs: number;
  readonly killSwitch: KillSwitch;
  readonly limiter: RateLimiter;
  readonly log: (line: string) => void;
};

const hashQuery = (query: string): string => createHash("sha256").update(query).digest("hex");

const emptyUsage = { inputTokens: 0, outputTokens: 0 };

const earlyRecord = (deps: ServeDeps, query: string, reason: FallbackReason, startedAt: number): QueryRecord => ({
  queryHash: hashQuery(query),
  queryChars: [...query].length,
  modelId: deps.model.id,
  groundTruthCommit: deps.groundTruthCommit,
  attempts: 0,
  outcome: "fallback",
  fallbackReason: reason,
  rejections: [],
  widgetKinds: {},
  firstStatementMs: null,
  totalMs: deps.now() - startedAt,
  usage: emptyUsage,
  usdReserved: 0,
  usdActual: 0,
});

const finish = (sink: Sink, status: HttpStatus, line?: string): void => {
  sink.open(status);
  if (line !== undefined) {
    sink.write(line);
  }
  sink.end();
};

const logFallback = (deps: ServeDeps, query: string, reason: FallbackReason, startedAt: number): void => {
  deps.log(emfLine(earlyRecord(deps, query, reason, startedAt), deps.now()));
};

const admitted = async (deps: ServeDeps, ip: string | null, nowMs: number): Promise<boolean> => {
  if (ip === null) {
    return false;
  }
  try {
    return await deps.limiter.admit(rateKey(ip), nowMs);
  } catch {
    return false;
  }
};

const writeStream = async (deps: ServeDeps, query: string, sink: Sink): Promise<void> => {
  const signal = AbortSignal.any([AbortSignal.timeout(deps.wallClockMs), sink.closed]);
  const groundDeps: GroundDeps = { ...deps, queryHash: hashQuery(query), record: (record) => deps.log(emfLine(record, deps.now())) };
  for await (const line of ndjson(groundedStream(groundDeps, query, signal))) {
    sink.write(line);
  }
  sink.end();
};

const dispatch = async (deps: ServeDeps, event: LambdaFunctionURLEvent, sink: Sink): Promise<void> => {
  const routed = route(event, deps.maxQueryChars);
  if (routed.kind === "reject") {
    finish(sink, routed.status);
    return;
  }
  if (event.requestContext.http.method === "HEAD") {
    finish(sink, 200);
    return;
  }
  const startedAt = deps.now();
  const enabled = await deps.killSwitch.enabled(deps.now());
  if (!enabled) {
    logFallback(deps, routed.query, "kill-switch", startedAt);
    finish(sink, 200, encodeEvent({ type: "fallback", reason: "kill-switch" }));
    return;
  }
  const allowed = await admitted(deps, routed.viewerIp, deps.now());
  if (!allowed) {
    logFallback(deps, routed.query, "rate-limited", startedAt);
    finish(sink, 200, encodeEvent({ type: "fallback", reason: "rate-limited" }));
    return;
  }
  sink.open(200);
  try {
    await writeStream(deps, routed.query, sink);
  } catch {
    sink.write(encodeEvent({ type: "fallback", reason: "model-unavailable" }));
    sink.end();
  }
};

export const serve = async (deps: ServeDeps, event: LambdaFunctionURLEvent, sink: Sink): Promise<void> => {
  try {
    await dispatch(deps, event, sink);
  } catch {
    sink.open(500);
    sink.end();
  }
};
