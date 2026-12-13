import type { QueryBudget } from "../server/contract";

export const QUERY_BUDGET: QueryBudget = {
  maxQueryChars: 200,
  maxInputTokens: 6000,
  maxOutputTokensPerAttempt: 1200,
  maxAttempts: 2,
  maxWidgets: 8,
  wallClockMs: 20_000,
};
