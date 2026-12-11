import { useState } from "react";

const catalog = [
  { id: "river", title: "the river", author: "june" },
  { id: "lamp", title: "a lamp in the stacks", author: "sam" },
  { id: "salt", title: "salt and paper", author: "june" },
  { id: "quiet", title: "quiet hours", author: "ada" },
];

export function SearchScreen() {
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState("");
  const needle = query.trim().toLowerCase();
  const found = catalog.filter((book) => needle === "" || book.title.toLowerCase().includes(needle) || book.author.toLowerCase().includes(needle));
  const status = found.length === 0 ? "no books match" : found.length === 1 ? "1 book" : `${found.length} books`;
  const chosen = catalog.find((book) => book.id === selected);
  return (
    <div>
      <h1>shelf</h1>
      <input aria-label="query" value={query} placeholder="search books" onChange={(event) => setQuery(event.target.value)} />
      <p>{status}</p>
      <p>{chosen ? `selected: ${chosen.title}` : ""}</p>
      <ul>
        {found.map((book) => (
          <li key={book.id}>
            <button type="button" onClick={() => setSelected(book.id)}>{book.title}</button>
            <span>{book.author}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}
