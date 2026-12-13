import { readFileSync } from "node:fs";
import type { LambdaFunctionURLEvent } from "aws-lambda";
import { describe, expect, it } from "vitest";
import { WIDGET_KINDS, type WidgetKind } from "../src/catalog/spec";
import type { GroundingStreamEvent, ModelAdapter, ModelRequest, SpendLedger } from "../src/server/contract";
import type { GroundDeps } from "../src/server/ground";
import { QUERY_BUDGET } from "../src/runtime/budget";
import type { Sink } from "../src/runtime/http";
import { serve, type ServeDeps } from "../src/runtime/serve";
import { scriptedModel, type Script } from "./helpers/fake-model";

const payloads = JSON.parse(readFileSync(new URL("./fixtures/payloads.json", import.meta.url), "utf8")) as {
  readonly openui: Readonly<Record<string, readonly string[]>>;
};

const event = (q = "How do I run hello world?", headers: Record<string, string> = { "cloudfront-viewer-address": "203.0.113.9:443" }, method = "GET"): LambdaFunctionURLEvent => ({
  version: "2.0",
  routeKey: "$default",
  rawPath: "/api/docs/stream",
  rawQueryString: `q=${q}`,
  headers,
  queryStringParameters: { q },
  isBase64Encoded: false,
  requestContext: {
    accountId: "123456789012",
    apiId: "api",
    domainName: "example.lambda-url.us-east-1.on.aws",
    domainPrefix: "example",
    requestId: "req",
    routeKey: "$default",
    stage: "$default",
    time: "13/Dec/2026:00:00:00 +0000",
    timeEpoch: 0,
    http: { method, path: "/api/docs/stream", protocol: "HTTP/1.1", sourceIp: "198.51.100.1", userAgent: "vitest" },
  },
});

type Captured = { readonly statuses: number[]; readonly lines: string[]; readonly sink: Sink; readonly close: () => void };

const capture = (): Captured => {
  const statuses: number[] = [];
  const lines: string[] = [];
  const closed = new AbortController();
  const sink: Sink = {
    open: (status) => {
      statuses.push(status);
    },
    write: (line) => {
      lines.push(line);
    },
    end: () => undefined,
    closed: closed.signal,
  };
  return { statuses, lines, sink, close: () => closed.abort() };
};

const allowLedger = (): SpendLedger => ({ reserve: async () => true, settle: async () => undefined });

const drive = async (options: {
  readonly scripts?: readonly Script[];
  readonly model?: ModelAdapter;
  readonly ledger?: SpendLedger;
  readonly enabled?: boolean;
  readonly admit?: boolean;
  readonly headers?: Record<string, string>;
  readonly wallClockMs?: number;
  readonly method?: string;
  readonly q?: string;
  readonly close?: (captured: Captured, seen: () => AbortSignal | undefined) => void;
}) => {
  const logs: string[] = [];
  let seen: AbortSignal | undefined;
  const model = options.model ?? scriptedModel(options.scripts ?? [{ kind: "text", text: payloads.openui["hello-browser"]?.[0] ?? "", usage: { inputTokens: 10, outputTokens: 4 }, chunk: 80 }]);
  const watching: ModelAdapter = {
    id: model.id,
    pricing: model.pricing,
    stream: (request: ModelRequest) => {
      seen = request.signal;
      return model.stream(request);
    },
  };
  const ground: Omit<GroundDeps, "queryHash" | "record"> & { readonly queryHash: string; readonly record: GroundDeps["record"] } = {
    model: watching,
    ledger: options.ledger ?? allowLedger(),
    config: {
      budget: QUERY_BUDGET,
      monthlyCeilingUsd: 50,
      dailyCeilingUsd: 5,
      perIp: [{ limit: 10, windowSeconds: 3600 }],
      killSwitchParameter: "/junebug/docs/enabled",
    },
    rules: { enabled: new Set<WidgetKind>(WIDGET_KINDS), maxWidgets: 8 },
    system: "system",
    groundTruth: "facts",
    groundTruthCommit: "ad042948d5ce18582658b3aa4c9322f3b4005592",
    queryHash: "",
    record: () => undefined,
    now: () => 1_700_000_000_000,
  };
  const deps: ServeDeps = {
    ...ground,
    maxQueryChars: 200,
    wallClockMs: options.wallClockMs ?? QUERY_BUDGET.wallClockMs,
    killSwitch: { enabled: async () => options.enabled ?? true },
    limiter: { admit: async () => options.admit ?? true },
    log: (line) => {
      logs.push(line);
    },
  };
  const captured = capture();
  const pending = serve(deps, event(options.q ?? "How do I run hello world in the browser?", options.headers, options.method), captured.sink);
  options.close?.(captured, () => seen);
  await pending;
  const events = captured.lines.map((line) => JSON.parse(line) as GroundingStreamEvent);
  return { ...captured, events, logs, requests: "requests" in model ? (model as { requests: readonly ModelRequest[] }).requests : [], seen: () => seen };
};

