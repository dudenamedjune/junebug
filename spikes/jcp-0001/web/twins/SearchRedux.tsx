import { createSelector, createSlice, type PayloadAction } from "@reduxjs/toolkit";
import { useDispatch, useSelector } from "react-redux";

type Book = { id: string; title: string; author: string };
type SearchState = { query: string; selected: string };

const catalog: Book[] = [
  { id: "river", title: "the river", author: "june" },
  { id: "lamp", title: "a lamp in the stacks", author: "sam" },
  { id: "salt", title: "salt and paper", author: "june" },
  { id: "quiet", title: "quiet hours", author: "ada" },
];

const search = createSlice({
  name: "search",
  initialState: { query: "", selected: "" } satisfies SearchState,
  reducers: {
    setQuery(state, action: PayloadAction<string>) {
      state.query = action.payload;
    },
    openBook(state, action: PayloadAction<string>) {
      state.selected = action.payload;
    },
  },
});

const { setQuery, openBook } = search.actions;

const selectFound = createSelector(
  (root: { search: SearchState }) => root.search.query,
  (query) => {
    const needle = query.trim().toLowerCase();
    return catalog.filter((book) => needle === "" || book.title.toLowerCase().includes(needle) || book.author.toLowerCase().includes(needle));
  },
);

export function SearchScreen() {
  const query = useSelector((root: { search: SearchState }) => root.search.query);
  const selected = useSelector((root: { search: SearchState }) => root.search.selected);
  const found = useSelector(selectFound);
  const send = useDispatch();
  const status = found.length === 0 ? "no books match" : found.length === 1 ? "1 book" : `${found.length} books`;
  const chosen = catalog.find((book) => book.id === selected);
  return (
    <div>
      <h1>shelf</h1>
      <input aria-label="query" value={query} placeholder="search books" onChange={(event) => send(setQuery(event.target.value))} />
      <p>{status}</p>
      <p>{chosen ? `selected: ${chosen.title}` : ""}</p>
      <ul>
        {found.map((book) => (
          <li key={book.id}>
            <button type="button" onClick={() => send(openBook(book.id))}>{book.title}</button>
            <span>{book.author}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}
