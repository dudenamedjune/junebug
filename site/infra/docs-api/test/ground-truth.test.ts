import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { CLI_COMMANDS, CLI_USAGE, DEMO_EXPECTED, DIAGNOSTIC_CODES, EXPLAINERS, GROUND_TRUTH_COMMIT, HOST_ABI, HOST_ABI_FACTS, PLUGIN_CONTRACT, VERIFIED_HOSTS, groundTruth } from "../src/grounding/registry";

const repo = fileURLToPath(new URL("../../../..", import.meta.url));
const read = (relative: string): string => readFileSync(path.join(repo, relative), "utf8");
const truthText = readFileSync(new URL("../data/ground-truth.json", import.meta.url), "utf8");

describe("registry matches the repo at the PR base", () => {
  it("reads ABI 2.0 from tools/codegen/src/host.rs", () => {
    expect(HOST_ABI).toEqual({ major: 2, minor: 0 });
    expect(HOST_ABI_FACTS.accepts).toEqual(["2.0"]);
    expect(HOST_ABI_FACTS.rejects).toEqual(["1.0", "1.1", "2.1", "3.0"]);
    expect(HOST_ABI_FACTS.eventBufCapBytes).toBe(65536);
    expect(HOST_ABI_FACTS.retainedStateCapBytesPerSide).toBe(65536);
    expect(HOST_ABI_FACTS.soakMemoryBytes).toBe(327680);
    expect(HOST_ABI_FACTS.languageVersion).toBe("0.3.0");
    expect(HOST_ABI_FACTS.jcp0012Status).toBe("Accepted");
    expect(PLUGIN_CONTRACT).toMatchObject({
      status: "draft",
      draft: "0.2",
      onMain: false,
      sha256: "9aea866966fef57f5a0a025cbf448a32eaf313d2a9c41dd2557a5d8a99119811",
    });
    expect(GROUND_TRUTH_COMMIT).toBe(groundTruth.commit);
    expect(read("tools/codegen/src/host.rs")).toContain("pub const HOST_ABI_MAJOR: u32 = 2;");
    expect(read("tools/codegen/src/host.rs")).toContain("pub const HOST_ABI_MINOR: u32 = 0;");
    expect(read("site/src/generated/junebug-host.d.ts")).toContain("export const JB_HOST_ABI_MAJOR: 2;");
    expect(read("site/src/generated/junebug-host.d.ts")).toContain("export const JB_HOST_ABI_MINOR: 0;");
  });

  it("records std.ui, jb_paint, and PaintTree as retired, and the fallback answers stay on ABI 2.0", () => {
    expect(HOST_ABI_FACTS.retired).toEqual(expect.arrayContaining(["std.ui", "jb_paint", "ui.paint", "PaintTree"]));
    const fallback = JSON.parse(readFileSync(new URL("../src/docs/generated/fallback-manifest.json", import.meta.url), "utf8")) as {
      commit: string;
      entries: readonly { id: string; statements: readonly string[] }[];
    };
    expect(fallback.commit).toBe(groundTruth.commit);
    const bag = fallback.entries.find((entry) => entry.id === "capability-bag");
    expect(bag?.statements.join("\n")).toContain('CapabilityBagInspector("05-counter", 2, 0, ["log.print", "log.panic"])');
    expect(fallback.entries.flatMap((entry) => entry.statements).join("\n")).not.toContain("ui.paint");
    expect(VERIFIED_HOSTS.map((host) => host.platform)).toEqual(["headless Chromium", "headless WebKit", "Linux native", "Linux native"]);
    expect(truthText).toContain('"draft":"0.2"');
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
