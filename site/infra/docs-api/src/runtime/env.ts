import { isWidgetKind, type WidgetKind } from "../catalog/spec";
import type { ModelPricing, RateLimit } from "../server/contract";

export type RuntimeEnv = {
  readonly tableName: string;
  readonly killSwitchParameter: string;
  readonly modelId: string;
  readonly pricing: ModelPricing;
  readonly monthlyCeilingUsd: number;
  readonly dailyCeilingUsd: number;
  readonly perIp: readonly RateLimit[];
  readonly enabledWidgets: readonly WidgetKind[];
  readonly region: string;
};

const required = (env: NodeJS.ProcessEnv, key: string): string => {
  const value = env[key];
  if (typeof value === "string" && value.length > 0) {
    return value;
  }
  throw new Error(`runtime env: ${key} is required`);
};

const positive = (env: NodeJS.ProcessEnv, key: string): number => {
  const parsed = Number(required(env, key));
  if (Number.isFinite(parsed) && parsed > 0) {
    return parsed;
  }
  throw new Error(`runtime env: ${key} must be a number > 0`);
};

const isRate = (value: unknown): value is RateLimit => {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  const record = value as Readonly<Record<string, unknown>>;
  return Number.isInteger(record.limit) && Number(record.limit) > 0 && Number.isInteger(record.windowSeconds) && Number(record.windowSeconds) > 0;
};

const windows = (raw: string): readonly RateLimit[] => {
  const parsed: unknown = JSON.parse(raw);
  if (!Array.isArray(parsed) || parsed.length === 0 || !parsed.every(isRate)) {
    throw new Error("runtime env: PER_IP must be a non-empty JSON array of {limit, windowSeconds}");
  }
  return parsed.map((item) => ({ limit: item.limit, windowSeconds: item.windowSeconds }));
};

const widgets = (csv: string): readonly WidgetKind[] => {
  const names = csv.split(",").map((item) => item.trim()).filter((item) => item.length > 0);
  const unknown = names.find((name) => !isWidgetKind(name));
  if (unknown !== undefined) {
    throw new Error(`runtime env: unknown widget ${unknown}`);
  }
  return names.filter(isWidgetKind);
};

export const parseRuntimeEnv = (env: NodeJS.ProcessEnv): RuntimeEnv => ({
  tableName: required(env, "TABLE_NAME"),
  killSwitchParameter: required(env, "KILL_SWITCH_PARAMETER"),
  modelId: required(env, "MODEL_ID"),
  pricing: { inputUsdPerMTok: positive(env, "INPUT_USD_PER_MTOK"), outputUsdPerMTok: positive(env, "OUTPUT_USD_PER_MTOK") },
  monthlyCeilingUsd: positive(env, "MONTHLY_CEILING_USD"),
  dailyCeilingUsd: positive(env, "DAILY_CEILING_USD"),
  perIp: windows(required(env, "PER_IP")),
  enabledWidgets: widgets(required(env, "ENABLED_WIDGETS")),
  region: required(env, "AWS_REGION"),
});
