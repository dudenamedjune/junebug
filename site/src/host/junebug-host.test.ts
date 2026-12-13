import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { guestImportNames, readModuleAbi, withAbiSection } from "./abi";
import { openJournal } from "./journal";
import {
  JB_HOST_ABI_MAJOR,
  JB_HOST_ABI_MINOR,
  JB_HOST_TOKENS,
  JbAbiError,
  browserLoader,
  jb_host_abi_check,
  openRecording,
  runModule,
  type WasmLoader,
} from "./junebug-host";

const wasmDir = join(dirname(fileURLToPath(import.meta.url)), "../wasm");
const styleDir = join(dirname(fileURLToPath(import.meta.url)), "../styles");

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

const readWasm = (id: string): Uint8Array => Uint8Array.from(readFileSync(join(wasmDir, `${id}.wasm`)));

const shippedCss = (): string =>
  ["tokens.css", "direction-b.css", "base.css"].map((name) => readFileSync(join(styleDir, name), "utf8")).join("\n");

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

const catchRun = async (major: number, minor: number, loader: WasmLoader): Promise<unknown> => {
  try {
    await runModule(withAbiSection(readWasm("01-hello"), major, minor), openRecording(), loader);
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

const paint = (element: Element, name: string): string => getComputedStyle(element).getPropertyValue(name).trim();

describe("junebug host adapter", () => {
  it("runs the compiled browser demos", async () => {
    const hello = openRecording();
    const words = openRecording();
    const counter = openRecording();
    const helloRun = await runModule(readWasm("01-hello"), hello);
    const wordsRun = await runModule(readWasm("06-words"), words);
    const counterRun = await runModule(readWasm("05-counter"), counter);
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
    const counterImports = guestImportNames(readWasm("05-counter"));
    const helloImports = guestImportNames(readWasm("01-hello"));
    expect(counterImports).toContain("jb.jb_print");
    expect(counterImports).toContain("jb.jb_panic");
    expect(counterImports).not.toContain("jb.jb_paint");
    expect(helloImports).not.toContain("jb.jb_paint");
    expect(helloImports).not.toContain("jb.jb_random");
  });

  it("runs the browser post-quantum prove", async () => {
    const pq = openRecording();
    const pqRun = await runModule(readWasm("pq-browser"), pq);
    const names = guestImportNames(readWasm("pq-browser"));
    expect(pqRun.status).toBe(0);
    expect(pq.transcript().stdout).toBe("pq ok\n");
    expect(pq.transcript().randomFills).toBeGreaterThan(0);
    expect(names).toContain("jb.jb_random");
    expect(names).not.toContain("jb.jb_paint");
  });

  it("reads ABI 1.0 from the module and compiles asynchronously", async () => {
    expect(readModuleAbi(readWasm("01-hello"))).toEqual({ major: 1, minor: 0 });
    expect(readModuleAbi(withAbiSection(readWasm("01-hello"), 1, 0))).toEqual({ major: 1, minor: 0 });
    const compiled = browserLoader.compile(readWasm("01-hello"));
    expect(compiled).toBeInstanceOf(Promise);
    expect(await compiled).toBeInstanceOf(WebAssembly.Module);
  });

  it("rejects an ABI major other than 1 before instantiation", async () => {
    const gate = loaderThatMustNotRun();
    const error = asAbiError(await catchRun(2, 0, gate.loader));
    expect(error.major).toBe(2);
    expect(error.minor).toBe(0);
    expect(error.code).toBe("ABI_MISMATCH");
    expect(gate.notes.read()).toEqual([]);
    const zero = asAbiError(await catchRun(0, 0, gate.loader));
    expect(zero.major).toBe(0);
    expect(gate.notes.read()).toEqual([]);
  });

  it("accepts ABI 1.1 and still runs a 1.0 demo", async () => {
    const tagged = withAbiSection(readWasm("01-hello"), 1, 1);
    const recording = openRecording();
    const result = await runModule(tagged, recording);
    expect(readModuleAbi(tagged)).toEqual({ major: 1, minor: 1 });
    expect(result.status).toBe(0);
    expect(recording.transcript().stdout).toBe(helloStdout);
    expect(() => jb_host_abi_check(1, 0)).not.toThrow();
    expect(() => jb_host_abi_check(1, 1)).not.toThrow();
  });

  it("rejects an ABI minor newer than 1 before instantiation", async () => {
    const gate = loaderThatMustNotRun();
    const error = asAbiError(await catchRun(1, 2, gate.loader));
    expect(error.major).toBe(1);
    expect(error.minor).toBe(2);
    expect(gate.notes.read()).toEqual([]);
  });

  it("does not leak logs or capabilities across bags", async () => {
    const left = openRecording();
    const right = openRecording();
    const leftRun = await runModule(readWasm("01-hello"), left);
    const rightRun = await runModule(readWasm("06-words"), right);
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

  it("lists the host tokens from the shipped theme CSS", () => {
    const css = shippedCss();
    expect(JB_HOST_ABI_MAJOR).toBe(1);
    expect(JB_HOST_ABI_MINOR).toBe(1);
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
    JB_HOST_TOKENS.forEach((name) => {
      expect(css).toContain(`${name}:`);
    });
    expect(css).toContain('[data-jb-theme="light"]');
    expect(css).toContain('[data-jb-theme="dark"]');
    expect(css).toContain("font: var(--jb-host-role-body)");
    expect(css).toContain("font: var(--jb-host-role-title)");
    expect(css).not.toMatch(/font-size:\s*var\(--jb-host-role/);
    document.documentElement.setAttribute("data-jb-theme", "dark");
    const style = document.createElement("style");
    style.textContent = css;
    document.head.append(style);
    const island = document.createElement("div");
    island.setAttribute("data-jb-theme", "light");
    document.body.append(island);
    JB_HOST_TOKENS.forEach((name) => {
      expect(paint(document.documentElement, name).length).toBeGreaterThan(0);
      expect(paint(island, name).length).toBeGreaterThan(0);
    });
    expect(paint(document.documentElement, "--jb-host-accent").toLowerCase()).toBe("#8fd5b0");
    expect(paint(island, "--jb-host-accent").toLowerCase()).toBe("#1d5c40");
    expect(paint(island, "--jb-host-surface").toLowerCase()).toBe("#ffffff");
    expect(paint(island, "--jb-host-role-body")).toContain("16px");
    expect(paint(island, "--jb-host-role-title")).toContain("44px");
    island.remove();
    style.remove();
    document.documentElement.removeAttribute("data-jb-theme");
  });
});
