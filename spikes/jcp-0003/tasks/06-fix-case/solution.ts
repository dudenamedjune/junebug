export type Save =
  | { kind: "saving" }
  | { kind: "failed"; detail: string }
  | { kind: "saved" };

export function label(state: Save): string {
  if (state.kind === "saving") return "saving";
  if (state.kind === "failed") return state.detail;
  return "saved";
}
