import { TransactWriteItemsCommand } from "@aws-sdk/client-dynamodb";
import type { RateLimit } from "../server/contract";

const HOUR_SECONDS = 60 * 60;

export type RateLimiter = { readonly admit: (rateKey: string, nowMs: number) => Promise<boolean> };

export type RateLimitDeps = {
  readonly send: (command: TransactWriteItemsCommand) => Promise<unknown>;
  readonly tableName: string;
  readonly windows: readonly RateLimit[];
};

const isRecord = (value: unknown): value is Readonly<Record<string, unknown>> => typeof value === "object" && value !== null;

const reasonsOf = (error: unknown): readonly unknown[] => {
  if (!isRecord(error) || error.name !== "TransactionCanceledException" || !Array.isArray(error.CancellationReasons)) {
    return [];
  }
  return error.CancellationReasons;
};

const isConditionalCancel = (error: unknown): boolean => reasonsOf(error).some((reason) => isRecord(reason) && reason.Code === "ConditionalCheckFailed");

const windowStart = (nowMs: number, windowSeconds: number): number => Math.floor(nowMs / 1000 / windowSeconds) * windowSeconds;

const admit = async (deps: RateLimitDeps, rateKey: string, nowMs: number): Promise<boolean> => {
  try {
    await deps.send(
      new TransactWriteItemsCommand({
        TransactItems: deps.windows.map((window) => {
          const start = windowStart(nowMs, window.windowSeconds);
          return {
            Update: {
              TableName: deps.tableName,
              Key: { pk: { S: `rate#${rateKey}#${window.windowSeconds}#${start}` } },
              UpdateExpression: "ADD #count :one SET expiresAt = if_not_exists(expiresAt, :ttl)",
              ConditionExpression: "attribute_not_exists(#count) OR #count < :limit",
              ExpressionAttributeNames: { "#count": "count" },
              ExpressionAttributeValues: {
                ":one": { N: "1" },
                ":ttl": { N: String(start + window.windowSeconds + HOUR_SECONDS) },
                ":limit": { N: String(window.limit) },
              },
            },
          };
        }),
      }),
    );
    return true;
  } catch (error) {
    if (isConditionalCancel(error)) {
      return false;
    }
    throw error;
  }
};

export const dynamoRateLimiter = (deps: RateLimitDeps): RateLimiter => ({
  admit: (rateKey, nowMs) => admit(deps, rateKey, nowMs),
});
