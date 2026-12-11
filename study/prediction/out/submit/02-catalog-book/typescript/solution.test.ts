import assert from "node:assert/strict";
import test from "node:test";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { titles } from "./solution.ts";

function Catalog() {
  return createElement("ul", null, titles().map((title) => createElement("li", { key: title }, title)));
}

test("the catalog lists moss", () => {
  const html = renderToStaticMarkup(createElement(Catalog));
  assert.ok(html.includes("<li>moss</li>"));
  assert.equal(titles().length, 5);
});
