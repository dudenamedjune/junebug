// The server contract. Every shape that crosses the Lambda boundary is named here.
import type { RejectionCode } from "../grounding/types";

// Provider-neutral. Prices come from config, never from code.
export type ModelPricing = { readonly inputUsdPerMTok: number; readonly outputUsdPerMTok: number };
export type TokenUsage = { readonly inputTokens: number; readonly outputTokens: number };

// Trusted parts are built by the server. The user's words only ever travel inside userTurn, as one JSON string.
export type ModelRequest = {
  readonly system: string;
  readonly groundTruth: string;
  readonly userTurn: string;
  readonly maxOutputTokens: number;
  readonly signal: AbortSignal;
};

export type ModelStreamChunk =
  | { readonly kind: "text"; readonly text: string }
  | { readonly kind: "usage"; readonly usage: TokenUsage }
  | { readonly kind: "stop"; readonly reason: "end" | "length" | "refusal" | "error" };

export interface ModelAdapter {
  readonly id: string;
  readonly pricing: ModelPricing;
  readonly stream: (request: ModelRequest) => AsyncIterable<ModelStreamChunk>;
}

export type RetryCause = RejectionCode | "root-invalid" | "protocol" | "incomplete" | "model-error" | "over-budget";

export type FallbackReason =
  | "attempts-exhausted"
  | "model-unavailable"
  | "timeout"
  | "budget-exhausted"
  | "rate-limited"
  | "kill-switch";

// The wire. One JSON object per line. Statements are canonical re-encodings of validated widgets, never model bytes.
export type GroundingStreamEvent =
  | { readonly type: "attempt"; readonly attempt: 1 | 2; readonly because: RetryCause | null }
  | { readonly type: "statement"; readonly text: string }
  | { readonly type: "fallback"; readonly reason: FallbackReason }
  | { readonly type: "done"; readonly attempts: number; readonly widgets: number };

export type QueryBudget = {
  readonly maxQueryChars: number;
  readonly maxInputTokens: number;
  readonly maxOutputTokensPerAttempt: number;
  readonly maxAttempts: 2;
  readonly maxWidgets: number;
  readonly wallClockMs: number;
};

export type RateLimit = { readonly limit: number; readonly windowSeconds: number };

export type CostGuardrailConfig = {
  readonly budget: QueryBudget;
  readonly monthlyCeilingUsd: number;
  readonly dailyCeilingUsd: number;
  readonly perIp: readonly RateLimit[];
  readonly killSwitchParameter: string;
};

// Reserve before the call, settle after. A denied reservation means no model call.
export interface SpendLedger {
  readonly reserve: (usd: number) => Promise<boolean>;
  readonly settle: (reservedUsd: number, actualUsd: number) => Promise<void>;
}

// One row per query. Query text is hashed, never stored.
export type QueryRecord = {
  readonly queryHash: string;
  readonly queryChars: number;
  readonly modelId: string;
  readonly groundTruthCommit: string;
  readonly attempts: number;
  readonly outcome: "rendered" | "fallback";
  readonly fallbackReason: FallbackReason | null;
  readonly rejections: readonly { readonly attempt: number; readonly cause: RetryCause; readonly widgetId: string | null; readonly codes: readonly string[] }[];
  readonly widgetKinds: Readonly<Record<string, number>>;
  readonly firstStatementMs: number | null;
  readonly totalMs: number;
  readonly usage: TokenUsage;
  readonly usdReserved: number;
  readonly usdActual: number;
};
