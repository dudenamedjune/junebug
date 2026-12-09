import { useState } from "react";

type Book = { id: string; title: string; author: string };
type Search = { query: string; selected: string };
type Action = { kind: "opening"; id: string } | { kind: "typing"; value: string };

const catalog: Book[] = [
  { id: "river", title: "the river", author: "june" },
  { id: "lamp", title: "a lamp in the stacks", author: "sam" },
  { id: "salt", title: "salt and paper", author: "june" },
  { id: "quiet", title: "quiet hours", author: "ada" },
];

function foundBooks(query: string): Book[] {
  const needle = query.trim().toLowerCase();
  return catalog.filter((book) => needle === "" || book.title.toLowerCase().includes(needle) || book.author.toLowerCase().includes(needle));
}

function statusLine(found: Book[]): string {
  if (found.length === 0) return "no books match";
  if (found.length === 1) return "1 book";
  return `${found.length} books`;
}

function titleOf(id: string): string {
  return catalog.find((book) => book.id === id)?.title ?? id;
}

function selectedLine(selected: string): string {
  return selected === "" ? "" : `selected: ${titleOf(selected)}`;
}

function update(state: Search, action: Action): Search {
  if (action.kind === "typing") return { ...state, query: action.value };
  return { ...state, selected: action.id };
}

export function SearchScreen() {
  const [state, setState] = useState<Search>({ query: "", selected: "" });
  const found = foundBooks(state.query);
  return (
    <div>
      <h1>shelf</h1>
      <input aria-label="query" value={state.query} placeholder="search books" onChange={(event) => setState(update(state, { kind: "typing", value: event.target.value }))} />
      <div>
        <small>{statusLine(found)}</small>
        <small>{selectedLine(state.selected)}</small>
      </div>
      <ul>
        {found.map((book) => (
          <li key={book.id}>
            <button type="button" onClick={() => setState(update(state, { kind: "opening", id: book.id }))}>{book.title}</button>
            <span>{book.author}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}
