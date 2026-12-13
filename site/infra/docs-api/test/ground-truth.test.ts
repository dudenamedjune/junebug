import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { CLI_COMMANDS, CLI_USAGE, DEMO_EXPECTED, DIAGNOSTIC_CODES, EXPLAINERS, HOST_ABI, groundTruth } from "../src/grounding/registry";

const repo = fileURLToPath(new URL("../../../..", import.meta.url));
const read = (relative: string): string => readFileSync(path.join(repo, relative), "utf8");
const truthText = readFileSync(new URL("../data/ground-truth.json", import.meta.url), "utf8");

describe("registry matches the repo at the PR base", () => {
  it("reads ABI 2.0 from tools/codegen/src/host.rs", () => {
    expect(groundTruth.schemaVersion).toBe(2);
    expect(HOST_ABI).toEqual({ major: 2, minor: 0 });
    expect(read("tools/codegen/src/host.rs")).toContain("pub const HOST_ABI_MAJOR: u32 = 2;");
    expect(read("tools/codegen/src/host.rs")).toContain("pub const HOST_ABI_MINOR: u32 = 0;");
    expect(read("site/src/generated/junebug-host.d.ts")).toContain("export const JB_HOST_ABI_MAJOR: 2;");
    expect(read("site/src/generated/junebug-host.d.ts")).toContain("export const JB_HOST_ABI_MINOR: 0;");
  });

  it("carries no std.ui, jb_paint, or PaintTree text", () => {
    expect(truthText).not.toContain("std.ui");
    expect(truthText).not.toContain("jb_paint");
    expect(truthText).not.toContain("PaintTree");
  });

  it("names every flag the usage() text in tools/cli/src/main.rs names, and no other", () => {
    const usageFlags = new Set(CLI_USAGE.match(/--?[a-zA-Z][\w-]*/g));
    const registryFlags = new Set(
      Object.values(CLI_COMMANDS).flatMap((spec) => Object.keys(spec.flags)).filter((flag) => flag !== "-h" && flag !== "--help"),
    );
    expect([...registryFlags].sort()).toEqual([...usageFlags].filter((flag) => !["-h", "--help", "-V", "--version"].includes(flag)).sort());
    expect(CLI_USAGE).toContain("jb build <path> --target native|wasi|browser [-o <out>] [--emit-host ts|c|py|swift|kt] [--host-out <path>]");
    expect(Object.keys(CLI_COMMANDS).sort()).toEqual(["build", "check", "fmt", "lsp", "pkg"]);
  });

  it("takes 46 codes from the SPEC §11.5 table, including the four the explainers use", () => {
    expect(DIAGNOSTIC_CODES.size).toBe(46);
    expect(["JB2021", "JB4101", "JB4001", "JB4003"].every((code) => DIAGNOSTIC_CODES.has(code))).toBe(true);
    expect(DIAGNOSTIC_CODES.has("JB9999")).toBe(false);
  });

  it("copies each explainer's bad program and message from the repo", () => {
    expect(read("conformance/negative/secret-print.jb")).toContain(EXPLAINERS.JB2021?.bad);
    expect(read("docs/reference/errors/JB2021.md")).toContain(EXPLAINERS.JB2021?.summary);
    expect(read("conformance/negative/secret-literal.jb")).toContain(EXPLAINERS.JB4101?.bad);
    expect(read("docs/reference/errors/JB4101.md")).toContain(EXPLAINERS.JB4101?.summary);
    expect(read("tools/pkg/tests/golden/errors/script.toml").trim()).toBe(EXPLAINERS.JB4003?.bad);
    expect(JSON.parse(read("tools/pkg/tests/golden/errors/script.json")).message).toBe(EXPLAINERS.JB4003?.summary);
    expect(read("tools/pkg/tests/golden/errors/unknown-capability.toml").trim()).toBe(EXPLAINERS.JB4001?.bad);
    expect(JSON.parse(read("tools/pkg/tests/golden/errors/unknown-capability.json")).message).toBe(EXPLAINERS.JB4001?.summary);
  });

  it("uses each example's expected.txt as demo output", () => {
    expect(DEMO_EXPECTED["01-hello"]).toBe(read("examples/01-hello/expected.txt"));
    expect(DEMO_EXPECTED["05-counter"]).toBe(read("examples/05-counter/expected.txt"));
    expect(DEMO_EXPECTED["06-words"]).toBe(read("examples/06-words/expected.txt"));
    expect(read("site/demos/pq-browser.jb")).toContain('print("pq ok")');
  });

  it("only names files that exist for repo paths and sentence hashes", () => {
    const missing = [
      ...groundTruth.repoPaths.filter((file) => !existsSync(path.join(repo, file))),
      ...Object.keys(groundTruth.sentenceHashes).filter((file) => !existsSync(path.join(repo, file))),
    ];
    expect(missing).toEqual([]);
    expect(groundTruth.commit).toMatch(/^[0-9a-f]{40}$/);
  });
});
