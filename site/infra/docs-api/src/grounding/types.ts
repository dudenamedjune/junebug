export type RejectionCode =
  | "unknown-widget"
  | "bad-shape"
  | "raw-markup"
  | "unknown-cli"
  | "abi-mismatch"
  | "unknown-diagnostic"
  | "unshipped-feature"
  | "unverified-platform"
  | "ungrounded-citation"
  | "wrong-demo-output";

export type Rejection = {
  readonly code: RejectionCode;
  readonly widgetId: string;
  readonly detail: string;
};
