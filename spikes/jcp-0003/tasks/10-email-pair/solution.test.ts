import assert from "node:assert/strict";
import test from "node:test";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { emailError, emailOk } from "./solution.ts";

function ErrorLine({ submitted, email }: { submitted: boolean; email: string }) {
  return createElement("p", null, emailError(submitted, email));
}

test("a shelf address is ok", () => {
  assert.equal(emailOk("ada@shelf.test"), true);
  assert.equal(emailOk("ada@example.test"), false);
});

test("a rejected email shows the shelf sentence", () => {
  const html = renderToStaticMarkup(createElement(ErrorLine, { submitted: true, email: "ada@example.test" }));
  assert.equal(html, "<p>use a shelf address</p>");
});
