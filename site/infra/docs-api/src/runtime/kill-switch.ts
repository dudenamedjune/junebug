import { GetParameterCommand } from "@aws-sdk/client-ssm";
import { cell } from "../host/cell";

const FRESH_MS = 30_000;

export type KillSwitch = { readonly enabled: (nowMs: number) => Promise<boolean> };

export type KillSwitchDeps = {
  readonly send: (command: GetParameterCommand) => Promise<{ readonly Parameter?: { readonly Value?: string } }>;
  readonly name: string;
};

type Cache = { readonly value: boolean; readonly at: number };

const remembered = (hit: Cache | null, nowMs: number): boolean | null => (hit !== null && nowMs - hit.at < FRESH_MS ? hit.value : null);

const readEnabled = async (deps: KillSwitchDeps, cache: ReturnType<typeof cell<Cache | null>>, nowMs: number): Promise<boolean> => {
  try {
    const output = await deps.send(new GetParameterCommand({ Name: deps.name }));
    const value = output.Parameter?.Value === "true";
    cache.put({ value, at: nowMs });
    return value;
  } catch {
    cache.put({ value: false, at: nowMs });
    return false;
  }
};

export const ssmKillSwitch = (deps: KillSwitchDeps): KillSwitch => {
  const cache = cell<Cache | null>(null);
  return {
    enabled: async (nowMs) => {
      const hit = remembered(cache.read(), nowMs);
      return hit === null ? readEnabled(deps, cache, nowMs) : hit;
    },
  };
};
