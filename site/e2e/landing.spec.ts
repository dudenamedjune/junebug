import { readFileSync } from "node:fs";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";

const demos = [
  { id: "hello", url: "/wasm/hello.wasm", stdout: "hello, world\n" },
  { id: "words", url: "/wasm/words.wasm", stdout: "5 distinct words\nthe x3, and x2\n" },
  { id: "counter", url: "/wasm/counter.wasm", stdout: "0\n" },
] as const;

const hostCommands = [
  { id: "ts", command: "jb build main.jb --target browser --emit-host ts" },
  { id: "c", command: "jb build main.jb --target native --emit-host c" },
  { id: "py", command: "jb build main.jb --target wasi --emit-host py" },
  { id: "swift", command: "jb build main.jb --target native --emit-host swift" },
  { id: "kt", command: "jb build main.jb --target native --emit-host kt" },
] as const;

const themes = ["light", "dark"] as const;
const sentinelHello = readFileSync(new URL("./fixtures/sentinel-hello.wasm", import.meta.url));
const sentinelCounter = readFileSync(new URL("./fixtures/sentinel-counter.wasm", import.meta.url));

type WasmRun = { status: number; stdout: string };

test.beforeEach(async ({ page }) => {
  page.on("pageerror", (error) => {
    throw new Error(`page error: ${error.message}`);
  });
  page.on("console", (message) => {
    if (message.type() !== "error") {
      return;
    }
    throw new Error(`console error: ${message.text()}`);
  });
});

async function outputText(page: Page): Promise<string> {
  return page.locator("[data-wasm-output]").evaluate((element) => element.textContent ?? "");
}

async function runVisibleModule(page: Page): Promise<void> {
  await page.locator("[data-run]").click();
  await expect(page.locator("[data-wasm-status]")).toHaveText("jb_entry returned 0");
}

async function showTheme(page: Page, theme: string): Promise<void> {
  const current = await page.locator("html").getAttribute("data-jb-theme");
  if (current === theme) {
    return;
  }
  await page.locator("[data-theme-toggle]").click();
}

async function horizontalOverflow(page: Page): Promise<number> {
  return page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
}

async function cumulativeLayoutShift(page: Page): Promise<number> {
  return page.evaluate(() => {
    const observer = new PerformanceObserver(() => undefined);
    observer.observe({ type: "layout-shift", buffered: true });
    return observer.takeRecords().reduce((total, entry) => {
      const shift = entry as PerformanceEntry & { value?: number; hadRecentInput?: boolean };
      if (shift.hadRecentInput) {
        return total;
      }
      return total + (shift.value ?? 0);
    }, 0);
  });
}

async function runFetchedWasm(page: Page, url: string, steps: readonly number[]): Promise<WasmRun> {
  return page.evaluate(
    async ({ wasmUrl, stepList }) => {
      const response = await fetch(wasmUrl);
      const bytes = await response.arrayBuffer();
      const printed = document.createElement("div");
      const decode = new TextDecoder();
      const compiled = new WebAssembly.Module(bytes);
      const instance = new WebAssembly.Instance(compiled, {
        jb: {
          jb_print(ptr: number, len: number) {
            const memory = instance.exports.memory as WebAssembly.Memory;
            const text = decode.decode(new Uint8Array(memory.buffer).subarray(ptr, ptr + len));
            printed.append(document.createTextNode(text));
          },
          jb_panic(ptr: number, len: number) {
            const memory = instance.exports.memory as WebAssembly.Memory;
            const text = decode.decode(new Uint8Array(memory.buffer).subarray(ptr, ptr + len));
            printed.append(document.createTextNode(text));
          },
          jb_paint() {
            return undefined;
          },
          jb_random() {
            return 0;
          },
        },
      });
      const status = Number((instance.exports.jb_entry as () => number)());
      stepList.forEach((step) => {
        const memory = instance.exports.memory as WebAssembly.Memory;
        new DataView(memory.buffer).setInt32(128, step, true);
        (instance.exports.jb_event as (ptr: number, len: number) => void)(128, 4);
      });
      return { status, stdout: printed.textContent ?? "" };
    },
    { wasmUrl: url, stepList: steps },
  );
}

function guardedText(text: string): string {
  return text.replace(/micro-?front[\s-]?ends?/gi, "");
}

test("workbench runs each precompiled wasm module", async ({ page }) => {
  await page.goto("/");
  for (const demo of demos) {
    await page.locator(`[data-module-tab="${demo.id}"]`).click();
    await runVisibleModule(page);
    const shown = await outputText(page);
    const ran = await runFetchedWasm(page, demo.url, []);
    expect(ran.status).toBe(0);
    expect(ran.stdout).toBe(demo.stdout);
    expect(shown).toBe(ran.stdout);
  }
});

test("hello output is the wasm stdout, not a hardcoded fallback", async ({ page }) => {
  await page.route("**/wasm/hello.wasm", async (route) => {
    await route.fulfill({ status: 200, contentType: "application/wasm", body: sentinelHello });
  });
  await page.goto("/");
  const beforeRun = await page.content();
  expect(beforeRun).not.toContain("SENTINEL-HELLO");
  await page.locator("[data-module-tab='hello']").click();
  await runVisibleModule(page);
  const shown = await outputText(page);
  const ran = await runFetchedWasm(page, "/wasm/hello.wasm", []);
  expect(ran.stdout).not.toBe("hello, world\n");
  expect(shown).toBe(ran.stdout);
});

