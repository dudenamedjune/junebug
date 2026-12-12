import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { ADAPTERS } from "./data/adapters";
import { moduleAbiMajor } from "./host/abi";
import { parseWasmMetrics, wasmBytesOrNull } from "./host/metrics";
import {
  JB_HOST_ABI_MAJOR,
  JB_HOST_ABI_MINOR,
  JB_HOST_TOKENS,
  createJunebugHost,
  jb_host_abi_check,
  runJunebugDemo,
} from "./host/types";

const sourceFiles = (dir: string): readonly string[] =>
  readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) {
      return sourceFiles(path);
    }
    if (!entry.name.endsWith(".ts") && !entry.name.endsWith(".tsx")) {
      return [];
    }
    if (entry.name.endsWith(".test.ts")) {
      return [];
    }
    return [path];
  });

const FORBIDDEN = [
  { label: "let", pattern: /\blet\s/ },
  { label: "push", pattern: /\.push\(/ },
  { label: "in-place sort", pattern: /\.sort\(/ },
] as const;

describe("host contract", () => {
  it("names the nine host tokens and accepts ABI 1.0", () => {
    expect(JB_HOST_TOKENS).toHaveLength(9);
    expect(JB_HOST_TOKENS).toContain("--jb-host-role-error-color");
    expect(JB_HOST_ABI_MAJOR).toBe(1);
    expect(JB_HOST_ABI_MINOR).toBe(0);
    expect(() => jb_host_abi_check(1, 0)).not.toThrow();
    const host = createJunebugHost("light");
    expect(host.theme).toBe("light");
    expect(host.tokens).toBe(JB_HOST_TOKENS);
  });

  it("rejects a newer major or minor before any module runs", () => {
    expect(() => jb_host_abi_check(2, 0)).toThrow(/not supported/);
    expect(() => jb_host_abi_check(1, 1)).toThrow(/not supported/);
  });

  it("does not invent output when the wasm module is missing", () => {
    const host = createJunebugHost("dark");
    const missing = runJunebugDemo(host, "hello", null);
    expect(missing.kind).toBe("unavailable");
    if (missing.kind === "success") {
      return;
    }
    expect(missing.detail).toBe("/wasm/hello.wasm");
    expect(missing.hint).toMatch(/does not invent output/);
    expect(moduleAbiMajor(new Uint8Array())).toBe(0);
  });

  it("reads wasm-metrics.json without turning a null size into bytes", () => {
    const metrics = parseWasmMetrics({
      abi: "1.0",
      modules: [
        { id: "hello", file: "hello.wasm", bytes: null },
        { id: "nope", file: "nope.wasm", bytes: 4 },
      ],
    });
    expect(metrics.abi).toBe("1.0");
    expect(metrics.modules).toEqual([{ id: "hello", file: "hello.wasm", bytes: null }]);
  });

  it("treats an HTML fallback as a missing module", () => {
    const html = new TextEncoder().encode("<!doctype html>");
    expect(wasmBytesOrNull(true, "text/html", html)).toBeNull();
    expect(wasmBytesOrNull(false, "application/wasm", new Uint8Array([0x00, 0x61, 0x73, 0x6d]))).toBeNull();
    const wasm = wasmBytesOrNull(true, "application/wasm", new Uint8Array([0x00, 0x61, 0x73, 0x6d, 0x01]));
    expect(wasm).not.toBeNull();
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

  it("does not claim a hybrid kem, a compiler frontend, or an unmeasured cut", () => {
    const root = join(import.meta.dirname, ".");
    const text = sourceFiles(root)
      .map((path) => readFileSync(path, "utf8"))
      .join("\n")
      .replaceAll("micro-frontend", "");
    expect(text).not.toMatch(/crypto\.hybrid/);
    expect(text).not.toMatch(/X25519MLKEM768/);
    expect(text).not.toMatch(/frontend/i);
    expect(text).not.toMatch(/-20%/);
  });
});