const fallback = (events: readonly GroundingStreamEvent[]): GroundingStreamEvent | undefined => events.at(-1);

describe("serve", () => {
  it("streams a clean answer as NDJSON", async () => {
    const { statuses, events } = await drive({});
    expect(statuses).toEqual([200]);
    expect(events[0]).toEqual({ type: "attempt", attempt: 1, because: null });
    expect(events.at(-1)).toEqual({ type: "done", attempts: 1, widgets: 3 });
    expect(events.filter((item) => item.type === "statement").length).toBeGreaterThan(0);
  });

  it("returns one kill-switch fallback and does not call the model", async () => {
    const { statuses, events, requests } = await drive({ enabled: false });
    expect(statuses).toEqual([200]);
    expect(events).toEqual([{ type: "fallback", reason: "kill-switch" }]);
    expect(requests).toHaveLength(0);
  });

  it("returns one rate-limited fallback when the limiter denies", async () => {
    const { events, requests } = await drive({ admit: false });
    expect(events).toEqual([{ type: "fallback", reason: "rate-limited" }]);
    expect(requests).toHaveLength(0);
  });

  it("fails closed when the viewer address is missing", async () => {
    const { events, requests } = await drive({ headers: { "x-forwarded-for": "203.0.113.9" } });
    expect(events).toEqual([{ type: "fallback", reason: "rate-limited" }]);
    expect(requests).toHaveLength(0);
  });

  it("returns one budget-exhausted fallback and does not call the model", async () => {
    const { events, requests } = await drive({ ledger: { reserve: async () => false, settle: async () => undefined } });
    expect(events).toEqual([{ type: "fallback", reason: "budget-exhausted" }]);
    expect(requests).toHaveLength(0);
  });

  it("ends a throw after the headers with model-unavailable", async () => {
    const { statuses, events } = await drive({
      ledger: {
        reserve: async () => {
          throw new Error("dynamo down");
        },
        settle: async () => undefined,
      },
    });
    expect(statuses).toEqual([200]);
    expect(fallback(events)).toEqual({ type: "fallback", reason: "model-unavailable" });
  });

  it("aborts the model signal when the client closes", async () => {
    let signal: AbortSignal | undefined;
    const hanging: ModelAdapter = {
      id: "hang",
      pricing: { inputUsdPerMTok: 1, outputUsdPerMTok: 1 },
      stream: async function* (incoming) {
        signal = incoming.signal;
        await new Promise((_resolve, reject) => {
          const fail = (): void => reject(new Error("aborted"));
          if (incoming.signal.aborted) {
            fail();
            return;
          }
          incoming.signal.addEventListener("abort", fail, { once: true });
        });
      },
    };
    const { events } = await drive({
      model: hanging,
      close: (captured) => {
        setTimeout(() => captured.close(), 15);
      },
    });
    expect(signal?.aborted).toBe(true);
    expect(fallback(events)).toEqual({ type: "fallback", reason: "timeout" });
  });

  it("turns a short wall clock into a timeout and pins the production budget at 20s", async () => {
    const { events, requests } = await drive({ scripts: [{ kind: "hang" }], wallClockMs: 30 });
    expect(QUERY_BUDGET.wallClockMs).toBe(20_000);
    expect(fallback(events)).toEqual({ type: "fallback", reason: "timeout" });
    expect(requests).toHaveLength(1);
  });

  it("logs a query hash and never the query text", async () => {
    const query = "zebra-query-token";
    const { logs } = await drive({ q: query });
    const line = logs[0] ?? "";
    const record = JSON.parse(line) as { readonly queryHash: string; readonly _aws: { readonly CloudWatchMetrics: readonly { readonly Namespace: string }[] } };
    expect(record.queryHash).toMatch(/^[0-9a-f]{64}$/);
    expect(line).not.toContain(query);
    expect(record._aws.CloudWatchMetrics[0]?.Namespace).toBe("Junebug/Docs");
  });

  it("answers HEAD with empty 200 headers", async () => {
    const { statuses, lines, requests } = await drive({ method: "HEAD" });
    expect(statuses).toEqual([200]);
    expect(lines).toEqual([]);
    expect(requests).toHaveLength(0);
  });
});
