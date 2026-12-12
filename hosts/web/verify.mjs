/**
 * Compile hello, counter, and pq.jb to wasm32-unknown-unknown and run them
 * through hosts/web/host.mjs in Node, then in headless Chrome when it exists.
 */
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  ABI_MAJOR,
  appendAbiMajor,
  boundaryShape,
  capabilityBag,
  execute,
  moduleAbiMajor,
} from "./host.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const hostSource = readFileSync(new URL("./host.mjs", import.meta.url), "utf8");

const programs = [
  {
    name: "hello",
    src: join(root, "examples/01-hello/main.jb"),
    expected: readFileSync(join(root, "examples/01-hello/expected.txt"), "utf8"),
    random: false,
  },
  {
    name: "counter",
    src: join(root, "examples/05-counter/main.jb"),
    expected: readFileSync(join(root, "examples/05-counter/expected.txt"), "utf8"),
    random: false,
  },
  {
    name: "pq",
    src: join(root, "tools/codegen/proof/pq.jb"),
    expected: "pq ok\n",
    random: true,
  },
];

function fail(message) {
  process.stderr.write(message + "\n");
  process.exit(1);
}

function codegenBin() {
  if (process.env.JB_CODEGEN) {
    return process.env.JB_CODEGEN;
  }
  const bin = join(root, "tools/target/release/jb-codegen");
  if (existsSync(bin)) {
    return bin;
  }
  const built = spawnSync(
    "cargo",
    ["build", "--release", "-p", "jb-codegen", "--manifest-path", join(root, "tools/Cargo.toml")],
    { stdio: "inherit" },
  );
  if (built.status !== 0) {
    fail("cargo build -p jb-codegen failed");
  }
  return bin;
}

function codegenEnv() {
  const env = { ...process.env };
  if (!env.JB_WASM_LD) {
    const candidates = ["/usr/bin/wasm-ld", "/usr/bin/wasm-ld-18", "/usr/lib/llvm-18/bin/wasm-ld"];
    for (const path of candidates) {
      if (existsSync(path)) {
        env.JB_WASM_LD = path;
        break;
      }
    }
  }
  return env;
}

function compileWasm(program, dir) {
  const out = join(dir, program.name + ".wasm");
  const result = spawnSync(
    codegenBin(),
    ["--target", "wasm32-unknown-unknown", "--opt", "2", "--debug", "-o", out, program.src],
    { env: codegenEnv(), encoding: "utf8" },
  );
  if (result.status !== 0) {
    process.stderr.write(result.stdout || "");
    process.stderr.write(result.stderr || "");
    fail("jb-codegen wasm32-unknown-unknown failed for " + program.name);
  }
  return new Uint8Array(readFileSync(out));
}

function assertRun(label, bytes, expected, requireRandom) {
  const major = moduleAbiMajor(bytes);
  if (major !== ABI_MAJOR) {
    fail(label + " is not ABI " + ABI_MAJOR + ": " + JSON.stringify(boundaryShape(bytes)));
  }
  const bag = capabilityBag();
  const result = execute(bytes, bag);
  if (result.status !== 0 || result.stdout !== expected) {
    fail(
      label + " status " + result.status +
      "\nstdout " + JSON.stringify(result.stdout) +
      "\nexpected " + JSON.stringify(expected) +
      "\nstderr " + JSON.stringify(result.stderr),
    );
  }
  if (requireRandom && result.randomFills < 1) {
    fail(label + " did not call the random capability");
  }
  if (!requireRandom && result.randomFills !== 0) {
    fail(label + " called random " + result.randomFills + " times");
  }
  process.stdout.write(
    "web node " + label + ": status " + result.status +
    " bytes " + Buffer.byteLength(result.stdout) +
    " randomFills " + result.randomFills + "\n",
  );
  return result;
}

function assertMismatch(bytes) {
  const tagged = appendAbiMajor(bytes, 2);
  if (moduleAbiMajor(tagged) !== 2) {
    fail("appended junebug-abi section did not read back as major 2");
  }
  const real = {
    Module: WebAssembly.Module,
    Instance: WebAssembly.Instance,
    instantiate: WebAssembly.instantiate,
    compile: WebAssembly.compile,
  };
  let calls = 0;
  function boom() {
    calls += 1;
    throw new Error("wasm instantiated");
  }
  WebAssembly.Module = boom;
  WebAssembly.Instance = boom;
  WebAssembly.instantiate = boom;
  WebAssembly.compile = boom;
  let caught = null;
  try {
    execute(tagged, capabilityBag());
  } catch (err) {
    caught = err;
  } finally {
    WebAssembly.Module = real.Module;
    WebAssembly.Instance = real.Instance;
    WebAssembly.instantiate = real.instantiate;
    WebAssembly.compile = real.compile;
  }
  if (!caught || caught.code !== "ABI_MISMATCH") {
    fail("ABI mismatch did not fail: " + caught);
  }
  if (calls !== 0) {
    fail("ABI mismatch reached WebAssembly (" + calls + " calls)");
  }
  process.stdout.write("web node abi-mismatch: rejected major 2 before instantiation\n");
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
    if (existsSync(name)) {
      return name;
    }
  }
  return null;
}

function classicHost(source) {
  if (/^\s*import\s/m.test(source)) {
    fail("host.mjs must stay import-free so the Chrome page can inline it");
  }
  return source.replace(/^export /gm, "") +
    "\nglobalThis.JunebugHost = { ABI_MAJOR, moduleAbiMajor, appendAbiMajor, execute, capabilityBag };\n";
}

