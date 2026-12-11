import type { Effect, Receipt } from "./node.ts";

/** Host adapter for shelf: urls. http(s) is not called from the spike. */
export const SHELF: Record<string, string> = {
  "shelf:/books/river": "the river|june|a short book about a long river",
  "shelf:/books/lamp": "a lamp in the stacks|sam|light between the shelves",
};

export function hostDelay(): number {
  if (typeof window === "undefined") return 0;
  const raw = new URLSearchParams(window.location.search).get("delay");
  if (!raw) return 0;
  const ms = Number(raw);
  return Number.isFinite(ms) ? ms : 0;
}

export async function perform(effect: Effect): Promise<Receipt> {
  const ms = hostDelay();
  if (ms > 0) await new Promise((resolve) => setTimeout(resolve, ms));
  if (effect.kind !== "get") return { kind: "failed", reply: effect.reply, detail: "not handled" };
  const body = SHELF[effect.url];
  if (body === undefined) return { kind: "failed", reply: effect.reply, detail: "not found" };
  return { kind: "ok", reply: effect.reply, value: body };
}

export function sameEffect(left: Effect, right: Effect): boolean {
  return left.kind === right.kind && left.url === right.url && left.reply === right.reply;
}

/** Effects that are in next and were not already in previous. Structural equality. */
export function freshEffects(previous: Effect[], next: Effect[]): Effect[] {
  return next.filter((effect) => !previous.some((prior) => sameEffect(prior, effect)));
}
