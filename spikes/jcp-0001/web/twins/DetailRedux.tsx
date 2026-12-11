import { createAsyncThunk, createSlice, type ThunkDispatch, type UnknownAction } from "@reduxjs/toolkit";
import { useEffect } from "react";
import { useDispatch, useSelector } from "react-redux";

type Book = { title: string; author: string; summary: string };
type DetailState = { status: "loading" | "failed" | "ready"; error: string; book: Book | null; attempt: number };

const loadBook = createAsyncThunk("detail/load", async (bookId: string, api) => {
  const load = api.extra as (id: string) => Promise<string>;
  const [title, author, summary] = (await load(bookId)).split("|");
  return { title, author, summary };
});

const detail = createSlice({
  name: "detail",
  initialState: { status: "loading", error: "", book: null, attempt: 0 } as DetailState,
  reducers: {
    retry(state) {
      state.status = "loading";
      state.error = "";
      state.attempt += 1;
    },
  },
  extraReducers(builder) {
    builder
      .addCase(loadBook.pending, (state) => {
        state.status = "loading";
      })
      .addCase(loadBook.fulfilled, (state, action) => {
        state.status = "ready";
        state.book = action.payload;
      })
      .addCase(loadBook.rejected, (state, action) => {
        state.status = "failed";
        state.error = action.error.message ?? "not found";
      });
  },
});

export function DetailScreen({ bookId }: { bookId: string }) {
  const state = useSelector((root: { detail: DetailState }) => root.detail);
  const send = useDispatch<ThunkDispatch<{ detail: DetailState }, unknown, UnknownAction>>();
  useEffect(() => {
    void send(loadBook(bookId));
  }, [bookId, send, state.attempt]);
  if (state.status === "loading") return <p role="progressbar">loading the book</p>;
  if (state.status === "failed") {
    return (
      <div>
        <h1>could not load the book</h1>
        <p role="alert">{state.error}</p>
        <button type="button" onClick={() => send(detail.actions.retry())}>retry</button>
      </div>
    );
  }
  return (
    <article>
      <img alt={state.book?.title} src={`shelf:/books/${bookId}/cover`} />
      <h1>{state.book?.title}</h1>
      <p>{state.book?.author}</p>
      <hr />
      <p>{state.book?.summary}</p>
      <a href="#search">back to the shelf</a>
    </article>
  );
}
