import type { Node, Row } from "./node.ts";

/** Hand-lowering of screens/search.jb. */

export type Book = { id: string; title: string; author: string };

export type Search = { query: string; selected: string };

export type SearchAction = { kind: "typing"; field: string; value: string } | { kind: "opening"; id: string };

export const catalog: Book[] = [
  { id: "river", title: "the river", author: "june" },
  { id: "lamp", title: "a lamp in the stacks", author: "sam" },
  { id: "salt", title: "salt and paper", author: "june" },
  { id: "quiet", title: "quiet hours", author: "ada" },
];

export function start(): Search {
  return { query: "", selected: "" };
}

export function matches(query: string): Book[] {
  const needle = query.trim().toLowerCase();
  return catalog.filter(
    (book) =>
      needle === "" ||
      book.title.toLowerCase().includes(needle) ||
      book.author.toLowerCase().includes(needle),
  );
}

export function row(book: Book): Row<SearchAction> {
  return { key: book.id, title: book.title, subtitle: book.author, action: { kind: "opening", id: book.id } };
}

export function statusLine(found: Book[]): string {
  if (found.length === 0) return "no books match";
  if (found.length === 1) return "1 book";
  return `${found.length} books`;
}

export function titleOf(id: string): string {
  return catalog.find((book) => book.id === id)?.title ?? id;
}

export function selectedLine(state: Search): string {
  if (state.selected === "") return "";
  return `selected: ${titleOf(state.selected)}`;
}

export function view(state: Search): Node<SearchAction> {
  const found = matches(state.query);
  return {
    kind: "stack",
    axis: "down",
    children: [
      { kind: "text", value: "shelf", role: "title" },
      { kind: "field", field: "query", value: state.query, hint: "search books" },
      {
        kind: "stack",
        axis: "beside",
        children: [
          { kind: "text", value: statusLine(found), role: "smallPrint" },
          { kind: "text", value: selectedLine(state), role: "body" },
        ],
      },
      { kind: "scrolling", child: { kind: "list", rows: found.map(row) } },
    ],
  };
}

export function update(state: Search, action: SearchAction): Search {
  switch (action.kind) {
    case "typing":
      if (action.field === "query") return { ...state, query: action.value };
      return state;
    case "opening":
      return { ...state, selected: action.id };
  }
}
