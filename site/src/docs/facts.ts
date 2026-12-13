// The only ground truth the browser carries: a commit, the ABI numbers, four expected outputs, four verified host rows.
// Everything else (CLI grammar, diagnostic codes, quotable sentence hashes) stays on the server.
import facts from "./generated/client-facts.json";
import manifest from "./generated/fallback-manifest.json";
import type { DemoId, HostLang } from "./spec";

export type FallbackEntry = {
  readonly id: string;
  readonly prompt: string;
  readonly statements: readonly string[];
};

const readRecord = (value: unknown): Readonly<Record<string, unknown>> | null => {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    return null;
  }
  return value as Readonly<Record<string, unknown>>;
};

const readEntry = (value: unknown): FallbackEntry | null => {
  const record = readRecord(value);
  if (record === null) {
    return null;
  }
  const id = record.id;
  const prompt = record.prompt;
  const statements = record.statements;
  if (typeof id !== "string" || typeof prompt !== "string" || !Array.isArray(statements)) {
    return null;
  }
  if (!statements.every((line) => typeof line === "string")) {
    return null;
  }
  return { id, prompt, statements: statements.filter((line): line is string => typeof line === "string") };
};

const mustEntry = (value: unknown): FallbackEntry => {
  const entry = readEntry(value);
  if (entry === null) {
    throw new Error("fallback manifest entry is malformed");
  }
  return entry;
};

// Offline articles and the ABI numbers are published together. A mismatched commit is stale ground truth.
const sameCommit = (manifestCommit: string, factsCommit: string): string => {
  if (manifestCommit === factsCommit) {
    return factsCommit;
  }
  throw new Error(`fallback manifest commit ${manifestCommit} does not match client facts ${factsCommit}`);
};

export const GROUND_TRUTH_COMMIT: string = sameCommit(manifest.commit, facts.commit);

export const FALLBACK_ENTRIES: readonly FallbackEntry[] = manifest.entries.map(mustEntry);

export const fallbackById = (id: string): FallbackEntry | null =>
  FALLBACK_ENTRIES.find((entry) => entry.id === id) ?? null;

export const isKnownIntent = (id: string): boolean => FALLBACK_ENTRIES.some((entry) => entry.id === id);

// tools/codegen/src/host.rs, rt_more.c JB_EVENT_MAX and JB_STATE_CAP.
export const HOST_ABI_SUMMARY: Readonly<{ major: number; minor: number; eventBufCapBytes: number; retainedStateCapBytesPerSide: number }> = facts.abi;

// examples/*/expected.txt, and site/demos/pq-browser.jb prints "pq ok".
export const DEMO_EXPECTED: Readonly<Record<DemoId, string>> = facts.demoExpected;

// Real runners at ad042948 (docs/abi/v1-freeze.md "Verified platforms"): hosts/web/verify.mjs (headless Chromium), hosts/web/screen-proof.mjs (Playwright Chromium and WebKit), hosts/c/verify.sh and hosts/python/verify.py (Linux native).
export const VERIFIED_HOSTS: readonly { readonly lang: HostLang; readonly platform: string; readonly proof: string }[] = [
  { lang: "ts", platform: "headless Chromium", proof: "hosts/web/verify.mjs" },
  { lang: "ts", platform: "headless WebKit", proof: "hosts/web/screen-proof.mjs" },
  { lang: "c", platform: "Linux native", proof: "hosts/c/verify.sh" },
  { lang: "py", platform: "Linux native", proof: "hosts/python/verify.py" },
];
