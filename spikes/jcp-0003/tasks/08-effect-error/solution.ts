export type Save =
  | { kind: "saving" }
  | { kind: "failed"; detail: string }
  | { kind: "saved" };

export function afterHearing(state: Save, detail: string): Save {
  if (state.kind === "saving") return { kind: "failed", detail };
  return state;
}
