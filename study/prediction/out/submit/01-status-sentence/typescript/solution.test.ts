import assert from "node:assert/strict";
import test from "node:test";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { statusText } from "./solution.ts";

function Status({ count }: { count: number }) {
  return createElement("p", null, statusText(count));
}

test("the empty shelf has its own sentence", () => {
  assert.equal(renderToStaticMarkup(createElement(Status, { count: 0 })), "<p>nothing on the shelf</p>");
});

test("one book and many books keep their sentences", () => {
  assert.equal(statusText(1), "1 book");
  assert.equal(statusText(4), "4 books");
});
