import { cell } from "./src/host/cell.ts";
import { createServer, type Plugin, type ViteDevServer } from "vite";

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

const pageCache = cell<PageModule | null>(null);
const ssrServer = cell<ViteDevServer | null>(null);

const productionServer = async (root: string): Promise<ViteDevServer> => {
  const existing = ssrServer.read();
  if (existing !== null) {
    return existing;
  }
  return ssrServer.put(
    await createServer({
      root,
      server: { middlewareMode: true },
      appType: "custom",
      logLevel: "error",
    }),
  );
};

const productionRender = async (root: string): Promise<PageModule> => {
  const cached = pageCache.read();
  if (cached !== null) {
    return cached;
  }
  const server = await productionServer(root);
  return pageCache.put(asRender(await server.ssrLoadModule(ENTRY)));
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
    async closeBundle() {
      const server = ssrServer.read();
      if (server === null) {
        return;
      }
      pageCache.put(null);
      ssrServer.put(null);
      await server.close();
    },
  };
};
