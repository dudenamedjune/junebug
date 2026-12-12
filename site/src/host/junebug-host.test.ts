import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { createElement } from "react";
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import metrics from "../generated/wasm-metrics.json";
import { HostError, HostRole, HostTheme, hostThemeCss } from "./host-theme";
import { openJournal } from "./journal";
import {
  JB_HOST_ABI_MAJOR,
  JB_HOST_ABI_MINOR,
  JB_HOST_TOKENS,
  JbAbiError,
  jb_host_abi_check,
  openRecording,
  runModule,
  type JbAbi,
  type WasmLoader,
} from "./junebug-host";

const wasmDir = join(dirname(fileURLToPath(import.meta.url)), "../../public/wasm");
const contract: JbAbi = { major: JB_HOST_ABI_MAJOR, minor: JB_HOST_ABI_MINOR };

const helloStdout = "hello, world\n";
const wordsStdout = "5 distinct words\nthe x3, and x2\n";
const counterStdout = [
  "count 0 (step 1, ok)",
  "count 1 (step 1, ok)",
  "count 1 (step 5, ok)",
  "count 6 (step 5, ok)",
  "count 1 (step 5, ok)",
  "count -4 (step 5, below zero)",
  "count -9 (step 5, below zero)",
  "count 0 (step 1, ok)",
].join("\n").concat("\n");

const readWasm = (id: string): Uint8Array<ArrayBuffer> =>
  Uint8Array.from(readFileSync(join(wasmDir, `${id}.wasm`))) as Uint8Array<ArrayBuffer>;

const importNames = (bytes: Uint8Array<ArrayBuffer>): readonly string[] => {
  const module = new WebAssembly.Module(bytes);
  return WebAssembly.Module.imports(module).map((item) => `${item.module}.${item.name}`);
};

const loaderThatMustNotRun = (): { readonly loader: WasmLoader; readonly notes: ReturnType<typeof openJournal> } => {
  const notes = openJournal();
  const loader: WasmLoader = {
    compile: () => {
      notes.note("compile");
      throw new Error("compiled");
    },
    instantiate: () => {
      notes.note("instantiate");
      throw new Error("instantiated");
    },
  };
  return { loader, notes };
};

const catchRun = (major: number, minor: number, loader: WasmLoader): unknown => {
  try {
    runModule(new Uint8Array(new ArrayBuffer(0)), openRecording(), { major, minor }, loader);
    return null;
  } catch (error) {
    return error;
  }
};

const asAbiError = (error: unknown): JbAbiError => {
  if (error instanceof JbAbiError) {
    return error;
  }
  throw new Error("expected JbAbiError");
};

afterEach(() => {
  cleanup();
});

