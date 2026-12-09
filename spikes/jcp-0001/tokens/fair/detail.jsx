import { useEffect, useState } from "react";

type Status = { kind: "loading" } | { kind: "failed"; detail: string } | { kind: "ready" };
type Detail = { bookId: string; title: string; author: string; summary: string; status: Status };
type Reply = "book";
type Receipt = { kind: "ok"; reply: Reply; value: string } | { kind: "failed"; reply: Reply; detail: string };
type Action = { kind: "retrying" } | { kind: "goingBack" } | { kind: "hearing"; receipt: Receipt };
type Effect = { kind: "get"; url: string; reply: Reply };

function start(bookId: string): Detail {
  return { bookId, title: "", author: "", summary: "", status: { kind: "loading" } };
}

function request(state: Detail): Effect[] {
  if (state.status.kind !== "loading") return [];
  return [{ kind: "get", url: `shelf:/books/${state.bookId}`, reply: "book" }];
}

function piece(body: string, index: number): string {
  return body.split("|")[index] ?? "";
}

function loaded(state: Detail, body: string): Detail {
  return { bookId: state.bookId, title: piece(body, 0), author: piece(body, 1), summary: piece(body, 2), status: { kind: "ready" } };
}

function cover(state: Detail): string {
  return `shelf:/books/${state.bookId}/cover`;
}

function update(state: Detail, action: Action): Detail {
  if (action.kind === "retrying") return start("river");
  if (action.kind === "goingBack") return state;
  if (state.status.kind !== "loading" || action.kind !== "hearing") return state;
  if (action.receipt.kind === "ok") return loaded(state, action.receipt.value);
  return { ...state, status: { kind: "failed", detail: action.receipt.detail } };
}

export function DetailScreen({ bookId, load }: { bookId: string; load: (url: string) => Promise<string> }) {
  const [state, setState] = useState<Detail>(() => start(bookId));
  const url = request(state)[0]?.url ?? "";
  useEffect(() => {
    if (url === "") return;
    load(url).then(
      (body) => setState((current) => update(current, { kind: "hearing", receipt: { kind: "ok", reply: "book", value: body } })),
      (reason) => setState((current) => update(current, { kind: "hearing", receipt: { kind: "failed", reply: "book", detail: String(reason) } })),
    );
  }, [url, load]);
  if (state.status.kind === "loading") return <p role="progressbar">loading the book</p>;
  if (state.status.kind === "failed") {
    return (
      <div>
        <h1>could not load the book</h1>
        <p role="alert">{state.status.detail}</p>
        <button type="button" onClick={() => setState(update(state, { kind: "retrying" }))}>retry</button>
      </div>
    );
  }
  return (
    <article>
      <img alt={state.title} src={cover(state)} />
      <h1>{state.title}</h1>
      <p>{state.author}</p>
      <hr />
      <p>{state.summary}</p>
      <a href="#search" onClick={(event) => { event.preventDefault(); setState(update(state, { kind: "goingBack" })); }}>back to the shelf</a>
    </article>
  );
}
