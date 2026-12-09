import type { Effect, Node, Receipt } from "./node.ts";

/**
 * Hand-lowering of screens/detail.jb.
 * The ready title is the phrase `the title, as the title` on screens/detail.jb line 63.
 */
export const READY_TITLE = { file: "screens/detail.jb", line: 63 };

export type Status = { kind: "loading" } | { kind: "failed"; detail: string } | { kind: "ready" };

export type Detail = {
  bookId: string;
  title: string;
  author: string;
  summary: string;
  status: Status;
};

export type DetailAction =
  | { kind: "retrying" }
  | { kind: "goingBack" }
  | { kind: "hearing"; receipt: Receipt };

let crashFlag = false;

export function setCrashForTest(value: boolean): void {
  crashFlag = value;
}

function crashRequested(): boolean {
  if (crashFlag) return true;
  if (typeof window === "undefined") return false;
  return new URLSearchParams(window.location.search).get("crash") === "1";
}

export function crashNow(): never {
  const error = new Error("forced crash") as Error & { jb?: string };
  error.jb = `${READY_TITLE.file}:${READY_TITLE.line}`;
  throw error;
}

export function start(bookId: string): Detail {
  return { bookId, title: "", author: "", summary: "", status: { kind: "loading" } };
}

export function request(state: Detail): Effect[] {
  if (state.status.kind !== "loading") return [];
  return [{ kind: "get", url: `shelf:/books/${state.bookId}`, reply: "book" }];
}

export function piece(body: string, index: number): string {
  return body.split("|")[index] ?? "";
}

export function loaded(state: Detail, body: string): Detail {
  return {
    bookId: state.bookId,
    title: piece(body, 0),
    author: piece(body, 1),
    summary: piece(body, 2),
    status: { kind: "ready" },
  };
}

export function update(state: Detail, action: DetailAction): Detail {
  switch (action.kind) {
    case "retrying":
      return start("river");
    case "goingBack":
      return state;
    case "hearing":
      if (state.status.kind !== "loading") return state;
      if (action.receipt.kind === "ok") return loaded(state, action.receipt.value);
      return { ...state, status: { kind: "failed", detail: action.receipt.detail } };
  }
}

export function loadingView(): Node<DetailAction> {
  return {
    kind: "stack",
    axis: "down",
    children: [
      { kind: "waiting", text: "loading" },
      { kind: "text", value: "loading the book", role: "smallPrint" },
    ],
  };
}

export function failedView(detail: string): Node<DetailAction> {
  return {
    kind: "stack",
    axis: "down",
    children: [
      { kind: "text", value: "could not load the book", role: "title" },
      { kind: "text", value: detail, role: "error" },
      { kind: "button", label: "retry", enabled: true, action: { kind: "retrying" } },
    ],
  };
}

export function readyView(state: Detail): Node<DetailAction> {
  // jb:screens/detail.jb:63
  if (crashRequested()) crashNow();
  return {
    kind: "scrolling",
    child: {
      kind: "stack",
      axis: "down",
      children: [
        { kind: "picture", source: `shelf:/books/${state.bookId}/cover`, description: state.title },
        { kind: "text", value: state.title, role: "title" },
        { kind: "text", value: state.author, role: "body" },
        { kind: "rule" },
        { kind: "text", value: state.summary, role: "body" },
        { kind: "link", label: "back to the shelf", action: { kind: "goingBack" } },
      ],
    },
  };
}

export function view(state: Detail): Node<DetailAction> {
  switch (state.status.kind) {
    case "loading":
      return loadingView();
    case "failed":
      return failedView(state.status.detail);
    case "ready":
      return readyView(state);
  }
}
