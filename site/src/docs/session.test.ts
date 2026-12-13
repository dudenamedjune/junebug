import { describe, expect, it } from "vitest";
import { cell } from "../host/cell";
import { linesFor, PHASE_ONE, replyFor, RETRY_LINES } from "./replay.mjs";
import { runSession, streamQuery, type SessionDeps, type SessionSnapshot } from "./session";
import type { Widget } from "./spec";

const quiet = (): Promise<void> => Promise.resolve();

const longWait = { firstWidget: 5_000, total: 8_000 };

const depsFor = (
  fetchImpl: typeof fetch,
  timeouts: { readonly firstWidget: number; readonly total: number },
  signal: AbortSignal = new AbortController().signal,
): SessionDeps => ({
  fetch: fetchImpl,
  signal,
  timeouts,
  tick: quiet,
});

const taken = () => {
  const views = cell<readonly SessionSnapshot[]>([]);
  const calls = cell<readonly string[]>([]);
  return {
    views,
    calls,
    onView: (snap: SessionSnapshot): void => {
      views.put([...views.read(), snap]);
    },
  };
};

const asText = (body: string): Response =>
  new Response(body, { status: 200, headers: { "Content-Type": "application/x-ndjson" } });

const splitBody = (body: string): Response => {
  const encoded = new TextEncoder().encode(body);
  const mid = Math.max(1, Math.floor(encoded.byteLength / 2));
  const stream = new ReadableStream<Uint8Array>({
    start(controller) {
      controller.enqueue(encoded.subarray(0, mid));
      controller.enqueue(encoded.subarray(mid));
      controller.close();
    },
  });
  return new Response(stream, { status: 200, headers: { "Content-Type": "application/x-ndjson" } });
};

const hangAfter = (prefix: string): Response => {
  const stream = new ReadableStream<Uint8Array>({
    start(controller) {
      controller.enqueue(new TextEncoder().encode(prefix));
    },
  });
  return new Response(stream, { status: 200, headers: { "Content-Type": "application/x-ndjson" } });
};

const calloutTitle = (widget: Widget): string => {
  if (widget.kind === "Callout") {
    return widget.title;
  }
  return "";
};

