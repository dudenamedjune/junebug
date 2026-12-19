import { readFileSync } from "node:fs";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";
import { withAbiSection } from "../src/host/abi";
import { PQ_BROWSER_CAVEAT } from "../src/data/pq-caveat";

const metrics = JSON.parse(readFileSync(new URL("../src/generated/wasm-metrics.json", import.meta.url), "utf8")) as {
  demos: readonly { id: string; rawBytes: number; gzipBytes: number }[];
};

const sizeOf = (id: string): { readonly rawBytes: number; readonly gzipBytes: number } => {
  const found = metrics.demos.find((demo) => demo.id === id);
  if (found === undefined) {
    throw new Error(`missing ${id}`);
  }
  return found;
};

const demos = [
  { id: "01-hello", stdout: "hello, world\n" },
  { id: "06-words", stdout: "5 distinct words\nthe x3, and x2\n" },
  { id: "05-counter", stdout: "" },
  { id: "pq-browser", stdout: "pq ok\n" },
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
const helloWasm = readFileSync(new URL("../src/wasm/01-hello.wasm", import.meta.url));
const abi10 = Buffer.from(withAbiSection(new Uint8Array(helloWasm), 1, 0));
const abi11 = Buffer.from(withAbiSection(new Uint8Array(helloWasm), 1, 1));
const abi30 = Buffer.from(withAbiSection(new Uint8Array(helloWasm), 3, 0));

test.beforeEach(async ({ page }, testInfo) => {
  await page.addInitScript(() => {
    const notes: string[] = [];
    document.addEventListener("securitypolicyviolation", (event) => {
      notes.push(`${event.violatedDirective} ${event.blockedURI}`);
    });
    (window as Window & { __jbCsp?: readonly string[] }).__jbCsp = notes;
  });
  page.on("pageerror", (error) => {
    throw new Error(`page error: ${error.message}`);
  });
  page.on("console", (message) => {
    if (message.type() !== "error") {
      return;
    }
    const text = message.text();
    const expectedMissingWasm = testInfo.title.includes("missing wasm") && text.includes("404");
    if (expectedMissingWasm) {
      return;
    }
    const where = message.location().url;
    throw new Error(`console error: ${text} ${where}`);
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
  await page.waitForFunction(() => {
    const finite = document.getAnimations().filter((animation) => {
      const iterations = animation.effect?.getComputedTiming().iterations ?? 1;
      return iterations !== Infinity;
    });
    finite.forEach((animation) => {
      animation.finish();
    });
    const visible = [...document.querySelectorAll(".reveal")].filter((node) => {
      const box = node.getBoundingClientRect();
      return box.bottom > 0 && box.top < window.innerHeight;
    });
    return visible.every((node) => node.classList.contains("in") && getComputedStyle(node).opacity === "1");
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

async function armLayoutShift(page: Page): Promise<void> {
  await page.addInitScript(() => {
    const slot = [0];
    const observer = new PerformanceObserver((list) => {
      const added = list.getEntries().reduce((total, entry) => {
        const shift = entry as PerformanceEntry & { value?: number; hadRecentInput?: boolean };
        if (shift.hadRecentInput) {
          return total;
        }
        return total + (shift.value ?? 0);
      }, 0);
      slot.splice(0, 1, (slot[0] ?? 0) + added);
    });
    observer.observe({ type: "layout-shift", buffered: true });
    (window as Window & { __jbLayoutShift?: readonly number[] }).__jbLayoutShift = slot;
  });
}

async function readLayoutShift(page: Page): Promise<number> {
  await page.evaluate(
    () =>
      new Promise((resolve) => {
        requestAnimationFrame(() => {
          requestAnimationFrame(() => resolve(0));
        });
      }),
  );
  return page.evaluate(() => {
    const slot = (window as Window & { __jbLayoutShift?: readonly number[] }).__jbLayoutShift;
    if (slot === undefined) {
      return 0;
    }
    return slot[0] ?? 0;
  });
}

async function layoutShiftApi(page: Page): Promise<boolean> {
  return page.evaluate(() => PerformanceObserver.supportedEntryTypes.includes("layout-shift"));
}

async function landmarkTop(page: Page): Promise<number> {
  return page.locator("h1").evaluate((element) => Math.round(element.getBoundingClientRect().top + window.scrollY));
}

async function passesZeroCls(page: Page): Promise<boolean> {
  const shift = await readLayoutShift(page);
  return Number(shift.toFixed(2)) === 0;
}

async function showWorkbench(page: Page): Promise<void> {
  await page.locator("#workbench").evaluate((element) => element.scrollIntoView({ block: "center" }));
}

function guardedText(text: string): string {
  return text.replace(/micro-?front[\s-]?ends?/gi, "");
}

const expectCleanHydration = async (page: Page): Promise<void> => {
  await expect(page.locator("html")).toHaveAttribute("data-hydrated", "true");
  await expect(page.locator("html")).toHaveAttribute("data-hydration-errors", "0");
};

test("hydration reports no recoverable error", async ({ page }) => {
  await page.goto("/");
  await expectCleanHydration(page);
  await expect(page.locator("h1")).toContainText("for humans and agents");
});

test("dark query hydrates cleanly and presses the theme toggle", async ({ page }) => {
  await page.goto("/?theme=dark");
  await expectCleanHydration(page);
  await expect(page.locator("[data-theme-toggle]")).toHaveAttribute("aria-pressed", "true");
});

test("stored dark theme hydrates cleanly and presses the theme toggle", async ({ page }) => {
  await page.addInitScript(() => {
    localStorage.setItem("jb-theme-b", "dark");
  });
  await page.goto("/");
  await expectCleanHydration(page);
  await expect(page.locator("[data-theme-toggle]")).toHaveAttribute("aria-pressed", "true");
});

test("module query hydrates cleanly and selects 06-words", async ({ page }) => {
  await page.goto("/?module=06-words");
  await expectCleanHydration(page);
  await expect(page.locator("#workbench")).toHaveAttribute("data-module", "06-words");
  await expect(page.locator("[data-module-tab='06-words']")).toHaveAttribute("aria-pressed", "true");
});

test("reduced motion hydrates cleanly", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  await expectCleanHydration(page);
});

test("workbench runs each precompiled wasm module", async ({ page }) => {
  await page.goto("/");
  await showWorkbench(page);
  await expect(page.locator("[data-pq-caveat]")).toHaveText(PQ_BROWSER_CAVEAT);
  for (const demo of demos) {
    const pending = page.waitForResponse(
      (response) => response.url().includes(`${demo.id}-`) && response.url().endsWith(".wasm"),
    );
    await page.locator(`[data-module-tab="${demo.id}"]`).click();
    const response = await pending;
    expect(response.status()).toBe(200);
    expect(response.headers()["content-type"] ?? "").toContain("application/wasm");
    const size = sizeOf(demo.id);
    expect((await response.body()).byteLength).toBe(size.rawBytes);
    await expect(page.locator("#workbench")).toHaveAttribute("data-module", demo.id);
    await expect(page.locator("[data-wasm-status]")).toHaveText("jb_entry returned 0");
    if (demo.id === "05-counter") {
      await expect(page.locator("[data-counter-count]")).toHaveAttribute("data-counter-count", "0");
      await expect(page.locator("[data-counter-step]")).toHaveAttribute("data-counter-step", "1");
      await expect(page.locator("[data-counter-label]")).toHaveAttribute("data-counter-label", "ok");
    } else {
      expect(await outputText(page)).toBe(demo.stdout);
    }
    await expect(page.locator("[data-raw-bytes]")).toHaveAttribute("data-raw-bytes", String(size.rawBytes));
    await expect(page.locator("[data-gzip-bytes]")).toHaveAttribute("data-gzip-bytes", String(size.gzipBytes));
  }
});

test("hello output is the wasm stdout, not a hardcoded fallback", async ({ page }) => {
  await page.route("**/*01-hello*.wasm", async (route) => {
    await route.fulfill({ status: 200, contentType: "application/wasm", body: sentinelHello });
  });
  await page.goto("/");
  await showWorkbench(page);
  await page.locator("[data-module-tab='01-hello']").click();
  await runVisibleModule(page);
  const shown = await outputText(page);
  expect(shown).toBe("SENTINEL-HELLO\n");
  expect(shown).not.toBe("hello, world\n");
});

test("a missing wasm shows an error and retry loads it", async ({ page }) => {
  await page.route("**/*01-hello*.wasm", async (route) => {
    await route.fulfill({ status: 404, contentType: "text/plain", body: "missing" });
  });
  await page.goto("/");
  await showWorkbench(page);
  await expect(page.locator(".st-error")).toContainText("The module did not start.");
  await expect(page.locator("[data-retry]")).toBeVisible();
  await page.locator("[data-retry]").click();
  await expect(page.locator(".st-error")).toContainText("missing 01-hello.wasm (404)");
  await page.locator("[data-module-tab='06-words']").click();
  await expect(page.locator("[data-wasm-output]")).toHaveText("5 distinct words\nthe x3, and x2\n");
  await page.locator("[data-module-tab='01-hello']").click();
  await expect(page.locator(".st-error")).toContainText("missing 01-hello.wasm (404)");
  await page.unroute("**/*01-hello*.wasm");
  await page.locator("[data-retry]").click();
  await expect(page.locator("[data-wasm-status]")).toHaveText("jb_entry returned 0");
  expect(await outputText(page)).toBe("hello, world\n");
});

test("ABI 2.0 runs and ABI 1.0, 1.1, and 3.0 are rejected before the module runs", async ({ page }) => {
  await page.goto("/");
  await showWorkbench(page);
  await expect(page.locator("[data-wasm-status]")).toHaveText("jb_entry returned 0");
  expect(await outputText(page)).toBe("hello, world\n");
  const rejected = [
    { body: abi10, label: "1.0" },
    { body: abi11, label: "1.1" },
    { body: abi30, label: "3.0" },
  ] as const;
  for (const version of rejected) {
    await page.route("**/*01-hello*.wasm", async (route) => {
      await route.fulfill({ status: 200, contentType: "application/wasm", body: version.body });
    });
    await page.goto("/");
    await showWorkbench(page);
    await expect(page.locator(".st-error")).toContainText("not supported");
    await expect(page.locator("[data-wasm-output]")).toHaveCount(0);
    await page.unroute("**/*01-hello*.wasm");
  }
});

test("counter panel has no axe violations in light and dark", async ({ page }) => {
  await page.goto("/");
  await showWorkbench(page);
  await page.locator("[data-module-tab='05-counter']").click();
  await expect(page.locator("[data-counter-count]")).toHaveAttribute("data-counter-count", "0");
  await expect(page.locator("pre[data-mod='05-counter']")).toHaveAttribute("tabindex", "0");
  for (const theme of themes) {
    await showTheme(page, theme);
    await expect(page.locator("html")).toHaveAttribute("data-jb-theme", theme);
    await page.locator("#wb-h").evaluate((element) => {
      const head = element.parentElement ?? element;
      head.scrollIntoView({ block: "start" });
    });
    await settleMotion(page);
    const scan = await new AxeBuilder({ page }).analyze();
    expect(scan.violations).toEqual([]);
  }
});

test("accessibility has no axe violations in light and dark", async ({ page }) => {
  await page.goto("/");
  await showWorkbench(page);
  await expect(page.locator("[data-wasm-status]")).toHaveText("jb_entry returned 0");
  for (const theme of themes) {
    await showTheme(page, theme);
    await expect(page.locator("html")).toHaveAttribute("data-jb-theme", theme);
    await page.locator("#wb-h").evaluate((element) => {
      const head = element.parentElement ?? element;
      head.scrollIntoView({ block: "start" });
    });
    await settleMotion(page);
    const scan = await new AxeBuilder({ page }).analyze();
    expect(scan.violations).toEqual([]);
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

const insertForcedShift = async (page: Page): Promise<void> => {
  await page.evaluate(() => {
    const node = document.createElement("div");
    node.setAttribute("data-forced-shift", "1");
    node.className = "forced-shift";
    document.body.prepend(node);
  });
};

test("cumulative layout shift stays at 0.00", async ({ page }) => {
  await armLayoutShift(page);
  await page.goto("/", { waitUntil: "networkidle" });
  const api = await layoutShiftApi(page);
  const start = api ? 0 : await landmarkTop(page);
  await showTheme(page, "dark");
  await showTheme(page, "light");
  for (const host of hostCommands) {
    await page.locator(`#t-${host.id}`).click();
  }
  for (const demo of demos) {
    await page.locator(`[data-module-tab="${demo.id}"]`).click();
    await runVisibleModule(page);
  }
  if (api) {
    expect(await passesZeroCls(page)).toBe(true);
    return;
  }
  expect(await landmarkTop(page)).toBe(start);
});

test("a forced layout shift fails the CLS check", async ({ page }) => {
  await armLayoutShift(page);
  await page.goto("/");
  const api = await layoutShiftApi(page);
  const before = api ? 0 : await landmarkTop(page);
  await insertForcedShift(page);
  if (api) {
    expect(await passesZeroCls(page)).toBe(false);
    return;
  }
  expect(await landmarkTop(page)).toBeGreaterThan(before);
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

test("counter clicks update the wasm count and a 2000-click soak stays one snapshot", async ({ page }) => {
  await page.goto("/");
  await showWorkbench(page);
  await page.locator("[data-module-tab='05-counter']").click();
  const count = page.locator("[data-counter-count]");
  await expect(count).toHaveAttribute("data-counter-count", "0");
  await expect(count).toHaveAttribute("aria-live", "polite");
  await expect(count).toHaveAttribute("aria-atomic", "true");
  await expect(count).toHaveAttribute("role", "status");
  expect(await count.evaluate((element) => getComputedStyle(element).fontSize)).toBe("44px");
  const sourceTabs = await page.locator("pre[data-mod]").evaluateAll((nodes) =>
    nodes.map((node) => node.getAttribute("tabindex")),
  );
  expect(sourceTabs).toEqual(["0", "0", "0", "0"]);
  await page.locator("[data-counter-inc]").click();
  await expect(count).toHaveAttribute("data-counter-count", "1");
  await expect(count).toHaveText("1");
  await expect(page.locator("[data-counter-label]")).toHaveAttribute("data-counter-label", "ok");
  await page.locator("[data-counter-dec]").click();
  await expect(page.locator("[data-counter-count]")).toHaveAttribute("data-counter-count", "0");
  await page.locator("[data-counter-dec]").click();
  await expect(page.locator("[data-counter-count]")).toHaveAttribute("data-counter-count", "-1");
  await expect(page.locator("[data-counter-label]")).toHaveAttribute("data-counter-label", "below zero");
  await page.locator("[data-counter-reset]").click();
  await expect(page.locator("[data-counter-count]")).toHaveAttribute("data-counter-count", "0");
  await expect(page.locator("[data-counter-step]")).toHaveAttribute("data-counter-step", "1");
  const soaked = await page.locator("[data-counter]").evaluate(async () => {
    const button = document.querySelector("[data-counter-inc]");
    const count = document.querySelector("[data-counter-count]");
    if (!(button instanceof HTMLButtonElement) || count === null) {
      throw new Error("missing counter");
    }
    Array.from({ length: 2000 }, () => 0).forEach(() => {
      button.click();
    });
    await new Promise((resolve) => {
      setTimeout(resolve, 0);
    });
    return {
      count: count.getAttribute("data-counter-count"),
      retained: count.getAttribute("data-retained-snapshots"),
      bytes: Number(count.getAttribute("data-retained-bytes")),
      step: count.getAttribute("data-counter-step"),
    };
  });
  expect(soaked.count).toBe("2000");
  expect(soaked.step).toBe("1");
  expect(soaked.retained).toBe("1");
  expect(soaked.bytes).toBeGreaterThan(0);
  expect(soaked.bytes).toBeLessThan(64);
});

test("live DOM has no inline styles and no CSP violations", async ({ page }) => {
  const response = await page.goto("/");
  const policy = response?.headers()["content-security-policy"] ?? "";
  expect(policy).toContain("style-src 'self'");
  expect(policy).toContain("sha256-n4iIYoi/nHkJgQ/VhldJyTtwkuYZY6856o8yYO9pgKo=");
  expect(policy).not.toContain("unsafe-inline");
  await showWorkbench(page);
  await expect(page.locator("[data-wasm-status]")).toHaveText("jb_entry returned 0");
  await page.locator("[data-module-tab='05-counter']").click();
  await expect(page.locator("[data-counter-count]")).toHaveAttribute("data-counter-count", "0");
  await showTheme(page, "dark");
  const inline = await page.evaluate(() => document.querySelectorAll("[style]").length);
  expect(inline).toBe(0);
  const violations = await page.evaluate(() => (window as Window & { __jbCsp?: readonly string[] }).__jbCsp ?? []);
  expect(violations).toEqual([]);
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
