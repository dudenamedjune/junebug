import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { READY_TITLE, request, setCrashForTest, start as startDetail, update as updateDetail, view as viewDetail } from "./detail.ts";
import { start as startJoin, update as updateJoin, view as viewJoin } from "./join.ts";
import type { Node } from "./node.ts";
import { KINDS } from "./node.ts";
import { start as startSearch, update as updateSearch, view as viewSearch } from "./search.ts";
import { freshEffects } from "./shelf.ts";

function textOf<A>(node: Node<A>): string[] {
  switch (node.kind) {
    case "text":
      return node.value === "" ? [] : [`${node.role}:${node.value}`];
    case "stack":
      return node.children.flatMap(textOf);
    case "scrolling":
      return textOf(node.child);
    case "list":
      return node.rows.flatMap((row) => [`row:${row.title}`, `by:${row.subtitle}`]);
    case "button":
      return [`button:${node.label}`];
    case "field":
      return [`field:${node.field}=${node.value}`];
    case "picture":
      return [`picture:${node.description}`];
    case "waiting":
      return [`waiting:${node.text}`];
    case "switch":
      return [`switch:${node.label}=${node.value}`];
    case "link":
      return [`link:${node.label}`];
    case "rule":
      return ["rule"];
    case "gap":
      return [];
  }
}

function kinds<A>(node: Node<A>, into = new Set<string>()): Set<string> {
  into.add(node.kind);
  if (node.kind === "stack") node.children.forEach((child) => kinds(child, into));
  if (node.kind === "scrolling") kinds(node.child, into);
  if (node.kind === "list") into.add("button");
  return into;
}

test("join shows errors only after submit, then a confirmation", () => {
  let state = startJoin();
  assert.deepEqual(textOf(viewJoin(state)).filter((line) => line.startsWith("error")), []);
  state = updateJoin(state, { kind: "submitting" });
  assert.deepEqual(textOf(viewJoin(state)), [
    "title:join the shelf",
    "label:name",
    "field:name=",
    "error:name is required",
    "label:email",
    "field:email=",
    "error:email needs an @ and a dot",
    "switch:write to me=false",
    "button:join",
  ]);
  state = updateJoin(state, { kind: "typing", field: "name", value: "ada" });
  state = updateJoin(state, { kind: "typing", field: "email", value: "not-an-email" });
  assert.ok(textOf(viewJoin(state)).includes("error:email needs an @ and a dot"));
  state = updateJoin(state, { kind: "typing", field: "email", value: "ada@shelf.test" });
  state = updateJoin(state, { kind: "switching", field: "news", value: true });
  assert.deepEqual(textOf(viewJoin(state)), [
    "title:you are on the list",
    "body:ada",
    "smallPrint:we will write to you",
  ]);
});

test("search filters, reports a count, and selects by title", () => {
  let state = startSearch();
  assert.equal(textOf(viewSearch(state)).filter((line) => line.startsWith("row:")).length, 4);
  assert.ok(textOf(viewSearch(state)).includes("smallPrint:4 books"));
  state = updateSearch(state, { kind: "typing", field: "query", value: "river" });
  assert.deepEqual(
    textOf(viewSearch(state)).filter((line) => line.startsWith("row:")),
    ["row:the river"],
  );
  assert.ok(textOf(viewSearch(state)).includes("smallPrint:1 book"));
  state = updateSearch(state, { kind: "typing", field: "query", value: "zzzz" });
  assert.ok(textOf(viewSearch(state)).includes("smallPrint:no books match"));
  state = updateSearch(state, { kind: "typing", field: "query", value: "lamp" });
  state = updateSearch(state, { kind: "opening", id: "lamp" });
  assert.ok(textOf(viewSearch(state)).includes("body:selected: a lamp in the stacks"));
});

test("detail loads from a receipt, fails, and retry asks for the river", () => {
  let state = startDetail("river");
  assert.deepEqual(request(state), [{ kind: "get", url: "shelf:/books/river", reply: "book" }]);
  assert.ok(textOf(viewDetail(state)).includes("waiting:loading"));
  state = updateDetail(state, {
    kind: "hearing",
    receipt: { kind: "ok", reply: "book", value: "the river|june|a short book about a long river" },
  });
  assert.deepEqual(request(state), []);
  assert.deepEqual(textOf(viewDetail(state)), [
    "picture:the river",
    "title:the river",
    "body:june",
    "rule",
    "body:a short book about a long river",
    "link:back to the shelf",
  ]);
  let missing = startDetail("missing");
  missing = updateDetail(missing, { kind: "hearing", receipt: { kind: "failed", reply: "book", detail: "not found" } });
  assert.ok(textOf(viewDetail(missing)).includes("error:not found"));
  assert.deepEqual(request(missing), []);
  missing = updateDetail(missing, { kind: "retrying" });
  assert.equal(missing.bookId, "river");
  assert.deepEqual(request(missing), [{ kind: "get", url: "shelf:/books/river", reply: "book" }]);
});

test("an effect that is still in the list is not started again", () => {
  const effect = { kind: "get" as const, url: "shelf:/books/river", reply: "book" };
  assert.equal(freshEffects([effect], [effect]).length, 0);
  assert.equal(freshEffects([], [effect]).length, 1);
  assert.equal(freshEffects([effect], []).length, 0);
});

test("a forced crash names the title line in detail.jb", () => {
  const source = readFileSync(new URL("../../screens/detail.jb", import.meta.url), "utf8");
  const line = source.split("\n").findIndex((item) => item.includes("the title, as the title")) + 1;
  assert.equal(line, READY_TITLE.line);
  setCrashForTest(true);
  try {
    const ready = updateDetail(startDetail("river"), {
      kind: "hearing",
      receipt: { kind: "ok", reply: "book", value: "the river|june|a short book" },
    });
    assert.throws(() => viewDetail(ready), (error: unknown) => {
      assert.equal((error as Error & { jb?: string }).jb, `${READY_TITLE.file}:${READY_TITLE.line}`);
      return true;
    });
  } finally {
    setCrashForTest(false);
  }
});

test("the three screens together use every node kind", () => {
  const used = new Set<string>();
  kinds(viewJoin(startJoin()), used);
  kinds(viewSearch(startSearch()), used);
  kinds(viewDetail(startDetail("river")), used);
  const ready = updateDetail(startDetail("river"), {
    kind: "hearing",
    receipt: { kind: "ok", reply: "book", value: "t|a|s" },
  });
  kinds(viewDetail(ready), used);
  const failed = updateDetail(startDetail("missing"), {
    kind: "hearing",
    receipt: { kind: "failed", reply: "book", detail: "not found" },
  });
  kinds(viewDetail(failed), used);
  for (const kind of KINDS) assert.ok(used.has(kind), `missing ${kind}`);
});
