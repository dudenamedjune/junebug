import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import inlineScripts from "../config/inline-script-hashes.json" with { type: "json" };
import { contentSecurityPolicy, siteCspDirectives } from "../lib/csp.js";
// @ts-expect-error plain .mjs script without types
import { inlineScriptHashes } from "../scripts/inline-script-hashes.mjs";
import { EXPECTED_CSP } from "./expected-csp.js";

const fixtureHtml = readFileSync(new URL("./fixtures/index.html@77696f5a", import.meta.url), "utf8");
const csp = contentSecurityPolicy(siteCspDirectives(inlineScripts.hashes));

describe("content security policy", () => {
  it("pins the configured hash to the inline theme script in site/index.html at 77696f5a", () => {
    expect(inlineScriptHashes(fixtureHtml)).toEqual(inlineScripts.hashes);
  });

  it("renders the exact header", () => {
    expect(csp).toBe(EXPECTED_CSP);
  });

  it("allows WebAssembly.compile without allowing inline or eval script", () => {
    const scriptSrc = csp.split("; ").find((directive) => directive.startsWith("script-src ")) ?? "";
    expect(scriptSrc).toContain("'wasm-unsafe-eval'");
    expect(csp).not.toContain("'unsafe-inline'");
    expect(csp).not.toContain("'unsafe-eval'");
  });

  it("detects drift when the inline script changes", () => {
    const edited = fixtureHtml.replace('saved || "light"', 'saved || "dark"');
    expect(inlineScriptHashes(edited)).not.toEqual(inlineScripts.hashes);
  });

  it("fits CloudFront's 1783 character CSP limit", () => {
    expect(csp.length).toBeLessThanOrEqual(1783);
  });
});
