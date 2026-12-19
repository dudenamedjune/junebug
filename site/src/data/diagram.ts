import type { HostId } from "./adapters";

export type DiagramHost = {
  readonly id: HostId;
  readonly row: number;
  readonly tone: "ok" | "em";
  readonly detail: string;
};

export const DIAGRAM_HOSTS: readonly DiagramHost[] = [
  { id: "ts", row: 1, tone: "ok", detail: "verified, headless Chrome" },
  { id: "c", row: 2, tone: "ok", detail: "verified, Linux" },
  { id: "py", row: 3, tone: "ok", detail: "verified, Linux" },
  { id: "swift", row: 4, tone: "em", detail: "emitted" },
  { id: "kt", row: 5, tone: "em", detail: "emitted" },
];

export const DIAGRAM_LABEL =
  "One pure Junebug core compiles once and crosses a single ABI 2.0 boundary to five host bindings. ts, c, and py are verified on real runners. swift and kt are emitted, not yet run.";
