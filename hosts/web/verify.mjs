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
  ABI_MINOR,
  appendAbiMajor,
  boundaryShape,
  capabilityBag,
  decodeState,
  decodeView,
  execute,
  hostAccepts,
  jb_host_abi_check,
  moduleAbi,
  moduleAbiMajor,
  mount,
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
    { stdio: "inherit", cwd: join(root, "tools") },
  );
  if (built.status !== 0) {
    fail("cargo build -p jb-codegen failed");
  }
  return bin;
}

function codegenEnv() {
  const env = { ...process.env };
  const candidates = [
    env.JB_WASM_LD,
    "/usr/bin/wasm-ld",
    "/usr/bin/wasm-ld-18",
    "/usr/lib/llvm-18/bin/wasm-ld",
  ].filter(Boolean);
  delete env.JB_WASM_LD;
  for (const path of candidates) {
    if (existsSync(path)) {
      env.JB_WASM_LD = path;
      break;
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
  const tagged = appendAbiMajor(bytes, 3);
  if (moduleAbiMajor(tagged) !== 3) {
    fail("appended junebug-abi section did not read back as major 3");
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
  process.stdout.write("web node abi-mismatch: rejected major 3 before instantiation\n");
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
    "\nglobalThis.JunebugHost = { ABI_MAJOR, ABI_MINOR, moduleAbiMajor, moduleAbi, appendAbiMajor, execute, capabilityBag, mount, decodeState, encodeEvent, jb_host_abi_check, hostAccepts };\n";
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
  for (const name of ["jb_print", "jb_panic", "jb_state", "jb_view", "jb_random", "jb_entry", "JunebugImports"]) {
    if (!dts.includes(name)) {
      fail("junebug-host.d.ts is missing " + name);
    }
  }
  if (dts.includes("jb_paint")) {
    fail("junebug-host.d.ts still names jb_paint");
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

const INITIAL_STATE = { count: 0 };

function countOf(bytes) {
  const value = decodeState(bytes);
  if (!value || typeof value.count !== "number") {
    fail("state is not a count record " + JSON.stringify(value));
  }
  return String(value.count);
}

function assertHelloSurface(bytes) {
  const abi = moduleAbi(bytes);
  if (abi.major !== 2 || abi.minor !== 0) {
    fail("hello presented " + abi.major + "." + abi.minor + ", want 2.0");
  }
  const shape = boundaryShape(bytes);
  for (const name of ["jb_event", "jb_event_buf_ptr", "jb_event_buf_cap"]) {
    if (shape.exports.includes(name)) {
      fail("hello exports " + name);
    }
  }
  if (shape.imports.includes("jb.jb_state") || shape.imports.includes("jb.jb_paint")) {
    fail("hello imports a state or paint symbol");
  }
  process.stdout.write("web node hello-surface: ABI 2.0, no event exports\n");
}

function assertAbiPredicate() {
  if (!hostAccepts(2, 1, 2, 0) || !hostAccepts(2, 1, 2, 1) ||
      hostAccepts(2, 1, 2, 2) || hostAccepts(2, 1, 1, 0)) {
    fail("a 2.1 host must accept 2.0 and 2.1, and reject 2.2 and 1.0");
  }
  jb_host_abi_check(2, 0);
  jb_host_abi_check(2, 1);
  for (const pair of [[2, 2], [1, 0], [1, 1], [3, 0]]) {
    let threw = false;
    try {
      jb_host_abi_check(pair[0], pair[1]);
    } catch (err) {
      threw = err.code === "ABI_MISMATCH";
    }
    if (!threw) {
      fail("jb_host_abi_check accepted " + pair.join("."));
    }
  }
  process.stdout.write("web node abi-2.1: accepts 2.0 and 2.1, rejects 2.2, 1.0, 1.1, and 3.0\n");
}

function viewOf(session) {
  const decoded = decodeView(session.views[session.views.length - 1]);
  if (!decoded.schema || decoded.schema.version !== 1) {
    fail("view schema version");
  }
  const root = decoded.schema.types[decoded.schema.root];
  if (!root || root.kind !== "Record") {
    fail("view schema root " + JSON.stringify(root));
  }
  const roles = decoded.items.map(function (item) { return item.role; });
  if (roles.join(" ") !== "title button button") {
    fail("view roles " + roles.join(" "));
  }
  return decoded;
}

function assertScreen(bytes) {
  const abi = moduleAbi(bytes);
  if (abi.major !== ABI_MAJOR || abi.minor !== ABI_MINOR) {
    fail("screen presented " + abi.major + "." + abi.minor);
  }
  const shape = boundaryShape(bytes);
  for (const name of ["jb_event", "jb_event_buf_ptr", "jb_event_buf_cap", "memory", "jb_entry"]) {
    if (!shape.exports.includes(name)) {
      fail("screen is missing export " + name);
    }
  }
  if (!shape.imports.includes("jb.jb_state")) {
    fail("screen does not import jb_state");
  }
  if (!shape.imports.includes("jb.jb_view")) {
    fail("screen does not import jb_view");
  }
  if (shape.imports.includes("jb.jb_paint")) {
    fail("screen still imports jb_paint");
  }
  const session = mount(bytes, null);
  if (session.status !== 0) {
    fail("screen entry status " + session.status + " stderr " + session.stderr);
  }
  const first = decodeState(session.states[0]);
  if (JSON.stringify(first) !== JSON.stringify(INITIAL_STATE)) {
    fail("initial state\n" + JSON.stringify(first));
  }
  function titleOf(s) {
    const decoded = viewOf(s);
    const title = decoded.items[0];
    if (title.id !== "title" || typeof title.text !== "string") {
      fail("title item " + JSON.stringify(title));
    }
    const plus = decoded.items[1];
    const minus = decoded.items[2];
    if (plus.id !== "add1ToCount" || plus.label !== "+" || plus.enabled !== true ||
        !plus.action || plus.action.role !== "available" || plus.action.token !== "add1ToCount") {
      fail("plus item " + JSON.stringify(plus));
    }
    if (minus.id !== "subtract1FromCount" || minus.label !== "-" || minus.enabled !== true ||
        !minus.action || minus.action.role !== "available" || minus.action.token !== "subtract1FromCount") {
      fail("minus item " + JSON.stringify(minus));
    }
    return title.text;
  }
  const titles = [titleOf(session)];
  session.sendEvent("add1ToCount");
  titles.push(titleOf(session));
  session.sendEvent("add1ToCount");
  titles.push(titleOf(session));
  session.sendEvent("subtract1FromCount");
  titles.push(titleOf(session));
  if (titles.join(" ") !== "0 1 2 1") {
    fail("screen titles " + titles.join(" "));
  }
  const quiet = mount(bytes, null);
  const before = quiet.states.length;
  quiet.instance.exports.jb_event(0, 0);
  if (quiet.states.length !== before || countOf(quiet.states[0]) !== "0" || titleOf(quiet) !== "0") {
    fail("empty jb_event changed the state");
  }
  quiet.sendEvent("add1ToCount");
  if (countOf(quiet.states[quiet.states.length - 1]) !== "1" || titleOf(quiet) !== "1") {
    fail("event after an empty call did not increment");
  }

  const soak = mount(bytes, null);
  const mem0 = soak.instance.exports.memory.buffer.byteLength;
  for (let i = 0; i < 10000; i++) {
    soak.sendEvent("add1ToCount");
  }
  const mem10000 = soak.instance.exports.memory.buffer.byteLength;
  if (countOf(soak.states[soak.states.length - 1]) !== "10000" || titleOf(soak) !== "10000") {
    fail("soak count " + countOf(soak.states[soak.states.length - 1]));
  }
  for (let i = 0; i < 100; i++) {
    soak.sendEvent("add1ToCount");
  }
  const memFlat = soak.instance.exports.memory.buffer.byteLength;
  if (memFlat !== mem10000 || mem0 !== mem10000) {
    fail("memory grew " + mem0 + " -> " + mem10000 + " -> " + memFlat);
  }
  if (countOf(soak.states[soak.states.length - 1]) !== "10100" || titleOf(soak) !== "10100") {
    fail("flat-region count " + countOf(soak.states[soak.states.length - 1]));
  }
  process.stdout.write(
    "web node screen: 0 -> 1 -> 2 -> 1, soak count 10000, memory " +
    mem0 + " -> " + mem10000 + " -> " + memFlat + "\n",
  );

  const over = mount(bytes, null);
  const cap = over.instance.exports.jb_event_buf_cap() | 0;
  if (cap !== 65536) {
    fail("jb_event_buf_cap " + cap);
  }
  let overThrew = false;
  try {
    over.instance.exports.jb_event(over.instance.exports.jb_event_buf_ptr(), cap + 1);
  } catch (err) {
    overThrew = true;
  }
  if (!overThrew || !over.bag.state.stderr.includes("event too long")) {
    fail("oversize event did not trap: " + JSON.stringify(over.bag.state.stderr));
  }
  const layout = mount(bytes, null);
  const ptr = layout.instance.exports.jb_event_buf_ptr() >>> 0;
  const mem = new Uint8Array(layout.instance.exports.memory.buffer);
  mem[ptr] = 1;
  mem[ptr + 1] = 100;
  let layoutThrew = false;
  try {
    layout.instance.exports.jb_event(ptr, 5);
  } catch (err) {
    layoutThrew = true;
  }
  if (!layoutThrew || !layout.bag.state.stderr.includes("event layout")) {
    fail("truncated event did not trap: " + JSON.stringify(layout.bag.state.stderr));
  }
  process.stdout.write("web node screen: oversize and truncated events trap\n");

  const early = mount(bytes, null, { entry: false });
  let earlyThrew = false;
  try {
    early.instance.exports.jb_event(0, 0);
  } catch (err) {
    earlyThrew = true;
  }
  if (!earlyThrew || !early.bag.state.stderr.includes("event before entry")) {
    fail("event before entry did not trap: " + JSON.stringify(early.bag.state.stderr));
  }
  process.stdout.write("web node screen: event before entry traps\n");
}

function assertShapes(bytes) {
  const session = mount(bytes, null);
  if (session.status !== 0) {
    fail("shapes entry status " + session.status + " stderr " + session.stderr);
  }
  const raw = new TextDecoder("utf-8").decode(session.states[0].subarray(1));
  const value = decodeState(session.states[0]);
  const want = {
    n: 2,
    ok: true,
    ratio: 1.5,
    line: "hi",
    nums: [1, 2],
    tags: { a: 1, b: 2 },
    mood: { reading: { title: "x" } },
  };
  if (JSON.stringify(value) !== JSON.stringify(want)) {
    fail("shapes state " + raw);
  }
  process.stdout.write("web node shapes: " + raw + "\n");
}

function assertTextSoak(bytes) {
  const soak = mount(bytes, null);
  if (soak.status !== 0) {
    fail("note entry status " + soak.status + " stderr " + soak.stderr);
  }
  const lineOf = function (bytes) {
    return decodeState(bytes).line;
  };
  if (lineOf(soak.states[0]) !== "a") {
    fail("note start " + lineOf(soak.states[0]));
  }
  const mem0 = soak.instance.exports.memory.buffer.byteLength;
  for (let i = 0; i < 10000; i++) {
    soak.sendEvent("append");
  }
  const mem10000 = soak.instance.exports.memory.buffer.byteLength;
  const grown = "a" + "b".repeat(10000);
  if (lineOf(soak.states[soak.states.length - 1]) !== grown) {
    fail("note text did not persist across 10000 events");
  }
  for (let i = 0; i < 100; i++) {
    soak.sendEvent("append");
  }
  const memFlat = soak.instance.exports.memory.buffer.byteLength;
  if (lineOf(soak.states[soak.states.length - 1]) !== grown + "b".repeat(100)) {
    fail("note text did not persist across the flat region");
  }
  if (mem10000 !== memFlat) {
    fail("note memory grew in the flat region " + mem10000 + " -> " + memFlat);
  }
  process.stdout.write(
    "web node note: text record survived 10100 events, memory " +
    mem0 + " -> " + mem10000 + " -> " + memFlat + "\n",
  );
}

const dir = mkdtempSync(join(tmpdir(), "jb-host-web-"));
assertBoundaryFile();
assertWebCrypto();
assertAbiPredicate();
const built = programs.map(function (program) {
  process.stderr.write("compile " + program.name + "\n");
  return { program: program, bytes: compileWasm(program, dir) };
});
for (const item of built) {
  assertRun(item.program.name, item.bytes, item.program.expected, item.program.random);
}
assertHelloSurface(built[0].bytes);
assertMismatch(built[0].bytes);
process.stderr.write("compile screen\n");
const screenBytes = compileWasm(
  { name: "screen", src: join(root, "hosts/web/counter.jb") },
  dir,
);
assertScreen(screenBytes);
process.stderr.write("compile shapes\n");
const shapeBytes = compileWasm(
  { name: "shapes", src: join(root, "hosts/web/shapes.jb") },
  dir,
);
assertShapes(shapeBytes);
process.stderr.write("compile note\n");
const noteBytes = compileWasm(
  { name: "note", src: join(root, "hosts/web/note.jb") },
  dir,
);
assertTextSoak(noteBytes);
writeFileSync(join(dir, "screen.wasm"), screenBytes);
const chrome = findChrome();
if (!chrome) {
  process.stdout.write("web chrome: skipped (headless Chrome was not found)\n");
} else {
  for (const item of built) {
    runChrome(chrome, item.program, item.bytes);
  }
}
// screen-proof.mjs loads playwright/index.mjs from /tmp/jb-playwright.
if (!existsSync("/tmp/jb-playwright")) {
  process.stdout.write("web screen-proof: skipped (/tmp/jb-playwright was not found)\n");
} else {
  const proof = spawnSync(
    process.execPath,
    [join(root, "hosts/web/screen-proof.mjs"), join(dir, "screen.wasm")],
    { env: process.env, encoding: "utf8" },
  );
  process.stdout.write(proof.stdout || "");
  process.stderr.write(proof.stderr || "");
  if (proof.status !== 0) {
    fail("screen proof failed");
  }
}
process.stdout.write("web: ok\n");