describe("docs session", () => {
  it("loads an offline intent with zero fetches", async () => {
    const bag = taken();
    const snap = await runSession(
      { kind: "intent", id: "hello-browser" },
      depsFor(async (input) => {
        bag.calls.put([...bag.calls.read(), String(input)]);
        return asText("");
      }, longWait),
      bag.onView,
    );
    expect(bag.calls.read()).toEqual([]);
    expect(snap.phase).toBe("ready");
    expect(snap.live).toBe("Answer ready. Checked against the Junebug repo.");
    expect(snap.widgets.map((widget) => widget.kind)).toEqual(["Callout", "WasmDemo", "SpecReference"]);
    const idle = await runSession({ kind: "none" }, depsFor(async () => asText(""), longWait), bag.onView);
    expect(idle.showPicker).toBe(true);
    expect(bag.calls.read()).toEqual([]);
  });

  it("streams a phase-one body, including a body split across chunks", async () => {
    const body = replyFor("phase-one").body;
    const bag = taken();
    const snap = await streamQuery(
      "phase-one",
      depsFor(async () => splitBody(body), longWait),
      bag.onView,
    );
    expect(snap.phase).toBe("ready");
    expect(snap.live).toBe("Answer ready. Checked against the Junebug repo.");
    expect(bag.views.read().every((view) => view.live === "Checking the answer against the Junebug repo..." || view.live === snap.live)).toBe(true);
    expect(snap.widgets).toHaveLength(6);
    expect(snap.widgets.map((widget) => widget.kind)).toEqual([
      "Callout",
      "SpecReference",
      "WasmDemo",
      "CapabilityBagInspector",
      "DiagnosticExplainer",
      "AdapterRecipeDiff",
    ]);
  });

  it("clears attempt 1 when attempt 2 starts", async () => {
    const bag = taken();
    const snap = await streamQuery(
      "retry-restart",
      depsFor(async () => asText(RETRY_LINES.join("\n") + "\n"), longWait),
      bag.onView,
    );
    expect(bag.views.read().some((view) => view.live === "Checking again. The first draft did not pass the repo check.")).toBe(true);
    expect(bag.views.read().some((view) => view.attempt === 2 && view.widgets.length === 0)).toBe(true);
    expect(snap.widgets.map(calloutTitle)).toEqual(["Attempt two"]);
    expect(snap.live).toBe("Answer ready. Checked against the Junebug repo.");
  });

  it("turns a server fallback, a 429, and a 500 into reasons", async () => {
    const kill = await streamQuery(
      "Run hello world in browser wasm",
      depsFor(async () => asText(replyFor("Run hello world in browser wasm").body), longWait),
      () => undefined,
    );
    expect(kill.reason).toBe("kill-switch");
    expect(kill.live).toBe("Could not reach the live checker. Showing the offline answer.");
    expect(kill.widgets.map(calloutTitle)).toContain("Hello, world in the browser");
    const limited = await streamQuery(
      "rate-limited",
      depsFor(async () => new Response("", { status: 429 }), longWait),
      () => undefined,
    );
    expect(limited.reason).toBe("rate-limited");
    expect(limited.live).toBe("Rate limit reached. Showing the offline answer.");
    expect(limited.showPicker).toBe(true);
    const failed = await streamQuery(
      "server-error",
      depsFor(async () => new Response("", { status: 500 }), longWait),
      () => undefined,
    );
    expect(failed.reason).toBe("http-error");
  });

  it("maps a network failure, a bad statement, and a truncated body", async () => {
    const offline = await streamQuery(
      "phase-one",
      depsFor(async () => {
        throw new TypeError("failed to fetch");
      }, longWait),
      () => undefined,
    );
    expect(offline.reason).toBe("offline");
    const invalid = await streamQuery(
      "phase-one",
      depsFor(
        async () =>
          asText(
            `${linesFor(['root = Doc([w1])', 'w1 = Mystery("no")'], 0).slice(0, -1).join("\n")}\n`,
          ),
        longWait,
      ),
      () => undefined,
    );
    expect(invalid.reason).toBe("invalid-statement");
    const interrupted = await streamQuery(
      "phase-one",
      depsFor(async () => asText('{"type":"attempt","attempt":1,"because":null}\n'), longWait),
      () => undefined,
    );
    expect(interrupted.reason).toBe("interrupted");
  });

  it("stops on the first-widget timeout and the total timeout", async () => {
    const first = await streamQuery(
      "phase-one",
      depsFor(async () => hangAfter('{"type":"attempt","attempt":1,"because":null}\n'), {
        firstWidget: 30,
        total: 400,
      }),
      () => undefined,
    );
    expect(first.reason).toBe("first-widget-timeout");
    const widget = linesFor(PHASE_ONE.slice(0, 2), 1).slice(0, -1).join("\n");
    const total = await streamQuery(
      "phase-one",
      depsFor(async () => hangAfter(`${widget}\n`), { firstWidget: 2_000, total: 40 }),
      () => undefined,
    );
    expect(total.reason).toBe("total-timeout");
  });

  it("returns quietly when the caller aborts", async () => {
    const controller = new AbortController();
    const pending = streamQuery(
      "phase-one",
      depsFor(
        (_input, init) =>
          new Promise((_resolve, reject) => {
            init?.signal?.addEventListener("abort", () => {
              reject(new DOMException("The operation was aborted.", "AbortError"));
            });
          }),
        longWait,
        controller.signal,
      ),
      () => undefined,
    );
    controller.abort();
    const snap = await pending;
    expect(snap.reason).toBeNull();
    expect(snap.phase).toBe("streaming");
  });
});
