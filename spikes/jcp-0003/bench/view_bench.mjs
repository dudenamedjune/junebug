import { createRequire } from "node:module";
import { mkdtempSync, writeFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { pathToFileURL, fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const webPkg = fileURLToPath(new URL("../../jcp-0001/web/package.json", import.meta.url));
const require = createRequire(webPkg);
const esbuild = require("esbuild");
const { chromium } = require("playwright");

const dir = mkdtempSync(join(tmpdir(), "jb-view-"));
const bundle = join(dir, "view.js");
await esbuild.build({
  absWorkingDir: here,
  entryPoints: [join(here, "view_entry.js")],
  bundle: true,
  format: "iife",
  globalName: "JbBench",
  outfile: bundle,
  define: { "process.env.NODE_ENV": '"production"' },
});
const html = `<!doctype html><html><body><div id="root"></div><script src="view.js"></script>
<script>window.__go = () => JbBench.runBench();</script></body></html>`;
writeFileSync(join(dir, "index.html"), html);

const browser = await chromium.launch();
const page = await browser.newPage();
await page.goto(pathToFileURL(join(dir, "index.html")).href);
const samples = await page.evaluate(() => window.__go());
const version = browser.version();
await browser.close();
rmSync(dir, { recursive: true, force: true });
process.stdout.write(JSON.stringify({ browser: version, samples }));
