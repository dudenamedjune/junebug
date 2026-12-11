import assert from "node:assert/strict";
import test from "node:test";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { queryHint } from "./solution.ts";

function QueryField() {
  return createElement("input", { placeholder: queryHint(), "aria-label": "query" });
}

test("the field hints find a book", () => {
  const html = renderToStaticMarkup(createElement(QueryField));
  assert.ok(html.includes('placeholder="find a book"'));
});
