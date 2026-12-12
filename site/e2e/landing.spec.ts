import { readFileSync } from "node:fs";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";

const demos = [
  { id: "01-hello", url: "/wasm/01-hello.wasm", stdout: "hello, world\n", rawBytes: 30972, gzipBytes: 16971 },
  {
    id: "06-words",
    url: "/wasm/06-words.wasm",
    stdout: "5 distinct words\nthe x3, and x2\n",
    rawBytes: 63788,
    gzipBytes: 31982,
  },
  {
    id: "05-counter",
    url: "/wasm/05-counter.wasm",
    stdout: [
      "count 0 (step 1, ok)",
      "count 1 (step 1, ok)",
      "count 1 (step 5, ok)",
      "count 6 (step 5, ok)",
      "count 1 (step 5, ok)",
      "count -4 (step 5, below zero)",
      "count -9 (step 5, below zero)",
      "count 0 (step 1, ok)",
    ].join("\n") + "\n",
    rawBytes: 48398,
    gzipBytes: 24693,
  },
  { id: "pq-browser", url: "/wasm/pq-browser.wasm", stdout: "pq ok\n", rawBytes: 1987370, gzipBytes: 420236 },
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

test.beforeEach(async ({ page }) => {
  page.on("pageerror", (error) => {
    throw new Error(`page error: ${error.message}`);
  });
  page.on("console", (message) => {
    if (message.type() !== "error") {
      return;
    }
    const where = message.location().url;
    throw new Error(`console error: ${message.text()} ${where}`);
  });
});

async function outputText(page: Page): Promise<string> {
  return page.locator("[data-wasm-output]").evaluate((element) => element.textContent ?? "");
}

async function runVisibleModule(page: Page): Promise<void> {
  await page.locator("[data-run]").click();
  await expect(page.locator("[data-wasm-status]")).toHaveText("jb_entry returned 0");
}

async function settleMotion(page: Page): Promise<void> {
  await page.evaluate(() => {
    document.getAnimations().forEach((animation) => {
      const iterations = animation.effect?.getComputedTiming().iterations ?? 1;
      if (iterations === Infinity) {
        return;
      }
      animation.finish();
    });
  });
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

function guardedText(text: string): string {
  return text.replace(/micro-?front[\s-]?ends?/gi, "");
}

test("workbench runs each precompiled wasm module", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("#workbench")).toBeVisible();
  for (const demo of demos) {
    const response = await page.request.get(demo.url);
    expect(response.status()).toBe(200);
    expect(response.headers()["content-type"]).toContain("application/wasm");
    expect((await response.body()).byteLength).toBe(demo.rawBytes);
    await page.locator(`[data-module-tab="${demo.id}"]`).click();
    await runVisibleModule(page);
    await expect(page.locator("#workbench")).toHaveAttribute("data-module", demo.id);
    expect(await outputText(page)).toBe(demo.stdout);
    await expect(page.locator("[data-raw-bytes]")).toHaveAttribute("data-raw-bytes", String(demo.rawBytes));
    await expect(page.locator("[data-gzip-bytes]")).toHaveAttribute("data-gzip-bytes", String(demo.gzipBytes));
  }
});

test("hello output is the wasm stdout, not a hardcoded fallback", async ({ page }) => {
  await page.route("**/wasm/01-hello.wasm", async (route) => {
    await route.fulfill({ status: 200, contentType: "application/wasm", body: sentinelHello });
  });
  await page.goto("/");
  await page.locator("[data-module-tab='01-hello']").click();
  await runVisibleModule(page);
  const shown = await outputText(page);
  expect(shown).toBe("SENTINEL-HELLO\n");
  expect(shown).not.toBe("hello, world\n");
});

test("accessibility has no critical or serious violations in light and dark", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("[data-wasm-status]")).toHaveText("jb_entry returned 0");
  for (const theme of themes) {
    await showTheme(page, theme);
    await expect(page.locator("html")).toHaveAttribute("data-jb-theme", theme);
    await settleMotion(page);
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
  await page.locator("#workbench").scrollIntoViewIfNeeded();
  expect(await horizontalOverflow(page)).toBe(0);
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
  const shift = await cumulativeLayoutShift(page);
  expect(Number(shift.toFixed(2))).toBe(0);
});

test("reduced motion stops animation and the page still runs", async ({ page }) => {
  await page.goto("/");
  const running = await page.locator(".rise").first().evaluate((element) => getComputedStyle(element).animationDuration);
  expect(running).not.toBe("0s");
  await page.emulateMedia({ reducedMotion: "reduce" });
  const reducedAnimation = await page
    .locator(".rise")
    .first()
    .evaluate((element) => getComputedStyle(element).animationDuration);
  const reducedTransition = await page
    .locator(".rise")
    .first()
    .evaluate((element) => getComputedStyle(element).transitionDuration);
  expect(reducedAnimation).toBe("0s");
  expect(reducedTransition).toBe("0s");
  await page.locator("#t-py").click();
  await expect(page.locator("#p-py")).toContainText("jb build main.jb --target wasi --emit-host py");
  await page.locator("[data-module-tab='01-hello']").click();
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
  await page.locator("[data-module-tab='pq-browser']").click();
  await runVisibleModule(page);
  const rendered = await page.locator("body").evaluate((body) => body.textContent ?? "");
  const withoutMicroFrontends = guardedText(rendered);
  expect(withoutMicroFrontends).not.toMatch(/front[\s-]?end/i);
  expect(rendered).not.toMatch(/crypto\.hybrid/i);
  expect(rendered).not.toMatch(/X25519\s*MLKEM\s*768/i);
  expect(rendered).not.toMatch(/-\s?20\s?%/);
  expect(rendered).not.toMatch(/\u221220\s?%/);
  expect(rendered).not.toMatch(/model[- ]retry/i);
  expect(rendered).toContain("pq ok");
  expect(rendered).toContain("The parser and type checker lower cryptoProve");
});
