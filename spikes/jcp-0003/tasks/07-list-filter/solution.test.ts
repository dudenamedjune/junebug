import assert from "node:assert/strict";
import test from "node:test";
import { kept } from "./solution.ts";

const books = [{ title: "The River" }, { title: "A Lamp" }, { title: "Salt" }];

test("the query keeps matching titles, ignoring case", () => {
  assert.deepEqual(kept(books, "RIVER").map((book) => book.title), ["The River"]);
});

test("a blank query keeps every book", () => {
  assert.equal(kept(books, "").length, 3);
});
