import type { QueryRecord } from "../server/contract";

// One Embedded Metric Format line. The query text is not a field; callers pass the hash.
export const emfLine = (record: QueryRecord, nowMs: number = Date.now()): string =>
  JSON.stringify({
    _aws: {
      Timestamp: nowMs,
      CloudWatchMetrics: [
        {
          Namespace: "Junebug/Docs",
          Dimensions: [["modelId", "outcome"]],
          Metrics: [
            { Name: "attempts", Unit: "Count" },
            { Name: "totalMs", Unit: "Milliseconds" },
            { Name: "usdActual", Unit: "None" },
            { Name: "inputTokens", Unit: "Count" },
            { Name: "outputTokens", Unit: "Count" },
            { Name: "queryChars", Unit: "Count" },
          ],
        },
      ],
    },
    modelId: record.modelId,
    outcome: record.outcome,
    fallbackReason: record.fallbackReason,
    attempts: record.attempts,
    totalMs: record.totalMs,
    usdActual: record.usdActual,
    usdReserved: record.usdReserved,
    inputTokens: record.usage.inputTokens,
    outputTokens: record.usage.outputTokens,
    queryChars: record.queryChars,
    queryHash: record.queryHash,
    groundTruthCommit: record.groundTruthCommit,
    widgetKinds: record.widgetKinds,
    rejections: record.rejections,
    firstStatementMs: record.firstStatementMs,
  });