describe("junebug host adapter", () => {
  it("runs the compiled browser demos", () => {
    const hello = openRecording();
    const words = openRecording();
    const counter = openRecording();
    const helloRun = runModule(readWasm("01-hello"), hello, contract);
    const wordsRun = runModule(readWasm("06-words"), words, contract);
    const counterRun = runModule(readWasm("05-counter"), counter, contract);
    expect(helloRun.status).toBe(0);
    expect(hello.transcript().stdout).toBe(helloStdout);
    expect(hello.transcript().stderr).toBe("");
    expect(hello.transcript().paints).toBe(0);
    expect(hello.transcript().randomFills).toBe(0);
    expect(wordsRun.status).toBe(0);
    expect(words.transcript().stdout).toBe(wordsStdout);
    expect(counterRun.status).toBe(0);
    expect(counter.transcript().stdout).toBe(counterStdout);
    expect(counter.transcript().paints).toBe(0);
  });

  it("keeps jb_paint off the counter module", () => {
    const counterImports = importNames(readWasm("05-counter"));
    const helloImports = importNames(readWasm("01-hello"));
    expect(counterImports).toContain("jb.jb_print");
    expect(counterImports).toContain("jb.jb_panic");
    expect(counterImports).not.toContain("jb.jb_paint");
    expect(helloImports).not.toContain("jb.jb_paint");
    expect(helloImports).not.toContain("jb.jb_random");
  });

  it("runs the browser post-quantum prove", () => {
    const pq = openRecording();
    const pqRun = runModule(readWasm("pq-browser"), pq, contract);
    const names = importNames(readWasm("pq-browser"));
    expect(pqRun.status).toBe(0);
    expect(pq.transcript().stdout).toBe("pq ok\n");
    expect(pq.transcript().randomFills).toBeGreaterThan(0);
    expect(names).toContain("jb.jb_random");
    expect(names).not.toContain("jb.jb_paint");
  });

  it("rejects an ABI major other than 1 before instantiation", () => {
    const gate = loaderThatMustNotRun();
    const error = asAbiError(catchRun(2, 0, gate.loader));
    expect(error.major).toBe(2);
    expect(error.minor).toBe(0);
    expect(error.code).toBe("ABI_MISMATCH");
    expect(gate.notes.read()).toEqual([]);
    const zero = asAbiError(catchRun(0, 0, gate.loader));
    expect(zero.major).toBe(0);
    expect(gate.notes.read()).toEqual([]);
  });

  it("rejects an ABI minor newer than 0 before instantiation", () => {
    const gate = loaderThatMustNotRun();
    const error = asAbiError(catchRun(1, 1, gate.loader));
    expect(error.major).toBe(1);
    expect(error.minor).toBe(1);
    expect(gate.notes.read()).toEqual([]);
    expect(() => jb_host_abi_check(1, 0)).not.toThrow();
  });

  it("does not leak logs or capabilities across bags", () => {
    const left = openRecording();
    const right = openRecording();
    const leftRun = runModule(readWasm("01-hello"), left, contract);
    const rightRun = runModule(readWasm("06-words"), right, contract);
    expect(leftRun.status).toBe(0);
    expect(rightRun.status).toBe(0);
    expect(left.transcript().stdout).toBe(helloStdout);
    expect(right.transcript().stdout).toBe(wordsStdout);
    left.log.print("only left\n");
    right.ui.paint(new Uint8Array([9]));
    expect(left.transcript().stdout).toBe(`${helloStdout}only left\n`);
    expect(left.transcript().paints).toBe(0);
    expect(right.transcript().stdout).toBe(wordsStdout);
    expect(right.transcript().paints).toBe(1);
    const sample = new Uint8Array(16);
    expect(left.random.fill(sample)).toBe(0);
    expect(left.transcript().randomFills).toBe(1);
    expect(right.transcript().randomFills).toBe(0);
    expect(sample.some((byte) => byte !== 0)).toBe(true);
  });

  it("lists the host tokens and applies role fonts with the font shorthand", () => {
    expect(metrics.abi).toEqual({ major: 1, minor: 0 });
    expect(JB_HOST_ABI_MAJOR).toBe(1);
    expect(JB_HOST_ABI_MINOR).toBe(0);
    expect([...JB_HOST_TOKENS]).toEqual([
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
    for (const name of JB_HOST_TOKENS) {
      expect(hostThemeCss).toContain(`${name}:`);
    }
    expect(hostThemeCss).toContain('[data-jb-theme="light"]');
    expect(hostThemeCss).toContain('[data-jb-theme="dark"]');
    expect(hostThemeCss).toContain("font: var(--jb-host-role-body)");
    expect(hostThemeCss).toContain("font: var(--jb-host-role-title)");
    expect(hostThemeCss).not.toContain("font-size:");
    render(
      createElement(
        HostTheme,
        { theme: "light" },
        createElement(HostRole, { role: "title" }, "Junebug"),
        createElement(HostRole, { role: "body" }, "body copy"),
        createElement(HostError, null, "problem"),
      ),
    );
    const theme = document.querySelector("[data-jb-theme]");
    expect(theme?.getAttribute("data-jb-theme")).toBe("light");
    const title = screen.getByRole("heading", { name: "Junebug" });
    expect(title.getAttribute("style")).toBe("font: var(--jb-host-role-title)");
    expect(title.getAttribute("style")).not.toContain("font-size");
    const problem = screen.getByText("problem");
    expect(problem.getAttribute("style")).toBe(
      "font: var(--jb-host-role-body); color: var(--jb-host-role-error-color)",
    );
    cleanup();
    render(createElement(HostTheme, { theme: "dark" }, createElement(HostRole, { role: "body" }, "night")));
    expect(document.querySelector("[data-jb-theme]")?.getAttribute("data-jb-theme")).toBe("dark");
    expect(screen.getByText("night").getAttribute("style")).toBe("font: var(--jb-host-role-body)");
  });
});
