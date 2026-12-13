import { runInNewContext } from "node:vm";
import { describe, expect, it } from "vitest";
import inlineScripts from "../config/inline-script-hashes.json" with { type: "json" };
import { contentSecurityPolicy, siteCspDirectives } from "../lib/csp.js";
import { PERMISSIONS_POLICY, securityHeaders, viewerResponseFunctionCode } from "../lib/security-headers.js";

type EdgeHeaders = Record<string, { value: string }>;
type EdgeEvent = { response: { statusCode: number; headers: EdgeHeaders } };

const csp = contentSecurityPolicy(siteCspDirectives(inlineScripts.hashes));
const code = viewerResponseFunctionCode(securityHeaders(csp));

const runAtTheEdge = (headers: EdgeHeaders): EdgeEvent["response"] => {
  const handler = runInNewContext(`${code}; handler`) as (event: EdgeEvent) => EdgeEvent["response"];
  return handler({ response: { statusCode: 200, headers } });
};

describe("viewer-response security headers function", () => {
  const response = runAtTheEdge({ "content-type": { value: "text/html" }, "content-security-policy": { value: "weak" } });
  const value = (name: string) => response.headers[name]?.value;

  it("sets the strict CSP and replaces any header from the origin", () => {
    expect(value("content-security-policy")).toBe(csp);
  });

  it("sets HSTS for two years with subdomains and preload", () => {
    expect(value("strict-transport-security")).toBe("max-age=63072000; includeSubDomains; preload");
  });

  it("sets nosniff, DENY framing, referrer and permissions policies", () => {
    expect(value("x-content-type-options")).toBe("nosniff");
    expect(value("x-frame-options")).toBe("DENY");
    expect(value("referrer-policy")).toBe("strict-origin-when-cross-origin");
    expect(value("permissions-policy")).toBe(PERMISSIONS_POLICY);
    expect(value("cross-origin-opener-policy")).toBe("same-origin");
    expect(value("cross-origin-resource-policy")).toBe("same-origin");
  });

  it("keeps the headers the origin sent", () => {
    expect(value("content-type")).toBe("text/html");
  });

  it("keeps clipboard-write for the copy buttons", () => {
    expect(PERMISSIONS_POLICY).toContain("clipboard-write=(self)");
  });

  it("fits CloudFront Functions' 10 KB code limit", () => {
    expect(new TextEncoder().encode(code).length).toBeLessThan(10_240);
  });
});
