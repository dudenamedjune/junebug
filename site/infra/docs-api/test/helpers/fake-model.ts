import type { ModelAdapter, ModelPricing, ModelRequest, ModelStreamChunk, TokenUsage } from "../../src/server/contract";

export const TEST_PRICING: ModelPricing = { inputUsdPerMTok: 1, outputUsdPerMTok: 4 };

export type Script =
  | { readonly kind: "text"; readonly text: string; readonly usage: TokenUsage | null; readonly chunk: number }
  | { readonly kind: "throw" }
  | { readonly kind: "hang" };

const pieces = (text: string, size: number): readonly string[] => text.match(new RegExp(`[\\s\\S]{1,${size}}`, "g")) ?? [];

const hang = (signal: AbortSignal): Promise<never> =>
  new Promise((_resolve, reject) => signal.addEventListener("abort", () => reject(new Error("aborted")), { once: true }));

// Replays one script per call. Records every request so tests can inspect what the model saw.
export const scriptedModel = (scripts: readonly Script[]): ModelAdapter & { readonly requests: ModelRequest[] } => {
  const requests: ModelRequest[] = [];
  const stream = async function* (request: ModelRequest): AsyncGenerator<ModelStreamChunk> {
    const script = scripts[requests.length];
    requests.push(request);
    if (script === undefined || script.kind === "throw") {
      throw new Error("provider down");
    }
    if (script.kind === "hang") {
      await hang(request.signal);
      return;
    }
    yield* pieces(script.text, script.chunk).map((text): ModelStreamChunk => ({ kind: "text", text }));
    yield* script.usage === null ? [] : [{ kind: "usage", usage: script.usage } as const];
    yield { kind: "stop", reason: "end" };
  };
  return { id: "scripted", pricing: TEST_PRICING, stream, requests };
};
