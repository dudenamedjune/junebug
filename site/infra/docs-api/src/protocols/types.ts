import type { Draft } from "../catalog/spec";

export type ProtocolName = "a2ui" | "openui";

export type ProtocolError = {
  readonly layer: "transport" | "protocol";
  readonly code: string;
  readonly detail: string;
};

export type Snapshot = {
  readonly drafts: readonly Draft[];
  readonly errors: readonly ProtocolError[];
  readonly complete: boolean;
};

// One model response. push takes the next chunk; end means the host closed the stream.
export type ProtocolStream = {
  readonly push: (chunk: string) => Snapshot;
  readonly end: () => Snapshot;
};

export type ProtocolAdapter = {
  readonly name: ProtocolName;
  readonly open: () => ProtocolStream;
};
