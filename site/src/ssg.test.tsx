import { createHash } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { gzipSync } from "node:zlib";
import { spawnSync } from "node:child_process";
import { StrictMode, act } from "react";
import { hydrateRoot } from "react-dom/client";
import { afterEach, describe, expect, it } from "vitest";
import { App } from "./App";
import { HOST_IDS } from "./data/adapters";
import { DEMO_ORDER } from "./data/modules";
import { renderPage } from "./entry-server";
import { cell } from "./host/cell";

const THEME_HASH = "sha256-n4iIYoi/nHkJgQ/VhldJyTtwkuYZY6856o8yYO9pgKo=";
const siteRoot = join(import.meta.dirname, "..");

const scriptBody = (html: string): string => {
  const match = html.match(/<script>([\s\S]*?)<\/script>/);
  if (match === null || match[1] === undefined) {
    throw new Error("missing inline theme script");
  }
  return match[1];
};

const scriptHash = (html: string): string => `sha256-${createHash("sha256").update(scriptBody(html)).digest("base64")}`;

const emptyObserver = (): new () => { observe: () => void; unobserve: () => void; disconnect: () => void } =>
  class {
    observe(): void {
      return undefined;
    }
    unobserve(): void {
      return undefined;
    }
    disconnect(): void {
      return undefined;
    }
  };

const installMissing = (name: "ResizeObserver" | "IntersectionObserver"): void => {
  if (name in globalThis) {
    return;
  }
  Object.defineProperty(globalThis, name, { value: emptyObserver(), configurable: true });
};

const mediaList = (matches: boolean) => ({
  matches,
  media: "(prefers-reduced-motion: reduce)",
  onchange: null,
  addListener: () => undefined,
  removeListener: () => undefined,
  addEventListener: () => undefined,
  removeEventListener: () => undefined,
  dispatchEvent: () => false,
});

const installMedia = (reduced: boolean): void => {
  Object.defineProperty(window, "matchMedia", {
    configurable: true,
    writable: true,
    value: (query: string) => mediaList(query.includes("prefers-reduced-motion") && reduced),
  });
};

const serverMarkup = (): string => {
  document.documentElement.setAttribute("data-jb-theme", "light");
  localStorage.removeItem("jb-theme-b");
  window.history.replaceState(null, "", "/");
  installMedia(false);
  return renderPage();
};

type ReactRoot = { readonly unmount: () => void };

const mounted = cell<ReactRoot | null>(null);

const loggedErrors = cell<readonly string[]>([]);

const restoreConsole = cell<typeof console.error | null>(null);

const hydrateSaved = async (markup: string): Promise<readonly string[]> => {
  installMissing("ResizeObserver");
  installMissing("IntersectionObserver");
  Object.defineProperty(globalThis, "IS_REACT_ACT_ENVIRONMENT", { value: true, configurable: true });
  const recoverable = cell<readonly string[]>([]);
  loggedErrors.put([]);
  restoreConsole.put(console.error);
  Object.defineProperty(console, "error", {
    configurable: true,
    value: (...args: readonly unknown[]) => {
      loggedErrors.put([...loggedErrors.read(), args.map(String).join(" ")]);
    },
  });
  const mount = document.createElement("div");
  mount.setAttribute("id", "root");
  mount.insertAdjacentHTML("afterbegin", markup);
  document.body.replaceChildren(mount);
  const root = document.getElementById("root");
  if (root === null) {
    throw new Error("missing root");
  }
  await act(async () => {
    mounted.put(
      hydrateRoot(
        root,
        <StrictMode>
          <App />
        </StrictMode>,
        {
          onRecoverableError: (error: unknown) => {
            recoverable.put([...recoverable.read(), String(error)]);
          },
        },
      ),
    );
  });
  return recoverable.read();
};

afterEach(() => {
  mounted.read()?.unmount();
  mounted.put(null);
  const previous = restoreConsole.read();
  if (previous !== null) {
    Object.defineProperty(console, "error", { configurable: true, value: previous });
    restoreConsole.put(null);
  }
  document.body.replaceChildren();
  localStorage.clear();
  window.history.replaceState(null, "", "/");
  document.documentElement.setAttribute("data-jb-theme", "light");
});

