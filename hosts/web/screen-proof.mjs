/**
 * Click the counter screen in Chromium and WebKit.
 * Usage: node screen-proof.mjs screen.wasm
 * Playwright is loaded from JB_PLAYWRIGHT (default /tmp/jb-playwright/node_modules/playwright/index.mjs).
 */
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

const wasmPath = process.argv[2];
if (!wasmPath) {
  process.stderr.write("usage: node screen-proof.mjs screen.wasm\n");
  process.exit(1);
}

const pwPath = process.env.JB_PLAYWRIGHT || "/tmp/jb-playwright/node_modules/playwright/index.mjs";
const { chromium, webkit } = await import(pathToFileURL(pwPath).href);
const hostSource = readFileSync(new URL("./host.mjs", import.meta.url), "utf8");
const wasm = readFileSync(wasmPath);

function fail(message) {
  process.stderr.write(message + "\n");
  process.exit(1);
}

function classic(source) {
  if (/^\s*import\s/m.test(source)) {
    fail("host.mjs must stay import-free");
  }
  return source.replace(/^export /gm, "");
}

function pageHtml() {
  const b64 = Buffer.from(wasm).toString("base64");
  return "<!doctype html><html><body><div id=\"app\"></div><script>\n" +
    classic(hostSource) +
    "const bytes = Uint8Array.from(atob(" + JSON.stringify(b64) + "), function (c) { return c.charCodeAt(0); });\n" +
    "globalThis.session = mount(bytes, document.getElementById(\"app\"));\n" +
    "globalThis.memoryBytes = function () { return session.instance.exports.memory.buffer.byteLength; };\n" +
    "</script></body></html>\n";
}

async function prove(name, browserType) {
  const browser = await browserType.launch({
    args: name === "chromium" ? ["--no-sandbox", "--disable-dev-shm-usage"] : [],
  });
  const page = await browser.newPage();
  const errors = [];
  page.on("pageerror", function (err) { errors.push(String(err)); });
  await page.setContent(pageHtml(), { waitUntil: "load" });
  const heading = page.getByRole("heading");
  await heading.waitFor();
  async function title() {
    return (await heading.innerText()).trim();
  }
  const seen = [await title()];
  await page.getByRole("button", { name: "+", exact: true }).click();
  seen.push(await title());
  await page.getByRole("button", { name: "+", exact: true }).click();
  seen.push(await title());
  await page.getByRole("button", { name: "-", exact: true }).click();
  seen.push(await title());
  if (seen.join(" ") !== "0 1 2 1") {
    await browser.close();
    fail(name + " clicks " + seen.join(" ") + " errors " + errors.join(" | "));
  }
  const before = await page.evaluate(function () { return globalThis.memoryBytes(); });
  const soaked = await page.evaluate(function () {
    const start = globalThis.memoryBytes();
    for (let i = 0; i < 10000; i++) {
      globalThis.session.sendEvent("add1ToCount");
    }
    const mid = globalThis.memoryBytes();
    const text = document.querySelector("h1").textContent;
    for (let i = 0; i < 100; i++) {
      globalThis.session.sendEvent("add1ToCount");
    }
    return {
      start: start,
      mid: mid,
      end: globalThis.memoryBytes(),
      text: text,
      flat: document.querySelector("h1").textContent,
    };
  });
  await browser.close();
  if (soaked.text !== "10001" || soaked.flat !== "10101") {
    fail(name + " soak text " + soaked.text + " then " + soaked.flat);
  }
  if (soaked.end !== soaked.mid) {
    fail(name + " memory grew after the high water " + soaked.mid + " -> " + soaked.end);
  }
  if (soaked.mid - soaked.start > 131072) {
    fail(name + " memory grew " + (soaked.mid - soaked.start) + " across 10000 events");
  }
  process.stdout.write(
    name + " clicks 0 -> 1 -> 2 -> 1; soak title " + soaked.text +
    "; memory " + before + " -> " + soaked.mid + " -> " + soaked.end + "\n",
  );
}

const htmlBytes = Buffer.byteLength(pageHtml());
process.stdout.write("screen proof page " + htmlBytes + " bytes\n");
await prove("chromium", chromium);
await prove("webkit", webkit);
process.stdout.write("screen proof: ok\n");
