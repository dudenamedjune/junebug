import type { HostId } from "./adapters";

export type DiagramHost = {
  readonly id: HostId;
  readonly row: number;
  readonly tone: "ok" | "em";
  readonly detail: string;
  readonly top: string;
};

export const DIAGRAM_HOSTS: readonly DiagramHost[] = [
  { id: "ts", row: 1, tone: "ok", detail: "verified, headless Chrome", top: "10%" },
  { id: "c", row: 2, tone: "ok", detail: "verified, Linux", top: "30%" },
  { id: "py", row: 3, tone: "ok", detail: "verified, Linux", top: "50%" },
  { id: "swift", row: 4, tone: "em", detail: "emitted", top: "70%" },
  { id: "kt", row: 5, tone: "em", detail: "emitted", top: "90%" },
];

export const DIAGRAM_LABEL =
  "One pure Junebug core compiles once and crosses a single ABI 1.0 boundary to five host bindings. ts, c, and py are verified on real runners. swift and kt are emitted, not yet run.";
