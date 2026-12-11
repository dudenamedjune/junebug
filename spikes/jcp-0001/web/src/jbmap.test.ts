import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import test from "node:test";
import { READY_TITLE } from "./detail.ts";
import { buildMap, marksFromComments, resolve } from "./jbmap.ts";

const goldenPath = new URL("../golden/detail.jbmap.json", import.meta.url);

test("the lowered title line maps back to detail.jb", () => {
  const jb = readFileSync(new URL("../../screens/detail.jb", import.meta.url), "utf8");
  const sourceLine = jb.split("\n").findIndex((line) => line.includes("the title, as the title")) + 1;
  assert.equal(sourceLine, READY_TITLE.line);

  const lowered = readFileSync(new URL("./detail.ts", import.meta.url), "utf8");
  const marks = marksFromComments(lowered);
  const title = marks.find((mark) => mark.sourceLine === sourceLine);
  if (!title) throw new Error("detail.ts is missing the jb comment for the title");
  assert.equal(title.source, "screens/detail.jb");

  const map = buildMap(
    "src/detail.ts",
    title.source,
    marks.map((mark) => ({ generatedLine: mark.generatedLine, sourceLine: mark.sourceLine })),
  );
  assert.deepEqual(resolve(map, title.generatedLine), { source: "screens/detail.jb", line: sourceLine });
  if (process.env.UPDATE_GOLDEN === "1") writeFileSync(goldenPath, JSON.stringify(map, null, 2) + "\n");
  assert.deepEqual(map, JSON.parse(readFileSync(goldenPath, "utf8")));
});
