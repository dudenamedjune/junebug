import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import test from "node:test";
import { form, start, update, type JoinAction } from "./join.ts";
import type { Node } from "./node.ts";
import { Recording, mount, reconcile } from "./reconcile.ts";

const goldenPath = new URL("../golden/reconcile.json", import.meta.url);

function treeShape(node: { kind: string; props: Record<string, unknown>; children: unknown[] }): unknown {
  return { kind: node.kind, props: node.props, children: node.children.map((child) => treeShape(child as never)) };
}

test("mount then edit a field, then reorder keyed rows", () => {
  const recording = new Recording();
  let state = start();
  let hosted = mount(recording, form(state), 0);
  state = update(state, { kind: "typing", field: "name", value: "ada" });
  hosted = reconcile(recording, hosted, form(state));
  const input = hosted.children.find((child) => child.node.kind === "field");
  if (!input || input.node.kind !== "field") throw new Error("missing field");
  assert.equal(input.node.value, "ada");

  const rows = (titles: string[]): Node<JoinAction> => ({
    kind: "list",
    rows: titles.map((title) => ({ key: title, title, subtitle: "s", action: { kind: "submitting" } })),
  });
  const listHost = new Recording();
  let list = mount(listHost, rows(["river", "lamp"]), 0);
  list = reconcile(listHost, list, rows(["lamp", "river"]));
  assert.deepEqual(
    list.children.map((child) => child.key),
    ["lamp", "river"],
  );
  assert.ok(listHost.ops.some((op) => op.startsWith("move ")));

  const actual = {
    editOps: recording.ops.filter((op) => op.startsWith("update ") || op.startsWith("move ")),
    reorderOps: listHost.ops.filter((op) => op.startsWith("move ") || op.startsWith("remove ") || op.startsWith("insert ")),
    shape: treeShape(recording.root.children[0]),
  };
  if (process.env.UPDATE_GOLDEN === "1") writeFileSync(goldenPath, JSON.stringify(actual, null, 2) + "\n");
  const expected = JSON.parse(readFileSync(goldenPath, "utf8"));
  assert.deepEqual(actual, expected);
});
