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
    expect(hello.transcript().states).toBe(0);
    expect(hello.transcript().randomFills).toBe(0);
    expect(wordsRun.status).toBe(0);
    expect(words.transcript().stdout).toBe(wordsStdout);
    expect(counterRun.status).toBe(0);
    expect(counter.transcript().stdout).toBe("");
    expect(counter.transcript().states).toBe(1);
  });

  it("imports jb_state on the counter store and not on hello", () => {
    const counterImports = guestImportNames(readWasm("05-counter"));
    const helloImports = guestImportNames(readWasm("01-hello"));
    expect(counterImports).toContain("jb.jb_print");
    expect(counterImports).toContain("jb.jb_panic");
    expect(counterImports).toContain("jb.jb_state");
    expect(counterImports).not.toContain("jb.jb_paint");
    expect(helloImports).not.toContain("jb.jb_state");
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
    expect(names).not.toContain("jb.jb_state");
  });

  it("reads ABI 2.0 from the module and compiles asynchronously", async () => {
    expect(readModuleAbi(readWasm("01-hello"))).toEqual({ major: 2, minor: 0 });
    expect(readModuleAbi(withAbiSection(readWasm("01-hello"), 2, 0))).toEqual({ major: 2, minor: 0 });
    const compiled = browserLoader.compile(readWasm("01-hello"));
    expect(compiled).toBeInstanceOf(Promise);
    expect(await compiled).toBeInstanceOf(WebAssembly.Module);
  });

  it("rejects ABI 1.0, 1.1, 2.1, and 3.0 before instantiation", async () => {
    const gate = loaderThatMustNotRun();
    const versions = [
      [1, 0],
      [1, 1],
      [2, 1],
      [3, 0],
    ] as const;
    const rejected = await Promise.all(versions.map(async ([major, minor]) => asAbiError(await catchRun(major, minor, gate.loader))));
    expect(rejected.map((error) => [error.major, error.minor])).toEqual([
      [1, 0],
      [1, 1],
      [2, 1],
      [3, 0],
    ]);
    expect(rejected.every((error) => error.code === "ABI_MISMATCH")).toBe(true);
    expect(gate.notes.read()).toEqual([]);
    expect(() => jb_host_abi_check(2, 0)).not.toThrow();
    expect(JB_HOST_ABI_MAJOR).toBe(2);
    expect(JB_HOST_ABI_MINOR).toBe(0);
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
    right.state.publish(new Uint8Array([9]));
    expect(left.transcript().stdout).toBe(`${helloStdout}only left\n`);
    expect(left.transcript().states).toBe(0);
    expect(right.transcript().stdout).toBe(wordsStdout);
    expect(right.transcript().states).toBe(1);
    const sample = new Uint8Array(16);
    expect(left.random.fill(sample)).toBe(0);
    expect(left.transcript().randomFills).toBe(1);
    expect(right.transcript().randomFills).toBe(0);
    expect(sample.some((byte) => byte !== 0)).toBe(true);
  });

  it("lists the host tokens from the shipped theme CSS", () => {
    const css = shippedCss();
    expect(JB_HOST_ABI_MAJOR).toBe(2);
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
