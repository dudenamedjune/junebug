import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { rolldown } from "rolldown";
import type { Plugin, ViteDevServer } from "vite";
import { cell } from "./src/host/cell.ts";

const ROOT_MARK = '<div id="root"></div>';
const ENTRY = "/src/entry-server.tsx";

export const injectMarkup = (html: string, markup: string): string => {
  if (!html.includes(ROOT_MARK)) {
    throw new Error("ssg expected an empty root");
  }
  return html.replace(ROOT_MARK, `<div id="root">${markup}</div>`);
};

type PageModule = {
  readonly renderPage: () => string;
};

const asRender = (loaded: unknown): PageModule => {
  if (typeof loaded !== "object" || loaded === null || !("renderPage" in loaded)) {
    throw new Error("entry-server did not export renderPage");
  }
  const renderPage = loaded.renderPage;
  if (typeof renderPage !== "function") {
    throw new Error("entry-server did not export renderPage");
  }
  const render = renderPage as () => unknown;
  return {
    renderPage: () => {
      const html = render();
      if (typeof html !== "string") {
        throw new Error("renderPage did not return html");
      }
      return html;
    },
  };
};

const queryOf = (source: string): string => {
  const index = source.indexOf("?");
  if (index < 0) {
    return "";
  }
  return source.slice(index);
};

const absoluteSource = (source: string, importer: string | undefined): string => {
  const file = source.split("?")[0] ?? source;
  if (importer === undefined) {
    return resolve(file);
  }
  return resolve(dirname(importer), file);
};

const loadStub = (id: string): string | null => {
  if (!id.startsWith("\0vite:")) {
    return null;
  }
  const spec = id.slice("\0vite:".length);
  if (spec.endsWith(".css") || spec.includes(".css?")) {
    return "export default {}";
  }
  if (spec.includes("?url")) {
    return 'export default "/assets/stub.wasm";';
  }
  if (spec.includes("?raw")) {
    const file = spec.slice(0, spec.indexOf("?"));
    return `export default ${JSON.stringify(readFileSync(file, "utf8"))};`;
  }
  return null;
};

const viteQueries = {
  name: "vite-queries",
  resolveId(source: string, importer: string | undefined) {
    const special = source.includes("?") || source.endsWith(".css");
    if (!special) {
      return null;
    }
    return `\0vite:${absoluteSource(source, importer)}${queryOf(source)}`;
  },
  load: loadStub,
};

type Chunk = {
  readonly type: string;
  readonly isEntry?: boolean;
  readonly code?: string;
};

const entryCode = (output: readonly Chunk[]): string => {
  const found = output.find((item) => item.type === "chunk" && item.isEntry === true);
  if (found === undefined || found.code === undefined) {
    throw new Error("ssg bundle had no entry");
  }
  return found.code;
};

const bundleRender = async (root: string): Promise<PageModule> => {
  const entry = join(root, "src/entry-server.tsx");
  const bundle = await rolldown({
    input: entry,
    platform: "node",
    external: ["react", "react-dom", "react-dom/server", "react/jsx-runtime", "react/jsx-dev-runtime"],
    plugins: [viteQueries],
  });
  const generated = await bundle.generate({ format: "esm" });
  const code = entryCode(generated.output as readonly Chunk[]);
  await bundle.close();
  const dir = join(root, "node_modules/.ssg");
  mkdirSync(dir, { recursive: true });
  const file = join(dir, "render.mjs");
  writeFileSync(file, code);
  const loaded = await import(`${pathToFileURL(file).href}?build=${Date.now()}`);
  return asRender(loaded);
};

const pageCache = cell<PageModule | null>(null);

const productionRender = async (root: string): Promise<PageModule> => {
  const cached = pageCache.read();
  if (cached !== null) {
    return cached;
  }
  return pageCache.put(await bundleRender(root));
};

const renderMarkup = async (root: string, server: ViteDevServer | undefined): Promise<string> => {
  if (server !== undefined) {
    return asRender(await server.ssrLoadModule(ENTRY)).renderPage();
  }
  const page = await productionRender(root);
  return page.renderPage();
};

export const junebugSsg = (): Plugin => {
  const root = cell("");
  return {
    name: "junebug-ssg",
    configResolved(config) {
      root.put(config.root);
    },
    transformIndexHtml: {
      order: "post",
      async handler(html, ctx) {
        const markup = await renderMarkup(root.read(), ctx.server);
        return injectMarkup(html, markup);
      },
    },
  };
};
