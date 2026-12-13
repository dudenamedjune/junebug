import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { StrictMode, act } from "react";
import { hydrateRoot } from "react-dom/client";
import { build } from "vite";
import { describe, expect, it } from "vitest";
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

describe("static render", () => {
  it("hydrates the same tree with no recoverable error", async () => {
    installMissing("ResizeObserver");
    installMissing("IntersectionObserver");
    Object.defineProperty(globalThis, "IS_REACT_ACT_ENVIRONMENT", { value: true, configurable: true });
    document.documentElement.setAttribute("data-jb-theme", "light");
    const markup = renderPage();
    const mount = document.createElement("div");
    mount.setAttribute("id", "root");
    mount.insertAdjacentHTML("afterbegin", markup);
    document.body.replaceChildren(mount);
    const errors = cell<readonly string[]>([]);
    const root = document.getElementById("root");
    if (root === null) {
      throw new Error("missing root");
    }
    await act(async () => {
      hydrateRoot(
        root,
        <StrictMode>
          <App />
        </StrictMode>,
        {
          onRecoverableError: (error: unknown) => {
            errors.put([...errors.read(), String(error)]);
          },
        },
      );
    });
    expect(errors.read()).toEqual([]);
    expect(markup).toContain("<h1");
    expect(markup).toContain("for humans and agents");
  });

  it("writes dist/index.html with the heading, tab labels, and the theme script hash", async () => {
    await build({ logLevel: "silent", root: siteRoot });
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
    expect(html).not.toContain("/assets/stub.wasm");
  }, 180000);
});