function grab(html, id) {
  const mark = 'id="' + id + '">';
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

function runChrome(chrome, program, bytes) {
  const dir = mkdtempSync(join(tmpdir(), "jb-host-chrome-"));
  const b64 = Buffer.from(bytes).toString("base64");
  const html = "<!doctype html><html><body>\n" +
    '<pre id="jb-status"></pre>\n' +
    '<pre id="jb-stdout"></pre>\n' +
    '<pre id="jb-stderr"></pre>\n' +
    '<pre id="jb-random"></pre>\n' +
    "<script>\n" +
    classicHost(hostSource) +
    "const bytes = Uint8Array.from(atob(" + JSON.stringify(b64) + "), function (c) { return c.charCodeAt(0); });\n" +
    "const bag = capabilityBag();\n" +
    "let status = \"71\";\n" +
    "let stdout = \"\";\n" +
    "let stderr = \"\";\n" +
    "let randomFills = 0;\n" +
    "try {\n" +
    "  const result = execute(bytes, bag);\n" +
    "  status = String(result.status);\n" +
    "  stdout = result.stdout;\n" +
    "  stderr = result.stderr;\n" +
    "  randomFills = result.randomFills;\n" +
    "} catch (err) {\n" +
    "  stderr = String(err);\n" +
    "}\n" +
    "function encode(text) {\n" +
    "  const raw = new TextEncoder().encode(text);\n" +
    "  let s = \"\";\n" +
    "  const chunk = 0x8000;\n" +
    "  for (let i = 0; i < raw.length; i += chunk) {\n" +
    "    const part = raw.subarray(i, i + chunk);\n" +
    "    let piece = \"\";\n" +
    "    for (let j = 0; j < part.length; j++) piece += String.fromCharCode(part[j]);\n" +
    "    s += piece;\n" +
    "  }\n" +
    "  return btoa(s);\n" +
    "}\n" +
    "document.getElementById(\"jb-status\").textContent = status;\n" +
    "document.getElementById(\"jb-stdout\").textContent = encode(stdout);\n" +
    "document.getElementById(\"jb-stderr\").textContent = encode(stderr);\n" +
    "document.getElementById(\"jb-random\").textContent = String(randomFills);\n" +
    "</script>\n</body></html>\n";
  const htmlPath = join(dir, "run.html");
  writeFileSync(htmlPath, html);
  const result = spawnSync(
    chrome,
    [
      "--headless=new",
      "--disable-gpu",
      "--no-sandbox",
      "--disable-dev-shm-usage",
      "--virtual-time-budget=120000",
      "--dump-dom",
      htmlPath,
    ],
    { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
  );
  const dom = result.stdout || "";
  const status = grab(dom, "jb-status");
  const stdoutB64 = grab(dom, "jb-stdout");
  const stderrB64 = grab(dom, "jb-stderr");
  const randomText = grab(dom, "jb-random");
  if (status == null || stdoutB64 == null || stderrB64 == null || randomText == null) {
    process.stderr.write(result.stderr || "");
    process.stderr.write(dom.slice(0, 2000) + "\n");
    fail("chrome did not return a result for " + program.name);
  }
  const stdout = Buffer.from(stdoutB64, "base64").toString("utf8");
  const stderr = Buffer.from(stderrB64, "base64").toString("utf8");
  const randomFills = Number(randomText);
  if (status !== "0" || stdout !== program.expected) {
    fail(
      "chrome " + program.name + " status " + status +
      "\nstdout " + JSON.stringify(stdout) +
      "\nexpected " + JSON.stringify(program.expected) +
      "\nstderr " + JSON.stringify(stderr),
    );
  }
  if (program.random && !(randomFills > 0)) {
    fail("chrome " + program.name + " did not call the random capability");
  }
  process.stdout.write(
    "web chrome " + program.name + ": status " + status +
    " bytes " + Buffer.byteLength(stdout) +
    " randomFills " + randomFills + "\n",
  );
}

function assertBoundaryFile() {
  const dts = readFileSync(join(root, "tools/codegen/proof/junebug-host.d.ts"), "utf8");
  for (const name of ["jb_print", "jb_panic", "jb_paint", "jb_random", "jb_entry", "JunebugImports"]) {
    if (!dts.includes(name)) {
      fail("junebug-host.d.ts is missing " + name);
    }
  }
}

function assertWebCrypto() {
  const probe = new Uint8Array(16);
  const bag = capabilityBag();
  const rc = bag.random.fill(probe);
  if (rc !== 0 || probe.every(function (byte) { return byte === 0; })) {
    fail("random capability did not fill from crypto.getRandomValues");
  }
  process.stdout.write("web random: crypto.getRandomValues filled 16 bytes\n");
}

const dir = mkdtempSync(join(tmpdir(), "jb-host-web-"));
assertBoundaryFile();
assertWebCrypto();
const built = programs.map(function (program) {
  process.stderr.write("compile " + program.name + "\n");
  return { program: program, bytes: compileWasm(program, dir) };
});
for (const item of built) {
  assertRun(item.program.name, item.bytes, item.program.expected, item.program.random);
}
assertMismatch(built[0].bytes);
const chrome = findChrome();
if (!chrome) {
  process.stdout.write("web chrome: skipped (headless Chrome was not found)\n");
} else {
  for (const item of built) {
    runChrome(chrome, item.program, item.bytes);
  }
}
process.stdout.write("web: ok\n");
