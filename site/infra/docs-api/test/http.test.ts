import type { LambdaFunctionURLEvent } from "aws-lambda";
import { describe, expect, it } from "vitest";
import { RESPONSE_HEADERS, responseMetadata, route, type HttpStatus } from "../src/runtime/http";

const event = (method: string, rawPath: string, q?: string, headers: Record<string, string> = {}): LambdaFunctionURLEvent => ({
  version: "2.0",
  routeKey: "$default",
  rawPath,
  rawQueryString: q === undefined ? "" : `q=${q}`,
  headers,
  queryStringParameters: q === undefined ? undefined : { q },
  isBase64Encoded: false,
  requestContext: {
    accountId: "123456789012",
    apiId: "api",
    domainName: "example.lambda-url.us-east-1.on.aws",
    domainPrefix: "example",
    requestId: "req",
    routeKey: "$default",
    stage: "$default",
    time: "13/Dec/2026:00:00:00 +0000",
    timeEpoch: 0,
    http: { method, path: rawPath, protocol: "HTTP/1.1", sourceIp: "198.51.100.1", userAgent: "vitest" },
  },
});

const VIEWER = { "cloudfront-viewer-address": "203.0.113.9:443" };

describe("route", () => {
  it("rejects an unknown path with 404", () => {
    expect(route(event("GET", "/api/docs/other", "hello", VIEWER), 200)).toEqual({ kind: "reject", status: 404 });
  });

  it("rejects a non-GET method with 405", () => {
    expect(route(event("POST", "/api/docs/stream", "hello", VIEWER), 200)).toEqual({ kind: "reject", status: 405 });
  });

  it("rejects a bad query with 400", () => {
    expect(route(event("GET", "/api/docs/stream", "bad\u0000q", VIEWER), 200)).toEqual({ kind: "reject", status: 400 });
  });

  it("accepts HEAD and a good query, and ignores X-Forwarded-For", () => {
    const headers = { ...VIEWER, "x-forwarded-for": "198.51.100.1, 203.0.113.9" };
    expect(route(event("HEAD", "/api/docs/stream", "hello", headers), 200)).toEqual({ kind: "stream", query: "hello", viewerIp: "203.0.113.9" });
    expect(route(event("GET", "/api/docs/stream", "hello", { "x-forwarded-for": "203.0.113.9" }), 200)).toEqual({
      kind: "stream",
      query: "hello",
      viewerIp: null,
    });
  });
});

describe("sec-fetch-site", () => {
  it.each([
    ["Sec-Fetch-Site", "cross-site"],
    ["sec-fetch-site", "same-site"],
    ["SEC-FETCH-SITE", "none"],
  ] as const)("rejects %s %s with 403", (name, value) => {
    expect(route(event("GET", "/api/docs/stream", "hello", { ...VIEWER, [name]: value }), 200)).toEqual({ kind: "reject", status: 403 });
  });

  it("allows same-origin, any casing of that value, and a missing header", () => {
    const accepted = { kind: "stream" as const, query: "hello", viewerIp: "203.0.113.9" };
    expect(route(event("GET", "/api/docs/stream", "hello", { ...VIEWER, "Sec-Fetch-Site": "same-origin" }), 200)).toEqual(accepted);
    expect(route(event("GET", "/api/docs/stream", "hello", { ...VIEWER, "sec-fetch-site": "Same-Origin" }), 200)).toEqual(accepted);
    expect(route(event("GET", "/api/docs/stream", "hello", VIEWER), 200)).toEqual(accepted);
  });
});

describe("response headers", () => {
  it.each([200, 400, 403, 404, 405, 500] as const)("uses the same headers on %i", (status: HttpStatus) => {
    expect(responseMetadata(status)).toEqual({ statusCode: status, headers: RESPONSE_HEADERS });
    expect(RESPONSE_HEADERS).toEqual({
      "content-type": "application/x-ndjson; charset=utf-8",
      "cache-control": "no-store",
      "x-content-type-options": "nosniff",
    });
  });
});
