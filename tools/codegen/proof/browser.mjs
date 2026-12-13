/**
 * Run a junebug wasm32-unknown-unknown module in headless Chrome.
 *
 * Node's WebAssembly.instantiate does not count as the browser proof.
 * This process writes an HTML page, launches Chrome, and copies the page's
 * recorded stdout, stderr, and status back to this process.
 *
 *   node tools/codegen/proof/browser.mjs program.wasm
 */

import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { existsSync } from "node:fs";

const wasmPath = process.argv[2];
if (!wasmPath) {
  process.stderr.write("usage: browser.mjs program.wasm\n");
  process.exit(2);
}

const chrome = findChrome();
if (!chrome) {
  process.stderr.write("headless Chrome/Chromium was not found\n");
  process.exit(2);
}

const bytes = readFileSync(wasmPath);
const b64 = bytes.toString("base64");
const dir = mkdtempSync(join(tmpdir(), "jb-browser-"));
const htmlPath = join(dir, "run.html");
writeFileSync(htmlPath, page(b64));

const result = spawnSync(
  chrome,
  [
    "--headless=new",
    "--disable-gpu",
    "--no-sandbox",
    "--virtual-time-budget=10000",
    "--dump-dom",
    htmlPath,
  ],
  { encoding: "utf8", maxBuffer: 32 * 1024 * 1024 },
);

const dom = result.stdout || "";
const status = grab(dom, "jb-status");
const stdout = grab(dom, "jb-stdout");
const stderr = grab(dom, "jb-stderr");
if (status == null || stdout == null || stderr == null) {
  process.stderr.write(result.stderr || "");
  process.stderr.write(dom.slice(0, 2000));
  process.stderr.write("\nbrowser harness could not read the page\n");
  process.exit(2);
}

process.stdout.write(Buffer.from(stdout, "base64"));
process.stderr.write(Buffer.from(stderr, "base64"));
process.exit(Number(status));

function grab(html, id) {
  const mark = `id="${id}">`;
  const at = html.indexOf(mark);
  if (at < 0) {
    return null;
  }
  const start = at + mark.length;
  const end = html.indexOf("</pre>", start);
  if (end < 0) {
    return null;
  }
  return html.slice(start, end);
}

function findChrome() {
  const names = [
    process.env.JB_CHROME,
    "/usr/bin/google-chrome",
    "/usr/bin/google-chrome-stable",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
  ].filter(Boolean);
  for (const name of names) {
    if (name.includes("/") && existsSync(name)) {
      return name;
    }
  }
  return null;
}

function page(wasmB64) {
  return `<!doctype html>
<html><body>
<pre id="jb-status"></pre>
<pre id="jb-stdout"></pre>
<pre id="jb-stderr"></pre>
<script>
const bytes = Uint8Array.from(atob(${JSON.stringify(wasmB64)}), c => c.charCodeAt(0));
let stdout = "";
let stderr = "";
let panicked = false;
let instance;
function readMem(ptr, len) {
  const mem = new Uint8Array(instance.exports.memory.buffer);
  const n = len < 0 ? 0 : len;
  return new TextDecoder("utf-8").decode(mem.subarray(ptr >>> 0, (ptr + n) >>> 0));
}
function encode(text) {
  const raw = new TextEncoder().encode(text);
  let s = "";
  for (let i = 0; i < raw.length; i++) s += String.fromCharCode(raw[i]);
  return btoa(s);
}
const imports = {
  jb: {
    jb_print(ptr, len) { stdout += readMem(ptr, len); },
    jb_panic(ptr, len) { panicked = true; stderr += readMem(ptr, len); },
    jb_state(ptr, len) { stdout += ""; void ptr; void len; },
    jb_random(ptr, len) {
      const n = len < 0 ? 0 : len;
      if (n === 0) return 0;
      const mem = new Uint8Array(instance.exports.memory.buffer);
      const start = ptr >>> 0;
      crypto.getRandomValues(mem.subarray(start, (start + n) >>> 0));
      return 0;
    }
  }
};
try {
  const module = new WebAssembly.Module(bytes);
  instance = new WebAssembly.Instance(module, imports);
  let status = 0;
  try {
    status = instance.exports.jb_entry() | 0;
  } catch (err) {
    const code = instance.exports.jb_halt_code_get ? instance.exports.jb_halt_code_get() : 0;
    status = panicked || code === 70 ? 70 : 71;
    if (!panicked && !stderr) stderr += String(err);
  }
  if (status === 1 && instance.exports.jb_fail_len && instance.exports.jb_fail_ptr) {
    const n = instance.exports.jb_fail_len() | 0;
    const p = instance.exports.jb_fail_ptr() | 0;
    if (n > 0) stderr += readMem(p, n);
  }
  document.getElementById("jb-status").textContent = String(status);
  document.getElementById("jb-stdout").textContent = encode(stdout);
  document.getElementById("jb-stderr").textContent = encode(stderr);
} catch (err) {
  document.getElementById("jb-status").textContent = "71";
  document.getElementById("jb-stdout").textContent = encode("");
  document.getElementById("jb-stderr").textContent = encode(String(err));
}
</script>
</body></html>
`;
}
