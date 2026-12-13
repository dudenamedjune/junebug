import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";

const watchLive = (): void => {
  const seen: string[] = [];
  const note = (): void => {
    const node = document.querySelector("[data-docs-status]");
    const text = node?.textContent ?? "";
    if (text.length === 0 || seen.at(-1) === text) {
      return;
    }
    seen.push(text);
  };
  const arm = (): void => {
    const root = document.documentElement;
    if (root === null || root.nodeType !== Node.ELEMENT_NODE) {
      document.addEventListener("DOMContentLoaded", arm, { once: true });
      return;
    }
    new MutationObserver(note).observe(root, {
      childList: true,
      subtree: true,
      characterData: true,
    });
  };
  arm();
  (window as Window & { __jbDocsLive?: readonly string[] }).__jbDocsLive = seen;
};

const watchCsp = (): void => {
  const notes: string[] = [];
  document.addEventListener("securitypolicyviolation", (event) => {
    notes.push(`${event.violatedDirective} ${event.blockedURI}`);
  });
  (window as Window & { __jbCsp?: readonly string[] }).__jbCsp = notes;
};

test.beforeEach(async ({ page }) => {
  await page.addInitScript(watchCsp);
  await page.addInitScript(watchLive);
  page.on("pageerror", (error) => {
    throw new Error(`page error: ${error.message}`);
  });
  page.on("console", (message) => {
    if (message.type() !== "error") {
      return;
    }
    const text = message.text();
    if (text.includes("429") || text.includes("500")) {
      return;
    }
    throw new Error(`console error: ${text} ${message.location().url}`);
  });
});

const axeClean = async (page: Page): Promise<void> => {
  const results = await new AxeBuilder({ page }).analyze();
  expect(results.violations).toEqual([]);
};

const showTheme = async (page: Page, theme: "light" | "dark"): Promise<void> => {
  const current = await page.locator("html").getAttribute("data-jb-theme");
  if (current === theme) {
    return;
  }
  await page.locator("[data-theme-toggle]").click();
};

const noStyle = async (page: Page): Promise<void> => {
  expect(await page.locator("[style]").count()).toBe(0);
  expect(await page.evaluate(() => (window as Window & { __jbCsp?: readonly string[] }).__jbCsp ?? [])).toEqual([]);
};

