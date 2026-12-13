import { ConverseStreamCommand, type ConverseStreamOutput } from "@aws-sdk/client-bedrock-runtime";
import { describe, expect, it } from "vitest";
import type { ModelRequest, ModelStreamChunk } from "../src/server/contract";
import { bedrockAdapter } from "../src/runtime/bedrock";

const request = (signal: AbortSignal = new AbortController().signal): ModelRequest => ({
  system: "SYSTEM",
  groundTruth: "TRUTH",
  userTurn: "ONLY_USER",
  maxOutputTokens: 12,
  signal,
});

const collect = async (source: AsyncIterable<ModelStreamChunk>): Promise<readonly ModelStreamChunk[]> => {
  const chunks: ModelStreamChunk[] = [];
  for await (const chunk of source) {
    chunks.push(chunk);
  }
  return chunks;
};

const fakeSend = (events: readonly unknown[]) => {
  const calls: { readonly command: ConverseStreamCommand; readonly signal: AbortSignal }[] = [];
  const send = async (command: ConverseStreamCommand, options: { readonly abortSignal: AbortSignal }) => {
    calls.push({ command, signal: options.abortSignal });
    const stream = (async function* () { yield* events as readonly ConverseStreamOutput[]; })();
    return { stream, $metadata: {} };
  };
  return { send, calls };
};

describe("bedrock adapter", () => {
  it("yields text, then usage, then stop when metadata arrives after messageStop", async () => {
    const { send } = fakeSend([
      { contentBlockDelta: { delta: { text: "hello" }, contentBlockIndex: 0 } },
      { messageStop: { stopReason: "end_turn" } },
      { metadata: { usage: { inputTokens: 3, outputTokens: 4, totalTokens: 7 } } },
    ]);
    const chunks = await collect(bedrockAdapter({ send, modelId: "model", pricing: { inputUsdPerMTok: 1, outputUsdPerMTok: 2 } }).stream(request()));
    expect(chunks).toEqual([
      { kind: "text", text: "hello" },
      { kind: "usage", usage: { inputTokens: 3, outputTokens: 4 } },
      { kind: "stop", reason: "end" },
    ]);
  });

  it("still yields the held stop when the stream ends without usage", async () => {
    const { send } = fakeSend([{ messageStop: { stopReason: "max_tokens" } }]);
    const chunks = await collect(bedrockAdapter({ send, modelId: "model", pricing: { inputUsdPerMTok: 1, outputUsdPerMTok: 2 } }).stream(request()));
    expect(chunks).toEqual([{ kind: "stop", reason: "length" }]);
  });

  it.each([
    ["end_turn", "end"],
    ["stop_sequence", "end"],
    ["max_tokens", "length"],
    ["guardrail_intervened", "refusal"],
    ["content_filtered", "refusal"],
    ["other", "error"],
  ] as const)("maps stop reason %s to %s", async (stopReason, reason) => {
    const { send } = fakeSend([{ messageStop: { stopReason } }]);
    const chunks = await collect(bedrockAdapter({ send, modelId: "model", pricing: { inputUsdPerMTok: 1, outputUsdPerMTok: 2 } }).stream(request()));
    expect(chunks).toEqual([{ kind: "stop", reason }]);
  });

  it.each(["modelStreamErrorException", "internalServerException", "throttlingException", "validationException", "serviceUnavailableException"] as const)(
    "throws on %s",
    async (name) => {
      const { send } = fakeSend([{ [name]: { message: "down" } }]);
      const adapter = bedrockAdapter({ send, modelId: "model", pricing: { inputUsdPerMTok: 1, outputUsdPerMTok: 2 } });
      await expect(collect(adapter.stream(request()))).rejects.toThrow(name);
    },
  );

  it("sends temperature 0, the token cap, no tools, and the user text only in messages", async () => {
    const signal = new AbortController().signal;
    const { send, calls } = fakeSend([]);
    await collect(bedrockAdapter({ send, modelId: "model.x", pricing: { inputUsdPerMTok: 1, outputUsdPerMTok: 2 } }).stream(request(signal)));
    const command = calls[0]?.command;
    expect(command).toBeInstanceOf(ConverseStreamCommand);
    expect(command?.input).toMatchObject({
      modelId: "model.x",
      system: [{ text: "SYSTEM" }, { text: "GROUND TRUTH\nTRUTH" }],
      messages: [{ role: "user", content: [{ text: "ONLY_USER" }] }],
      inferenceConfig: { maxTokens: 12, temperature: 0 },
    });
    expect(command?.input.toolConfig).toBeUndefined();
    expect(JSON.stringify(command?.input.messages)).not.toContain("TRUTH");
    expect(calls[0]?.signal).toBe(signal);
  });
});