describe("static render", () => {
  it("hydrates the same tree with no recoverable error", async () => {
    const markup = serverMarkup();
    const recoverable = await hydrateSaved(markup);
    expect(recoverable).toEqual([]);
    expect(loggedErrors.read()).toEqual([]);
    expect(markup).toContain("<h1");
    expect(markup).toContain("for humans and agents");
  });

  it("hydrates a stored dark theme without a mismatch and presses the toggle", async () => {
    const markup = serverMarkup();
    localStorage.setItem("jb-theme-b", "dark");
    const recoverable = await hydrateSaved(markup);
    expect(recoverable).toEqual([]);
    expect(loggedErrors.read()).toEqual([]);
    expect(document.querySelector("[data-theme-toggle]")?.getAttribute("aria-pressed")).toBe("true");
  });

  it("hydrates ?theme=dark without a mismatch and presses the toggle", async () => {
    const markup = serverMarkup();
    window.history.replaceState(null, "", "/?theme=dark");
    const recoverable = await hydrateSaved(markup);
    expect(recoverable).toEqual([]);
    expect(loggedErrors.read()).toEqual([]);
    expect(document.querySelector("[data-theme-toggle]")?.getAttribute("aria-pressed")).toBe("true");
  });

  it("hydrates ?module=06-words without a mismatch and selects that module", async () => {
    const markup = serverMarkup();
    window.history.replaceState(null, "", "/?module=06-words");
    const recoverable = await hydrateSaved(markup);
    expect(recoverable).toEqual([]);
    expect(loggedErrors.read()).toEqual([]);
    expect(document.querySelector("#workbench")?.getAttribute("data-module")).toBe("06-words");
    expect(document.querySelector("[data-module-tab='06-words']")?.getAttribute("aria-pressed")).toBe("true");
  });

  it("hydrates reduced motion without a mismatch", async () => {
    const markup = serverMarkup();
    installMedia(true);
    const recoverable = await hydrateSaved(markup);
    expect(recoverable).toEqual([]);
    expect(loggedErrors.read()).toEqual([]);
  });

  it("writes dist/index.html with the heading, tab labels, and the theme script hash", async () => {
    const built = spawnSync(process.execPath, ["node_modules/vite/bin/vite.js", "build", "--logLevel", "silent"], {
      cwd: siteRoot,
      env: { ...process.env, NODE_ENV: "production" },
      encoding: "utf8",
    });
    expect(built.status, built.stderr).toBe(0);
    const html = readFileSync(join(siteRoot, "dist/index.html"), "utf8");
    const source = readFileSync(join(siteRoot, "index.html"), "utf8");
    expect(html).toContain("<h1");
    expect(html).toContain("for humans and agents");
    HOST_IDS.forEach((id) => {
      expect(html).toContain(id);
    });
    DEMO_ORDER.forEach((id) => {
      expect(html).toContain(id);
    });
    expect(scriptBody(html)).toBe(scriptBody(source));
    expect(scriptHash(html)).toBe(THEME_HASH);
    expect(html.match(/\sstyle=/g) ?? []).toEqual([]);
    expect(html).not.toContain("/assets/stub.wasm");
    expect(html).not.toContain("modulepreload");
    const scriptSrcs = [...html.matchAll(/<script\b[^>]*\bsrc=["']([^"']+\.js)["']/gi)].map((match) => match[1] ?? "");
    const entryText = scriptSrcs
      .map((src) => readFileSync(join(siteRoot, "dist", src.replace(/^\//, "")), "utf8"))
      .join("\n");
    expect(entryText).not.toContain("iOS hardware is not a verified target");
    expect(entryText).not.toContain("@openuidev/lang-core");
    const assetJs = readdirSync(join(siteRoot, "dist", "assets")).filter((name) => name.endsWith(".js"));
    const docsHeld = assetJs.some((name) =>
      readFileSync(join(siteRoot, "dist", "assets", name), "utf8").includes("iOS hardware is not a verified target"),
    );
    expect(docsHeld).toBe(true);
    const entryGzip = scriptSrcs.reduce(
      (sum, src) => sum + gzipSync(readFileSync(join(siteRoot, "dist", src.replace(/^\//, "")))).length,
      0,
    );
    expect(entryGzip).toBeLessThan(92_160);
  }, 180000);
});
