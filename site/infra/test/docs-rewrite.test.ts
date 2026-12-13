import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import { describe, expect, it } from "vitest";

type QueryParam = { readonly value: string };
type QueryString = Readonly<Record<string, QueryParam>>;
type RewriteRequest = { uri: string; querystring: QueryString };

const code = readFileSync(new URL("../lib/functions/docs-rewrite.js", import.meta.url), "utf8");
const handler = runInNewContext(`${code}\nhandler`) as (event: { request: RewriteRequest }) => RewriteRequest;

const query = (pairs: Readonly<Record<string, string>>): QueryString =>
  Object.fromEntries(Object.entries(pairs).map(([key, value]) => [key, { value }]));

const run = (uri: string, querystring: QueryString): RewriteRequest => handler({ request: { uri, querystring } });

describe("docs index rewrite", () => {
  it("rewrites /docs and /docs/ to /index.html and returns the same querystring object", () => {
    const querystring = query({ q: "hello", intent: "build" });
    const docs = run("/docs", querystring);
    const slash = run("/docs/", querystring);
    expect(docs.uri).toBe("/index.html");
    expect(slash.uri).toBe("/index.html");
    expect(docs.querystring).toBe(querystring);
    expect(slash.querystring).toBe(querystring);
    expect(docs.querystring).toEqual({ q: { value: "hello" }, intent: { value: "build" } });
  });

  it.each(["/", "/index.html", "/docs/foo", "/docsx", "/assets/app.js", "/api/docs/stream"])("leaves %s unchanged", (uri) => {
    const querystring = query({ q: "1", intent: "read" });
    const result = run(uri, querystring);
    expect(result.uri).toBe(uri);
    expect(result.querystring).toBe(querystring);
  });
});
