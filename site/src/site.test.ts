import { readdirSync, readFileSync } from "node:fs";
import { join, sep } from "node:path";
import { gzipSync } from "node:zlib";
import { describe, expect, it } from "vitest";
import { ADAPTERS } from "./data/adapters";
import { PQ_BROWSER_CAVEAT } from "./data/pq-caveat";
import { DEMO_ORDER, sourceText, demoModule } from "./data/modules";
import metrics from "./generated/wasm-metrics.json";
import { JB_HOST_ABI_MAJOR, JB_HOST_ABI_MINOR, JB_HOST_TOKENS, jb_host_abi_check } from "./host/junebug-host";

const sourceFiles = (dir: string): readonly string[] =>
  readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) {
      return sourceFiles(path);
    }
    if (!entry.name.endsWith(".ts") && !entry.name.endsWith(".tsx")) {
      return [];
    }
    if (entry.name.endsWith(".test.ts") || entry.name.endsWith(".test.tsx")) {
      return [];
    }
    return [path];
  });

const FORBIDDEN = [
  { label: "let", pattern: /\blet\s/ },
  { label: "push", pattern: /\.push\(/ },
  { label: "in-place sort", pattern: /\.sort\(/ },
] as const;

const repoFile = (relative: string): string => readFileSync(join(import.meta.dirname, "..", "..", relative), "utf8");

describe("host contract", () => {
  it("names the nine host tokens and accepts only ABI 2.0", () => {
    expect(JB_HOST_TOKENS).toEqual([
      "--jb-host-accent",
      "--jb-host-corner",
      "--jb-host-on-accent",
      "--jb-host-on-surface",
      "--jb-host-outline",
      "--jb-host-role-body",
      "--jb-host-role-error-color",
      "--jb-host-role-title",
      "--jb-host-surface",
    ]);
    expect(JB_HOST_ABI_MAJOR).toBe(2);
    expect(JB_HOST_ABI_MINOR).toBe(0);
    expect(() => jb_host_abi_check(2, 0)).not.toThrow();
    expect(() => jb_host_abi_check(1, 0)).toThrow(/not supported/);
    expect(() => jb_host_abi_check(1, 1)).toThrow(/not supported/);
    expect(() => jb_host_abi_check(2, 1)).toThrow(/not supported/);
    expect(() => jb_host_abi_check(3, 0)).toThrow(/not supported/);
  });

  it("rejects a module ABI other than 2.0 before any module runs", () => {
    expect(() => jb_host_abi_check(1, 2)).toThrow(/not supported/);
  });

  it("matches wasm-metrics.json to the four compiled modules", () => {
    const site = join(import.meta.dirname, "..");
    expect(metrics.abi).toEqual({ major: 2, minor: 0 });
    expect(metrics.demos.map((demo) => demo.id)).toEqual([...DEMO_ORDER]);
    metrics.demos.forEach((demo) => {
      const bytes = readFileSync(join(site, demo.wasmPath));
      expect(bytes.length).toBe(demo.rawBytes);
      expect(gzipSync(bytes).length).toBe(demo.gzipBytes);
    });
  });
});

describe("workbench sources", () => {
  it("shows the real hello and words programs", () => {
    expect(sourceText(demoModule("01-hello"))).toBe(repoFile("examples/01-hello/main.jb"));
    expect(sourceText(demoModule("06-words"))).toBe(repoFile("examples/06-words/main.jb"));
  });

  it("shows the real counter and pq-browser programs", () => {
    expect(sourceText(demoModule("05-counter"))).toBe(repoFile("site/demos/counter-store.jb"));
    expect(sourceText(demoModule("pq-browser"))).toBe(repoFile("site/demos/pq-browser.jb"));
  });
});

describe("verified build commands", () => {
  it("keeps the five host emit lines", () => {
    const commands = {
      ts: "jb build main.jb --target browser --emit-host ts",
      c: "jb build main.jb --target native --emit-host c",
      py: "jb build main.jb --target wasi --emit-host py",
      swift: "jb build main.jb --target native --emit-host swift",
      kt: "jb build main.jb --target native --emit-host kt",
    } as const;
    ADAPTERS.forEach((adapter) => {
      expect(adapter.command).toBe(commands[adapter.id]);
    });
    expect(ADAPTERS.filter((adapter) => adapter.status === "verified").map((adapter) => adapter.id)).toEqual([
      "ts",
      "c",
      "py",
    ]);
    expect(ADAPTERS.filter((adapter) => adapter.status === "emitted").map((adapter) => adapter.id)).toEqual([
      "swift",
      "kt",
    ]);
  });
});

describe("source bar", () => {
  it("keeps site source free of let, push, and in-place sort", () => {
    const root = join(import.meta.dirname, ".");
    const hits = sourceFiles(root).flatMap((path) => {
      const text = readFileSync(path, "utf8");
      return FORBIDDEN.flatMap((rule) => (rule.pattern.test(text) ? [`${path} uses ${rule.label}`] : []));
    });
    expect(hits).toEqual([]);
  });

  it("sets host roles with the font shorthand", () => {
    const css = ["tokens.css", "base.css", "direction-b.css"]
      .map((name) => readFileSync(join(import.meta.dirname, "styles", name), "utf8"))
      .join("\n");
    expect(css).toMatch(/font:\s*var\(--jb-host-role-body\)/);
    expect(css).toMatch(/font:\s*var\(--jb-host-role-title\)/);
    expect(css).toMatch(/--jb-host-role-error-color/);
    expect(css).not.toMatch(/font-size:\s*var\(--jb-host-role/);
    JB_HOST_TOKENS.forEach((token) => {
      expect(css).toContain(token);
    });
  });

  it("cites only the verified Junebug token counts", () => {
    const text = readFileSync(join(import.meta.dirname, "components", "Why.tsx"), "utf8");
    expect(text).toContain("a counter screen, 177 → 45 BPE tokens and 25 → 5 lines.");
    expect(text).toContain("Separate from");
    expect(text).toContain("examples/05-counter");
    expect(text).toContain("01-hello");
    expect(text).toContain("06-words");
    expect(text).toContain("104");
    expect(text).toContain("The six logic examples grew 44%, 1313 → 1895.");
    expect(text).toContain("06-words and the separate counter screen shrank.");
    expect(text).not.toContain("TypeScript");
    expect(text).not.toContain("Swift");
    expect(PQ_BROWSER_CAVEAT).toBe(
      "Browser Wasm demo uses throwaway ephemeral keys and carries no constant-time or memory-zeroing guarantee under a browser JIT; keep long-lived and release keys on native or WASI.",
    );
  });

  it("does not claim a hybrid kem, a compiler frontend, or an unmeasured cut", () => {
    const root = join(import.meta.dirname, ".");
    // intents.ts is Lang's adversarial attempt corpus (rejected drafts). It is not rendered.
    const text = sourceFiles(root)
      .filter((path) => !path.endsWith(`${sep}docs${sep}intents.ts`))
      .map((path) => readFileSync(path, "utf8"))
      .join("\n")
      .replaceAll("micro-frontend", "");
    expect(text).not.toMatch(/crypto\.hybrid/);
    expect(text).not.toMatch(/X25519MLKEM768/);
    expect(text).not.toMatch(/frontend/i);
    expect(text).not.toMatch(/-20%/);
  });
});
