import { TransactWriteItemsCommand, type TransactWriteItemsCommandInput } from "@aws-sdk/client-dynamodb";
import type { SpendLedger } from "../server/contract";

export const MICROS_PER_USD = 1_000_000;
export const micros = (usd: number): number => Math.ceil(usd * MICROS_PER_USD);

const MONTH_GRACE_SECONDS = 40 * 24 * 60 * 60;
const DAY_GRACE_SECONDS = 3 * 24 * 60 * 60;

export type LedgerDeps = {
  readonly send: (command: TransactWriteItemsCommand) => Promise<unknown>;
  readonly tableName: string;
  readonly monthlyCeilingUsd: number;
  readonly dailyCeilingUsd: number;
  readonly now: () => number;
};

type TransactItem = NonNullable<TransactWriteItemsCommandInput["TransactItems"]>[number];

const isRecord = (value: unknown): value is Readonly<Record<string, unknown>> => typeof value === "object" && value !== null;

const pad = (value: number): string => String(value).padStart(2, "0");

const monthKey = (nowMs: number): string => {
  const date = new Date(nowMs);
  return `spend#month#${date.getUTCFullYear()}-${pad(date.getUTCMonth() + 1)}`;
};

const dayKey = (nowMs: number): string => {
  const date = new Date(nowMs);
  return `spend#day#${date.getUTCFullYear()}-${pad(date.getUTCMonth() + 1)}-${pad(date.getUTCDate())}`;
};

const monthTtl = (nowMs: number): number => {
  const date = new Date(nowMs);
  return Math.floor(Date.UTC(date.getUTCFullYear(), date.getUTCMonth() + 1, 1) / 1000) + MONTH_GRACE_SECONDS;
};

const dayTtl = (nowMs: number): number => {
  const date = new Date(nowMs);
  return Math.floor(Date.UTC(date.getUTCFullYear(), date.getUTCMonth(), date.getUTCDate() + 1) / 1000) + DAY_GRACE_SECONDS;
};

const reasonsOf = (error: unknown): readonly unknown[] => {
  if (!isRecord(error) || error.name !== "TransactionCanceledException" || !Array.isArray(error.CancellationReasons)) {
    return [];
  }
  return error.CancellationReasons;
};

const isConditionalCancel = (error: unknown): boolean => reasonsOf(error).some((reason) => isRecord(reason) && reason.Code === "ConditionalCheckFailed");

const reserveItem = (tableName: string, pk: string, amount: number, ceiling: number, ttl: number): TransactItem => ({
  Update: {
    TableName: tableName,
    Key: { pk: { S: pk } },
    UpdateExpression: "ADD committedMicros :r SET expiresAt = if_not_exists(expiresAt, :ttl)",
    ConditionExpression: "attribute_not_exists(committedMicros) OR committedMicros <= :limit",
    ExpressionAttributeValues: {
      ":r": { N: String(amount) },
      ":ttl": { N: String(ttl) },
      ":limit": { N: String(ceiling - amount) },
    },
  },
});

const settleItem = (tableName: string, pk: string, delta: number, actual: number): TransactItem => ({
  Update: {
    TableName: tableName,
    Key: { pk: { S: pk } },
    UpdateExpression: "ADD committedMicros :delta, spentMicros :actual",
    ExpressionAttributeValues: {
      ":delta": { N: String(delta) },
      ":actual": { N: String(actual) },
    },
  },
});

const reserve = async (deps: LedgerDeps, usd: number): Promise<boolean> => {
  const amount = micros(usd);
  const monthly = micros(deps.monthlyCeilingUsd);
  const daily = micros(deps.dailyCeilingUsd);
  if (amount > monthly || amount > daily) {
    return false;
  }
  const nowMs = deps.now();
  try {
    await deps.send(
      new TransactWriteItemsCommand({
        TransactItems: [
          reserveItem(deps.tableName, monthKey(nowMs), amount, monthly, monthTtl(nowMs)),
          reserveItem(deps.tableName, dayKey(nowMs), amount, daily, dayTtl(nowMs)),
        ],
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

const settle = async (deps: LedgerDeps, reservedUsd: number, actualUsd: number): Promise<void> => {
  const delta = micros(actualUsd) - micros(reservedUsd);
  const actual = micros(actualUsd);
  const nowMs = deps.now();
  await deps.send(
    new TransactWriteItemsCommand({
      TransactItems: [
        settleItem(deps.tableName, monthKey(nowMs), delta, actual),
        settleItem(deps.tableName, dayKey(nowMs), delta, actual),
      ],
    }),
  );
};

export const dynamoLedger = (deps: LedgerDeps): SpendLedger => ({
  reserve: (usd) => reserve(deps, usd),
  settle: (reservedUsd, actualUsd) => settle(deps, reservedUsd, actualUsd),
});