test("counter clicks follow the wasm module", async ({ page }) => {
  await page.goto("/");
  await page.locator("[data-module-tab='counter']").click();
  await runVisibleModule(page);
  await page.locator("[data-count-step='1']").click();
  await page.locator("[data-count-step='-1']").click();
  const shown = await outputText(page);
  const ran = await runFetchedWasm(page, "/wasm/counter.wasm", [1, -1]);
  expect(ran.status).toBe(0);
  expect(ran.stdout).toBe("0\n1\n0\n");
  expect(shown).toBe(ran.stdout);
});

test("counter clicks do not use a scripted increment", async ({ page }) => {
  await page.route("**/wasm/counter.wasm", async (route) => {
    await route.fulfill({ status: 200, contentType: "application/wasm", body: sentinelCounter });
  });
  await page.goto("/");
  await runVisibleModule(page);
  await page.locator("[data-count-step='1']").click();
  const shown = await outputText(page);
  const ran = await runFetchedWasm(page, "/wasm/counter.wasm", [1]);
  expect(ran.stdout).toBe("0\n42\n");
  expect(ran.stdout).not.toBe("0\n1\n");
  expect(shown).toBe(ran.stdout);
});

test("accessibility has no critical or serious violations in light and dark", async ({ page }) => {
  await page.goto("/");
  for (const theme of themes) {
    await showTheme(page, theme);
    await expect(page.locator("html")).toHaveAttribute("data-jb-theme", theme);
    const scan = await new AxeBuilder({ page }).analyze();
    const blocking = scan.violations.filter(
      (violation) => violation.impact === "critical" || violation.impact === "serious",
    );
    expect(blocking).toEqual([]);
  }
});

test("page does not scroll horizontally", async ({ page }) => {
  await page.goto("/");
  await showTheme(page, "dark");
  for (const host of hostCommands) {
    await page.locator(`#t-${host.id}`).click();
  }
  expect(await horizontalOverflow(page)).toBeLessThanOrEqual(0);
});

test("cumulative layout shift stays at 0.00", async ({ page }) => {
  await page.goto("/", { waitUntil: "networkidle" });
  await showTheme(page, "dark");
  await showTheme(page, "light");
  for (const host of hostCommands) {
    await page.locator(`#t-${host.id}`).click();
  }
  for (const demo of demos) {
    await page.locator(`[data-module-tab="${demo.id}"]`).click();
    await runVisibleModule(page);
  }
  await page.locator("[data-module-tab='counter']").click();
  await runVisibleModule(page);
  await page.locator("[data-count-step='1']").click();
  const shift = await cumulativeLayoutShift(page);
  expect(Number(shift.toFixed(2))).toBe(0);
});

test("reduced motion stops animation and the page still runs", async ({ page }) => {
  await page.goto("/");
  const running = await page.locator(".comet").evaluate((element) => getComputedStyle(element).animationDuration);
  expect(running).not.toBe("0s");
  await page.emulateMedia({ reducedMotion: "reduce" });
  const reducedAnimation = await page
    .locator(".comet")
    .evaluate((element) => getComputedStyle(element).animationDuration);
  const reducedTransition = await page
    .locator(".comet")
    .evaluate((element) => getComputedStyle(element).transitionDuration);
  expect(reducedAnimation).toBe("0s");
  expect(reducedTransition).toBe("0s");
  await page.locator("#t-py").click();
  await expect(page.locator("#p-py")).toContainText("jb build main.jb --target wasi --emit-host py");
  await page.locator("[data-module-tab='hello']").click();
  await runVisibleModule(page);
  expect(await outputText(page)).toBe("hello, world\n");
});

test("adapter tabs show verified jb build commands", async ({ page }) => {
  await page.goto("/");
  for (const host of hostCommands) {
    await page.locator(`#t-${host.id}`).click();
    const panel = page.locator(`#p-${host.id}`);
    await expect(panel).toBeVisible();
    await expect(panel).toContainText(host.command);
    await expect(page.locator(`#t-${host.id}`)).toHaveAttribute("aria-selected", "true");
    const others = hostCommands.filter((candidate) => candidate.id !== host.id);
    for (const other of others) {
      await expect(page.locator(`#p-${other.id}`)).toBeHidden();
    }
  }
});

test("copy guardrails reject frontend, hybrid crypto, and unmeasured claims", async ({ page }) => {
  await page.goto("/");
  const rendered = await page.locator("body").evaluate((body) => body.textContent ?? "");
  const withoutMicroFrontends = guardedText(rendered);
  expect(withoutMicroFrontends).not.toMatch(/front[\s-]?end/i);
  expect(rendered).not.toMatch(/crypto\.hybrid/i);
  expect(rendered).not.toMatch(/X25519\s*MLKEM\s*768/i);
  expect(rendered).not.toMatch(/-\s?20\s?%/);
  expect(rendered).not.toMatch(/\u221220\s?%/);
  expect(rendered).not.toMatch(/model[- ]retry/i);
});
