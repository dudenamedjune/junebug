import { describe, expect, it } from "vitest";
import { canonicalHref, canonicalSearch, normalizeQuery, readRequest, readTheme, requestKey } from "./intent-url";

describe("docs intent url", () => {
  it("normalizes a query and rejects controls, blanks, and overlong text", () => {
    expect(normalizeQuery("  hello \n world  ")).toBe("hello world");
    expect(normalizeQuery("cafe\u0301")).toBe("caf\u00e9");
    expect(normalizeQuery("hello\u0000world")).toBeNull();
    expect(normalizeQuery("   ")).toBeNull();
    expect(normalizeQuery("a".repeat(200))).toBe("a".repeat(200));
    expect(normalizeQuery("a".repeat(201))).toBeNull();
    expect(normalizeQuery(`${"a".repeat(199)}\u{1F600}`)).toBe(`${"a".repeat(199)}\u{1F600}`);
    expect(normalizeQuery(`${"a".repeat(200)}\u{1F600}`)).toBeNull();
  });

  it("lets a known intent win, falls through an unknown intent, and keeps theme", () => {
    expect(readRequest("?intent=hello-browser&q=other&theme=dark")).toEqual({
      kind: "intent",
      id: "hello-browser",
    });
    expect(readRequest("?intent=missing&q=hello%20world&theme=dark")).toEqual({
      kind: "query",
      text: "hello world",
    });
    expect(readRequest("?intent=missing&q=%00")).toEqual({ kind: "none" });
    expect(readRequest("?theme=dark")).toEqual({ kind: "none" });
    expect(readTheme("?q=hello&theme=dark")).toBe("dark");
    expect(readTheme("?q=hello")).toBeNull();
  });

  it("round-trips a canonical href with the owned key before theme", () => {
    const intent = canonicalSearch({ kind: "intent", id: "pq-browser" }, "dark");
    expect(intent).toBe("?intent=pq-browser&theme=dark");
    expect(canonicalHref(`?theme=dark&intent=pq-browser&extra=1`)).toBe(`/docs${intent}`);
    expect(readRequest(intent)).toEqual({ kind: "intent", id: "pq-browser" });
    const query = canonicalSearch({ kind: "query", text: "hello world" }, null);
    expect(query).toBe("?q=hello%20world");
    expect(canonicalHref(query)).toBe(`/docs${query}`);
    expect(requestKey({ kind: "query", text: "hello world" })).toBe("query:hello world");
    expect(canonicalSearch({ kind: "none" }, "dark")).toBe("?theme=dark");
    expect(canonicalHref("?foo=1")).toBe("/docs");
  });
});
