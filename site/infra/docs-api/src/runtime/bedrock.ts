import { ConverseStreamCommand, type ConverseStreamCommandOutput } from "@aws-sdk/client-bedrock-runtime";
import { cell } from "../host/cell";
import type { ModelAdapter, ModelPricing, ModelRequest, ModelStreamChunk, TokenUsage } from "../server/contract";

export type BedrockDeps = {
  readonly send: (command: ConverseStreamCommand, options: { readonly abortSignal: AbortSignal }) => Promise<ConverseStreamCommandOutput>;
  readonly modelId: string;
  readonly pricing: ModelPricing;
};

const STOP: Readonly<Record<string, "end" | "length" | "refusal">> = {
  end_turn: "end",
  stop_sequence: "end",
  max_tokens: "length",
  guardrail_intervened: "refusal",
  content_filtered: "refusal",
};

const EXCEPTIONS = ["modelStreamErrorException", "internalServerException", "throttlingException", "validationException", "serviceUnavailableException"] as const;

const isRecord = (value: unknown): value is Readonly<Record<string, unknown>> => typeof value === "object" && value !== null;

const textOf = (event: Readonly<Record<string, unknown>>): string | null => {
  const block = event.contentBlockDelta;
  if (!isRecord(block) || !isRecord(block.delta)) {
    return null;
  }
  return typeof block.delta.text === "string" ? block.delta.text : null;
};

const usageOf = (event: Readonly<Record<string, unknown>>): TokenUsage | null => {
  const metadata = event.metadata;
  if (!isRecord(metadata) || !isRecord(metadata.usage)) {
    return null;
  }
  const inputTokens = typeof metadata.usage.inputTokens === "number" ? metadata.usage.inputTokens : 0;
  const outputTokens = typeof metadata.usage.outputTokens === "number" ? metadata.usage.outputTokens : 0;
  return { inputTokens, outputTokens };
};

const stopOf = (event: Readonly<Record<string, unknown>>): ModelStreamChunk | null => {
  const stop = event.messageStop;
  if (!isRecord(stop)) {
    return null;
  }
  const reason = typeof stop.stopReason === "string" ? stop.stopReason : "";
  return { kind: "stop", reason: STOP[reason] ?? "error" };
};

const exceptionOf = (event: Readonly<Record<string, unknown>>): string | null => EXCEPTIONS.find((key) => event[key] !== undefined) ?? null;

const stream = async function* (deps: BedrockDeps, request: ModelRequest): AsyncGenerator<ModelStreamChunk> {
  const command = new ConverseStreamCommand({
    modelId: deps.modelId,
    system: [{ text: request.system }, { text: `GROUND TRUTH\n${request.groundTruth}` }],
    messages: [{ role: "user", content: [{ text: request.userTurn }] }],
    inferenceConfig: { maxTokens: request.maxOutputTokens, temperature: 0 },
  });
  const output = await deps.send(command, { abortSignal: request.signal });
  const held = cell<ModelStreamChunk | null>(null);
  for await (const event of output.stream ?? []) {
    const record = isRecord(event) ? event : {};
    const failure = exceptionOf(record);
    if (failure !== null) {
      throw new Error(failure);
    }
    const text = textOf(record);
    if (text !== null) {
      yield { kind: "text", text };
    }
    const usage = usageOf(record);
    if (usage !== null) {
      yield { kind: "usage", usage };
    }
    const stop = stopOf(record);
    if (stop !== null) {
      held.put(stop);
    }
  }
  const stop = held.read();
  if (stop !== null) {
    yield stop;
  }
};

export const bedrockAdapter = (deps: BedrockDeps): ModelAdapter => ({
  id: deps.modelId,
  pricing: deps.pricing,
  stream: (request) => stream(deps, request),
});