test("opens an offline intent with theme preserved and zero stream requests", async ({ page }) => {
  const streams: string[] = [];
  page.on("request", (request) => {
    if (request.url().includes("/api/docs/stream")) {
      streams.push(request.url());
    }
  });
  await page.goto("/docs?intent=hello-browser&theme=dark");
  await expect(page.getByRole("heading", { level: 1, name: "Junebug docs" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Hello, world in the browser" })).toBeVisible();
  await expect(page.locator("[data-docs-status]")).toContainText("Answer ready. Checked against the Junebug repo.");
  expect(streams).toEqual([]);
  expect(new URL(page.url()).searchParams.get("theme")).toBe("dark");
  await expect(page.locator("html")).toHaveAttribute("data-jb-theme", "dark");
  await noStyle(page);
  await axeClean(page);
  await showTheme(page, "light");
  await axeClean(page);
  await noStyle(page);
  const pres = page.locator("pre");
  const count = await pres.count();
  expect(count).toBeGreaterThan(0);
  const labels = await pres.evaluateAll((nodes) =>
    nodes.map((node) => ({ tab: node.getAttribute("tabindex"), label: node.getAttribute("aria-label") })),
  );
  expect(labels.every((item) => item.tab === "0" && (item.label ?? "").length > 0)).toBe(true);
});

test("reaches the picker from the landing page and stays free of axe violations", async ({ page }) => {
  await page.goto("/?theme=dark");
  await page.locator("footer a[href='/docs']").click();
  await expect(page).toHaveURL(/\/docs\?theme=dark$/);
  await expect(page.getByRole("heading", { level: 1, name: "Junebug docs" })).toBeVisible();
  await expect(page.getByText("Start with a question")).toBeVisible();
  await expect(page.getByText("Questions are public in the page URL. Do not include personal information.")).toBeVisible();
  await expect(page.locator(".btn-filled")).toHaveCount(1);
  await expect(page.locator("[data-intent='hello-browser']")).toBeVisible();
  const fold = await page.evaluate(() => {
    const ask = document.querySelector(".docs-ask .btn-filled")?.getBoundingClientRect();
    const chips = [...document.querySelectorAll(".docs-intents > .chips .chip")].map((node) => node.getBoundingClientRect().bottom);
    const more = document.querySelector(".docs-more > summary")?.getBoundingClientRect();
    return { height: window.innerHeight, ask: ask?.bottom ?? 9999, last: Math.max(...chips, 0), more: more?.bottom ?? 9999 };
  });
  expect(fold.ask).toBeLessThanOrEqual(fold.height);
  expect(fold.last).toBeLessThanOrEqual(fold.height);
  expect(fold.more).toBeLessThanOrEqual(fold.height);
  await noStyle(page);
  await axeClean(page);
  await showTheme(page, "light");
  await axeClean(page);
  await page.locator("a.btn[href='/']").click();
  await expect(page).toHaveURL(/\/\?theme=dark$/);
  await expect(page.locator("h1")).toContainText("for humans and agents");
});

test("streams phase one, runs hello, and keeps the pre keyboard focusable", async ({ page }) => {
  await page.goto("/docs?q=phase-one");
  await expect(page.locator("[data-docs-status]")).toContainText("Answer ready. Checked against the Junebug repo.");
  await expect(page.locator("[data-widget]")).toHaveCount(6);
  const kinds = await page.locator("[data-widget]").evaluateAll((nodes) => nodes.map((node) => node.getAttribute("data-widget")));
  expect(kinds).toEqual([
    "Callout",
    "SpecReference",
    "WasmDemo",
    "CapabilityBagInspector",
    "DiagnosticExplainer",
    "AdapterRecipeDiff",
  ]);
  const pres = page.locator("pre");
  const labels = await pres.evaluateAll((nodes) =>
    nodes.map((node) => ({ tab: node.getAttribute("tabindex"), label: node.getAttribute("aria-label") })),
  );
  expect(labels.every((item) => item.tab === "0" && (item.label ?? "").length > 0)).toBe(true);
  await page.locator("[data-docs-run='01-hello']").click();
  await expect(page.locator("[data-docs-output='01-hello']")).toContainText("hello, world");
  await expect(page.locator("[data-docs-status]")).toHaveAttribute("aria-live", "polite");
  await noStyle(page);
  await axeClean(page);
  await showTheme(page, "dark");
  await axeClean(page);
});

test("clears attempt one on a restart and announces it", async ({ page }) => {
  await page.goto("/docs?q=retry-restart");
  await expect(page.getByRole("heading", { name: "Attempt two" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Attempt one" })).toHaveCount(0);
  await expect(page.locator("[data-docs-status]")).toContainText("Answer ready. Checked against the Junebug repo.");
  const seen = await page.evaluate(() => (window as Window & { __jbDocsLive?: readonly string[] }).__jbDocsLive ?? []);
  expect(seen.some((text) => text.includes("Checking again. The first draft did not pass the repo check."))).toBe(true);
  await expect(page.locator(".docs-answer")).not.toHaveAttribute("data-state", "fallback");
});

test("shows a kill switch, a rate limit, and a refusal without style or axe violations", async ({ page }) => {
  await page.goto(`/docs?q=${encodeURIComponent("Run hello world in browser wasm")}`);
  await expect(page.locator("[data-docs-status]")).toContainText("Could not reach the live checker. Showing the offline answer.");
  await expect(page.locator(".notice")).toBeVisible();
  await expect(page.locator("[data-widget='Callout'][data-tone='info']")).toBeVisible();
  await expect(page.getByRole("heading", { name: "Hello, world in the browser" })).toBeVisible();
  await noStyle(page);
  await axeClean(page);
  await showTheme(page, "dark");
  await axeClean(page);
  await page.goto("/docs?q=rate-limited");
  await expect(page.locator("[data-docs-status]")).toContainText("Rate limit reached. Showing the offline answer.");
  await expect(page.getByRole("heading", { name: "Rate limit reached" })).toBeVisible();
  await expect(page.locator("[data-intent]")).toHaveCount(10);
  await page.goto("/docs?q=refusal");
  await expect(page.getByRole("heading", { name: "crypto.hybrid is not built" })).toBeVisible();
  await expect(page.locator("[data-docs-status]")).toContainText("Answer ready. Checked against the Junebug repo.");
  await noStyle(page);
  await axeClean(page);
});

const OFFLINE_INTENTS = [
  "hello-browser",
  "pq-browser",
  "secrets",
  "host-adapters",
  "capability-bag",
  "jb-pkg",
  "ios-hardware",
  "crypto-hybrid",
  "bad-cli",
  "words-faults",
];

test("renders all ten offline intents with no axe or CSP violations", async ({ page }) => {
  const streams: string[] = [];
  page.on("request", (request) => {
    if (request.url().includes("/api/docs/stream")) {
      streams.push(request.url());
    }
  });
  for (const id of OFFLINE_INTENTS) {
    await page.goto(`/docs?intent=${id}`);
    expect(streams).toEqual([]);
    await expect(page.locator("[data-widget]").first()).toBeVisible();
    const text = await page.locator(".docs-widgets").innerText();
    expect(text.trim().length).toBeGreaterThan(0);
    await noStyle(page);
    await axeClean(page);
    await showTheme(page, "dark");
    await axeClean(page);
    await noStyle(page);
    await showTheme(page, "light");
  }
});
