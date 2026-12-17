/**
 * Compile hello, counter, and pq.jb to wasm32-unknown-unknown and run them
 * through hosts/web/host.mjs in Node, then in headless Chrome when it exists.
 * Also compile the counter, shapes, note, contract, and effects fixtures and
 * check ABI 2.1: schema publication, payload actions, restore, and effects.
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
  decodeContract,
  decodeState,
  decodeTyped,
  encodeAction,
  encodeEvent,
  encodeTyped,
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

function same(a, b) {
  return JSON.stringify(a) === JSON.stringify(b);
}

function throwsWith(label, fn, part) {
  let caught = null;
  try {
    fn();
  } catch (err) {
    caught = err;
  }
  if (!caught) {
    fail(label + " did not throw");
  }
  const text = String(caught.message || caught);
  if (part && !text.includes(part)) {
    fail(label + " threw " + JSON.stringify(text) + ", want " + JSON.stringify(part));
  }
  return caught;
}

function tick() {
  return new Promise(function (resolve) {
    setTimeout(resolve, 0);
  });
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
    "\nglobalThis.JunebugHost = { ABI_MAJOR, ABI_MINOR, moduleAbiMajor, moduleAbi, appendAbiMajor, execute, capabilityBag, mount, decodeState, encodeEvent, decodeContract, decodeTyped, encodeTyped, encodeAction, jb_host_abi_check, hostAccepts };\n";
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
  for (const name of [
    "jb_print",
    "jb_panic",
    "jb_state",
    "jb_random",
    "jb_schema",
    "jb_effects",
    "jb_restore",
    "jb_entry",
    "JunebugImports",
  ]) {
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
  for (const name of ["jb_event", "jb_event_buf_ptr", "jb_event_buf_cap", "jb_restore"]) {
    if (shape.exports.includes(name)) {
      fail("hello exports " + name);
    }
  }
  for (const name of ["jb.jb_state", "jb.jb_paint", "jb.jb_schema", "jb.jb_effects"]) {
    if (shape.imports.includes(name)) {
      fail("hello imports " + name);
    }
  }
  process.stdout.write("web node hello-surface: ABI 2.0, no event exports\n");
}

function assertAbiPredicate() {
  if (!hostAccepts(2, 1, 2, 0) || !hostAccepts(2, 1, 2, 1) || hostAccepts(2, 1, 2, 2) || hostAccepts(2, 1, 1, 0)) {
    fail("a 2.1 host must accept 2.0 and 2.1 and reject 2.2 and 1.0");
  }
  if (hostAccepts(2, 0, 2, 1)) {
    fail("a 2.0 host must reject 2.1");
  }
  jb_host_abi_check(2, 0);
  jb_host_abi_check(2, 1);
  for (const pair of [[2, 2], [2, 3], [1, 0], [1, 1], [3, 0], [3, 1]]) {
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
  if (ABI_MAJOR !== 2 || ABI_MINOR !== 1) {
    fail("host contract is " + ABI_MAJOR + "." + ABI_MINOR + ", want 2.1");
  }
  process.stdout.write("web node abi-2.1: accepts 2.0 and 2.1, rejects 2.2, 2.3, 1.0, 1.1, and 3.x\n");
}

function fieldTypeOf(recordType, name, label) {
  if (!recordType || recordType.kind !== "Record") {
    fail(label + " state type is not a Record: " + JSON.stringify(recordType));
  }
  for (const field of recordType.fields || []) {
    if (field.name === name) {
      return field.type;
    }
  }
  fail(label + " record has no field " + name + ": " + JSON.stringify(recordType));
}

function actionOf(contract, name, label) {
  for (const action of contract.actions || []) {
    if (action.name === name) {
      return action;
    }
  }
  fail(label + " has no action " + name + ": " + JSON.stringify(contract.actions));
}

function assertCounterContract(session, label) {
  if (!session.contract) {
    fail(label + " did not publish a contract");
  }
  if (session.contract.version !== 1 || session.schema.version !== 1) {
    fail(label + " schema version " + JSON.stringify(session.schema.version));
  }
  if (session.contract.schema !== session.schema) {
    fail(label + " contract.schema does not point at the raw schema");
  }
  for (const name of ["add1ToCount", "subtract1FromCount"]) {
    actionOf(session.contract, name, label);
  }
  const countType = fieldTypeOf(session.contract.stateType, "count", label);
  if (countType.kind !== "Int") {
    fail(label + " count type is " + JSON.stringify(countType));
  }
  if (session.contract.request !== null || session.contract.requestType !== null) {
    fail(label + " counter contract unexpectedly has a request type");
  }
}

function assertScreen(bytes) {
  const abi = moduleAbi(bytes);
  if (abi.major !== 2 || abi.minor !== 1) {
    fail("screen presented " + abi.major + "." + abi.minor + ", want 2.1");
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
  if (!shape.imports.includes("jb.jb_schema")) {
    fail("screen does not import jb_schema");
  }
  if (shape.imports.includes("jb.jb_paint")) {
    fail("screen still imports jb_paint");
  }
  const session = mount(bytes, null);
  if (session.status !== 0) {
    fail("screen entry status " + session.status + " stderr " + session.stderr);
  }
  if (session.bag.state.contracts.length < 1) {
    fail("screen bag recorded no contracts");
  }
  if (session.bag.state.contracts[0][0] !== 1) {
    fail("screen schema payload does not start with format 1");
  }
  if (!same(decodeState(session.bag.state.contracts[0]), session.schema)) {
    fail("screen bag schema bytes do not decode to session.schema");
  }
  assertCounterContract(session, "screen");
  const first = decodeState(session.states[0]);
  if (JSON.stringify(first) !== JSON.stringify(INITIAL_STATE)) {
    fail("initial state\n" + JSON.stringify(first));
  }
  const decodedFirst = decodeTyped(session.contract, session.contract.state, first);
  if (!same(decodedFirst, { count: 0 })) {
    fail("decoded initial state " + JSON.stringify(decodedFirst));
  }
  const titles = [countOf(session.states[0])];
  session.sendEvent("add1ToCount");
  titles.push(countOf(session.states[session.states.length - 1]));
  session.sendEvent("add1ToCount");
  titles.push(countOf(session.states[session.states.length - 1]));
  session.sendEvent("subtract1FromCount");
  titles.push(countOf(session.states[session.states.length - 1]));
  if (titles.join(" ") !== "0 1 2 1") {
    fail("screen counts " + titles.join(" "));
  }
  const quiet = mount(bytes, null);
  const before = quiet.states.length;
  quiet.instance.exports.jb_event(0, 0);
  if (quiet.states.length !== before || countOf(quiet.states[0]) !== "0") {
    fail("empty jb_event changed the state");
  }
  quiet.sendEvent("add1ToCount");
  if (countOf(quiet.states[quiet.states.length - 1]) !== "1") {
    fail("event after an empty call did not increment");
  }

  const soak = mount(bytes, null);
  const mem0 = soak.instance.exports.memory.buffer.byteLength;
  for (let i = 0; i < 10000; i++) {
    soak.sendEvent("add1ToCount");
  }
  const mem10000 = soak.instance.exports.memory.buffer.byteLength;
  if (countOf(soak.states[soak.states.length - 1]) !== "10000") {
    fail("soak count " + countOf(soak.states[soak.states.length - 1]));
  }
  for (let i = 0; i < 100; i++) {
    soak.sendEvent("add1ToCount");
  }
  const memFlat = soak.instance.exports.memory.buffer.byteLength;
  if (memFlat !== mem10000 || mem0 !== mem10000) {
    fail("memory grew " + mem0 + " -> " + mem10000 + " -> " + memFlat);
  }
  if (countOf(soak.states[soak.states.length - 1]) !== "10100") {
    fail("flat-region count " + countOf(soak.states[soak.states.length - 1]));
  }
  process.stdout.write(
    "web node screen: contract 2.1, 0 -> 1 -> 2 -> 1, soak count 10000, memory " +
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
  const abi = moduleAbi(bytes);
  if (abi.major !== 2 || abi.minor !== 1) {
    fail("shapes presented " + abi.major + "." + abi.minor + ", want 2.1");
  }
  const shape = boundaryShape(bytes);
  if (!shape.imports.includes("jb.jb_schema")) {
    fail("shapes does not import jb_schema");
  }
  const session = mount(bytes, null);
  if (session.status !== 0) {
    fail("shapes entry status " + session.status + " stderr " + session.stderr);
  }
  if (!session.contract || session.contract.version !== 1) {
    fail("shapes did not publish a version 1 contract");
  }
  for (const name of ["n", "ok", "ratio", "line", "nums", "tags", "mood"]) {
    fieldTypeOf(session.contract.stateType, name, "shapes");
  }
  const moodType = fieldTypeOf(session.contract.stateType, "mood", "shapes");
  if (moodType.kind !== "Enum" || !same(moodType.cases.map(function (c) { return c.name; }), ["calm", "reading"])) {
    fail("shapes mood schema " + JSON.stringify(moodType));
  }
  actionOf(session.contract, "stay", "shapes");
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
  const decoded = decodeTyped(session.contract, session.contract.state, value);
  if (!same(decoded.mood, { role: "reading", title: "x" })) {
    fail("shapes decoded mood " + JSON.stringify(decoded.mood));
  }
  process.stdout.write("web node shapes: ABI 2.1, contract public, " + raw + "\n");
}

function assertTextSoak(bytes) {
  const abi = moduleAbi(bytes);
  if (abi.major !== 2 || abi.minor !== 1) {
    fail("note presented " + abi.major + "." + abi.minor + ", want 2.1");
  }
  const shape = boundaryShape(bytes);
  if (!shape.imports.includes("jb.jb_schema")) {
    fail("note does not import jb_schema");
  }
  const soak = mount(bytes, null);
  if (soak.status !== 0) {
    fail("note entry status " + soak.status + " stderr " + soak.stderr);
  }
  if (!soak.contract || soak.contract.version !== 1) {
    fail("note did not publish a version 1 contract");
  }
  const lineType = fieldTypeOf(soak.contract.stateType, "line", "note");
  if (lineType.kind !== "Text") {
    fail("note line type " + JSON.stringify(lineType));
  }
  actionOf(soak.contract, "append", "note");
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
    "web node note: ABI 2.1, contract public, text record survived 10100 events, memory " +
    mem0 + " -> " + mem10000 + " -> " + memFlat + "\n",
  );
}

function parseEnvelope(bytes) {
  const raw = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes);
  if (raw.length < 5) {
    fail("envelope too short: " + raw.length);
  }
  const dv = new DataView(raw.buffer, raw.byteOffset, raw.byteLength);
  const version = raw[0];
  const nameLen = dv.getUint32(1, true);
  if (5 + nameLen > raw.length) {
    fail("envelope name length " + nameLen + " exceeds " + raw.length);
  }
  const name = new TextDecoder("utf-8").decode(raw.subarray(5, 5 + nameLen));
  if (version === 1) {
    if (raw.length !== 5 + nameLen) {
      fail("v1 envelope has trailing bytes");
    }
    return { version: 1, name: name, payload: null, payloadText: null };
  }
  if (version !== 2) {
    fail("unknown envelope version " + version);
  }
  let at = 5 + nameLen;
  if (at + 4 > raw.length) {
    fail("v2 envelope missing payload length");
  }
  const payloadLen = dv.getUint32(at, true);
  at += 4;
  if (at + payloadLen !== raw.length) {
    fail("v2 envelope payload length mismatch");
  }
  const payloadText = new TextDecoder("utf-8").decode(raw.subarray(at, at + payloadLen));
  return { version: 2, name: name, payload: JSON.parse(payloadText), payloadText: payloadText };
}

function encodeSnapshot(value) {
  const body = new TextEncoder().encode(JSON.stringify(value));
  const out = new Uint8Array(1 + body.length);
  out[0] = 1;
  out.set(body, 1);
  return out;
}

function snapshotFromText(text) {
  const body = new TextEncoder().encode(text);
  const out = new Uint8Array(1 + body.length);
  out[0] = 1;
  out.set(body, 1);
  return out;
}

function assertContractModule(bytes) {
  const abi = moduleAbi(bytes);
  if (abi.major !== 2 || abi.minor !== 1) {
    fail("contract presented " + abi.major + "." + abi.minor + ", want 2.1");
  }
  const shape = boundaryShape(bytes);
  if (!shape.imports.includes("jb.jb_schema")) {
    fail("contract does not import jb_schema");
  }
  if (!shape.exports.includes("jb_restore")) {
    fail("contract does not export jb_restore");
  }
  for (const name of ["jb_event", "jb_event_buf_ptr", "jb_event_buf_cap"]) {
    if (!shape.exports.includes(name)) {
      fail("contract is missing export " + name);
    }
  }

  const session = mount(bytes, null);
  if (session.status !== 0) {
    fail("contract entry status " + session.status + " stderr " + session.stderr);
  }
  const contract = session.contract;
  if (!contract) {
    fail("contract module did not publish a contract");
  }
  if (contract.version !== 1 || session.schema.version !== 1) {
    fail("contract schema version " + JSON.stringify(session.schema.version));
  }
  if (!same(contract.actions.map(function (a) { return a.name; }), ["add", "say", "reset", "setNote", "setMood"])) {
    fail("contract actions " + JSON.stringify(contract.actions.map(function (a) { return a.name; })));
  }
  if (contract.request !== null || contract.requestType !== null) {
    fail("contract request type " + JSON.stringify(contract.request));
  }
  const addAction = actionOf(contract, "add", "contract");
  if (addAction.fields.length !== 1 || addAction.fields[0].name !== "amount" || addAction.fields[0].type.kind !== "Int") {
    fail("contract add action " + JSON.stringify(addAction));
  }
  const sayAction = actionOf(contract, "say", "contract");
  if (sayAction.fields.length !== 1 || sayAction.fields[0].name !== "text" || sayAction.fields[0].type.kind !== "Text") {
    fail("contract say action " + JSON.stringify(sayAction));
  }
  const resetAction = actionOf(contract, "reset", "contract");
  if (resetAction.fields.length !== 0) {
    fail("contract reset action " + JSON.stringify(resetAction));
  }
  const noteAction = actionOf(contract, "setNote", "contract");
  if (noteAction.fields.length !== 1 || noteAction.fields[0].name !== "note" || noteAction.fields[0].type.kind !== "Record") {
    fail("contract setNote action " + JSON.stringify(noteAction));
  }
  const moodAction = actionOf(contract, "setMood", "contract");
  if (moodAction.fields.length !== 1 || moodAction.fields[0].name !== "mood" || moodAction.fields[0].type.kind !== "Enum") {
    fail("contract setMood action " + JSON.stringify(moodAction));
  }
  for (const name of ["count", "text", "items", "tags", "mood", "note"]) {
    fieldTypeOf(contract.stateType, name, "contract");
  }
  const countType = fieldTypeOf(contract.stateType, "count", "contract");
  const textType = fieldTypeOf(contract.stateType, "text", "contract");
  const itemsType = fieldTypeOf(contract.stateType, "items", "contract");
  const tagsType = fieldTypeOf(contract.stateType, "tags", "contract");
  const moodType = fieldTypeOf(contract.stateType, "mood", "contract");
  const noteType = fieldTypeOf(contract.stateType, "note", "contract");
  if (countType.kind !== "Int" || textType.kind !== "Text" || itemsType.kind !== "List" || tagsType.kind !== "Map") {
    fail("contract state field kinds " + JSON.stringify(contract.stateType));
  }
  if (moodType.kind !== "Enum" || noteType.kind !== "Or" || noteType.failed !== null) {
    fail("contract mood/note schema " + JSON.stringify(contract.stateType));
  }

  const wantInitial = {
    count: 0,
    text: "",
    items: ["a"],
    tags: { a: 1 },
    mood: "calm",
    note: null,
  };
  const wantDecoded = {
    count: 0,
    text: "",
    items: ["a"],
    tags: { a: 1 },
    mood: { role: "calm" },
    note: null,
  };
  if (!same(decodeState(session.states[0]), wantInitial)) {
    fail("contract initial state " + JSON.stringify(decodeState(session.states[0])));
  }
  if (!same(decodeTyped(contract, contract.state, decodeState(session.states[0])), wantDecoded)) {
    fail("contract decoded initial state " +
      JSON.stringify(decodeTyped(contract, contract.state, decodeState(session.states[0]))));
  }
  if (session.bag.state.contracts.length < 1 || session.bag.state.contracts[0][0] !== 1) {
    fail("contract bag recorded contracts " + JSON.stringify(session.bag.state.contracts.length));
  }
  if (!same(decodeState(session.bag.state.contracts[0]), session.schema)) {
    fail("contract bag schema bytes do not decode to session.schema");
  }
  for (const list of session.requests) {
    if (!same(list, [])) {
      fail("contract module without request produced a request list " + JSON.stringify(list));
    }
  }
  if (session.effects.performed.length !== 0) {
    fail("contract module without request performed effects");
  }

  // Schema validation errors.
  throwsWith("decodeContract version 2", function () {
    decodeContract({ version: 2, types: [], state: 0, action: 0, request: null });
  }, "version");
  throwsWith("decodeContract non-enum action", function () {
    decodeContract({
      version: 1,
      types: [{ kind: "Int" }, { kind: "Enum", cases: [] }],
      state: 0,
      action: 0,
      request: null,
    });
  }, "Enum");
  throwsWith("decodeContract missing type id", function () {
    decodeContract({
      version: 1,
      types: [{ kind: "Enum", cases: [] }],
      state: 7,
      action: 0,
      request: null,
    });
  }, "type id");

  // decodeTyped validation.
  throwsWith("decodeTyped wrong count type", function () {
    decodeTyped(contract, contract.state, Object.assign({}, wantInitial, { count: "nope" }));
  }, "Int");
  throwsWith("decodeTyped unknown mood case", function () {
    decodeTyped(contract, contract.state, Object.assign({}, wantInitial, { mood: "angry" }));
  }, "unknown case");
  throwsWith("decodeTyped missing record field", function () {
    const bad = Object.assign({}, wantInitial);
    delete bad.text;
    decodeTyped(contract, contract.state, bad);
  }, "missing field");
  throwsWith("decodeTyped extra record field", function () {
    decodeTyped(contract, contract.state, Object.assign({}, wantInitial, { extra: 1 }));
  }, "unknown field");
  if (!same(decodeTyped(contract, noteType, null), null)) {
    fail("decodeTyped maybe nothing");
  }
  if (!same(decodeTyped(contract, noteType, { ok: { title: "t", stars: 1 } }), { ok: { title: "t", stars: 1 } })) {
    fail("decodeTyped maybe ok");
  }
  if (!same(encodeTyped(contract, noteType, null), null)) {
    fail("encodeTyped maybe nothing");
  }
  if (!same(encodeTyped(contract, noteType, { title: "t", stars: 1 }), { ok: { title: "t", stars: 1 } })) {
    fail("encodeTyped maybe plain ok");
  }
  if (!same(encodeTyped(contract, noteType, { ok: { title: "t", stars: 1 } }), { ok: { title: "t", stars: 1 } })) {
    fail("encodeTyped maybe decoded ok");
  }
  if (!same(encodeTyped(contract, countType, 5), 5)) {
    fail("encodeTyped Int");
  }
  throwsWith("encodeTyped float for Int", function () {
    encodeTyped(contract, countType, 1.5);
  }, "Int");
  throwsWith("encodeTyped string for Int", function () {
    encodeTyped(contract, countType, "5");
  }, "Int");
  if (!same(encodeTyped(contract, noteAction.fields[0].type, { title: "t", stars: 2 }), { title: "t", stars: 2 })) {
    fail("encodeTyped Record");
  }
  throwsWith("encodeTyped Record missing field", function () {
    encodeTyped(contract, noteAction.fields[0].type, { title: "t" });
  }, "missing field");
  throwsWith("encodeTyped Record unknown field", function () {
    encodeTyped(contract, noteAction.fields[0].type, { title: "t", stars: 2, extra: 1 });
  }, "unknown field");
  if (!same(encodeTyped(contract, moodType, "calm"), "calm")) {
    fail("encodeTyped nullary Enum");
  }
  if (!same(encodeTyped(contract, moodType, { kind: "reading", title: "x" }), { reading: { title: "x" } })) {
    fail("encodeTyped Enum kind convenience");
  }
  if (!same(encodeTyped(contract, moodType, { role: "reading", title: "x" }), { reading: { title: "x" } })) {
    fail("encodeTyped Enum role convenience");
  }
  if (!same(encodeTyped(contract, moodType, { reading: { title: "x" } }), { reading: { title: "x" } })) {
    fail("encodeTyped Enum wire shape");
  }
  throwsWith("encodeTyped Enum missing field", function () {
    encodeTyped(contract, moodType, { kind: "reading" });
  }, "missing field");
  throwsWith("encodeTyped Enum unknown case", function () {
    encodeTyped(contract, moodType, "angry");
  }, "unknown case");
  throwsWith("encodeTyped Enum fields on nullary", function () {
    encodeTyped(contract, moodType, { kind: "calm", extra: 1 });
  }, "takes no fields");
  // Result Or with a failure type.
  const resultSchema = {
    version: 1,
    state: 0,
    action: 1,
    request: null,
    types: [
      { kind: "Or", ok: 2, failed: 3 },
      { kind: "Enum", cases: [{ name: "noop", fields: [] }] },
      { kind: "Int" },
      { kind: "Text" },
    ],
  };
  const resultContract = decodeContract(resultSchema);
  if (!same(decodeTyped(resultContract, 0, { ok: 1 }), { ok: 1 })) {
    fail("decodeTyped result ok");
  }
  if (!same(decodeTyped(resultContract, 0, { failed: "bad" }), { failed: "bad" })) {
    fail("decodeTyped result failed");
  }
  if (!same(encodeTyped(resultContract, 0, { ok: 1 }), { ok: 1 })) {
    fail("encodeTyped result ok");
  }
  if (!same(encodeTyped(resultContract, 0, { failed: "bad" }), { failed: "bad" })) {
    fail("encodeTyped result failed");
  }
  throwsWith("encodeTyped result null", function () {
    encodeTyped(resultContract, 0, null);
  }, "expected {ok} or {failed}");

  // Event envelopes and encodeAction.
  const oldEvent = parseEnvelope(encodeEvent("add1ToCount"));
  if (oldEvent.version !== 1 || oldEvent.name !== "add1ToCount" || oldEvent.payload !== null) {
    fail("encodeEvent old v1 " + JSON.stringify(oldEvent));
  }
  if (Buffer.compare(Buffer.from(encodeEvent("add1ToCount")), Buffer.from([1, 11, 0, 0, 0, ...Buffer.from("add1ToCount")])) !== 0) {
    fail("encodeEvent v1 bytes changed");
  }
  const newEvent = parseEnvelope(encodeEvent("say", "{\"text\":\"hi\"}"));
  if (newEvent.version !== 2 || newEvent.name !== "say" || !same(newEvent.payload, { text: "hi" })) {
    fail("encodeEvent v2 " + JSON.stringify(newEvent));
  }
  if (encodeEvent("say", "{\"text\":\"hi\"}")[0] !== 2) {
    fail("encodeEvent v2 byte 0 is not 2");
  }
  const resetV1 = parseEnvelope(encodeAction(contract, "reset"));
  if (resetV1.version !== 1 || resetV1.name !== "reset" || resetV1.payload !== null) {
    fail("encodeAction nullary v1 " + JSON.stringify(resetV1));
  }
  const resetEmpty = parseEnvelope(encodeAction(contract, "reset", {}));
  if (resetEmpty.version !== 1 || resetEmpty.name !== "reset") {
    fail("encodeAction nullary with {} " + JSON.stringify(resetEmpty));
  }
  const addWire = parseEnvelope(encodeAction(contract, "add", { amount: 2 }));
  if (addWire.version !== 2 || addWire.name !== "add" || addWire.payloadText !== "{\"amount\":2}" || !same(addWire.payload, { amount: 2 })) {
    fail("encodeAction payload " + JSON.stringify(addWire));
  }
  const moodWire = parseEnvelope(encodeAction(contract, "setMood", { mood: { kind: "reading", title: "x" } }));
  if (moodWire.version !== 2 || !same(moodWire.payload, { mood: { reading: { title: "x" } } })) {
    fail("encodeAction enum payload " + JSON.stringify(moodWire));
  }
  throwsWith("encodeAction unknown name", function () {
    encodeAction(contract, "nope");
  }, "unknown action");
  throwsWith("encodeAction missing fields", function () {
    encodeAction(contract, "add");
  }, "needs fields");
  throwsWith("encodeAction missing field", function () {
    encodeAction(contract, "add", {});
  }, "missing field");
  throwsWith("encodeAction wrong field type", function () {
    encodeAction(contract, "add", { amount: "two" });
  }, "Int");
  throwsWith("encodeAction extra field", function () {
    encodeAction(contract, "add", { amount: 2, extra: 1 });
  }, "no field");
  throwsWith("encodeAction fields on nullary", function () {
    encodeAction(contract, "reset", { extra: 1 });
  }, "takes no fields");
  process.stdout.write("web node contract: schema 1, 5 actions, encode/decode helpers validated\n");

  // Payload actions through the real module.
  session.sendAction("add", { amount: 2 });
  let state = decodeState(session.states[session.states.length - 1]);
  if (state.count !== 2) {
    fail("contract add state " + JSON.stringify(state));
  }
  session.sendEvent("say", { text: "hi" });
  state = decodeState(session.states[session.states.length - 1]);
  if (state.text !== "hi") {
    fail("contract say state " + JSON.stringify(state));
  }
  session.sendAction("setNote", { note: { title: "book", stars: 4 } });
  state = decodeState(session.states[session.states.length - 1]);
  if (!same(state.note, { ok: { title: "book", stars: 4 } })) {
    fail("contract setNote state " + JSON.stringify(state));
  }
  let decoded = decodeTyped(contract, contract.state, state);
  if (!same(decoded.note, { ok: { title: "book", stars: 4 } })) {
    fail("contract decoded note " + JSON.stringify(decoded));
  }
  session.sendAction("setMood", { mood: { kind: "reading", title: "x" } });
  state = decodeState(session.states[session.states.length - 1]);
  if (!same(state.mood, { reading: { title: "x" } })) {
    fail("contract setMood state " + JSON.stringify(state));
  }
  decoded = decodeTyped(contract, contract.state, state);
  if (!same(decoded.mood, { role: "reading", title: "x" })) {
    fail("contract decoded mood " + JSON.stringify(decoded));
  }
  session.sendAction("add", { amount: 3 });
  state = decodeState(session.states[session.states.length - 1]);
  if (state.count !== 5) {
    fail("contract second add state " + JSON.stringify(state));
  }
  const beforeBadSend = session.states.length;
  throwsWith("sendAction wrong type", function () {
    session.sendAction("add", { amount: "bad" });
  }, "Int");
  if (session.states.length !== beforeBadSend) {
    fail("rejected sendAction changed state count");
  }
  session.sendAction("reset");
  state = decodeState(session.states[session.states.length - 1]);
  if (!same(state, wantInitial)) {
    fail("contract reset state " + JSON.stringify(state));
  }
  session.sendAction("add", { amount: 1 });
  session.sendAction("reset", {});
  state = decodeState(session.states[session.states.length - 1]);
  if (!same(state, wantInitial)) {
    fail("contract nullary reset with {} state " + JSON.stringify(state));
  }
  process.stdout.write("web node contract: payload actions add/say/setNote/setMood/reset applied\n");

  // Restore.
  const snapshot = session.states[0];
  if (!(snapshot instanceof Uint8Array) || snapshot[0] !== 1) {
    fail("contract snapshot is not format 1 bytes");
  }
  session.sendAction("add", { amount: 7 });
  session.sendAction("say", { text: "junk" });
  state = decodeState(session.states[session.states.length - 1]);
  if (state.count !== 7 || state.text !== "junk") {
    fail("contract mutate before restore " + JSON.stringify(state));
  }
  const beforeRestore = session.states.length;
  session.restore(snapshot);
  if (session.states.length !== beforeRestore + 1) {
    fail("restore did not emit a new snapshot (" + beforeRestore + " -> " + session.states.length + ")");
  }
  state = decodeState(session.states[session.states.length - 1]);
  if (!same(state, wantInitial)) {
    fail("restore did not return to initial state: " + JSON.stringify(state));
  }
  if (!same(decodeTyped(session.contract, session.contract.state, state), wantDecoded)) {
    fail("restore decoded state " +
      JSON.stringify(decodeTyped(session.contract, session.contract.state, state)));
  }
  const hostSnapshot = encodeSnapshot(wantInitial);
  const beforeHostRestore = session.states.length;
  session.restore(hostSnapshot);
  if (session.states.length !== beforeHostRestore + 1) {
    fail("host-built snapshot restore did not emit a snapshot");
  }
  if (!same(decodeState(session.states[session.states.length - 1]), wantInitial)) {
    fail("host-built snapshot restore state " +
      JSON.stringify(decodeState(session.states[session.states.length - 1])));
  }
  const cap = session.instance.exports.jb_event_buf_cap() | 0;
  const beforeCap = session.states.length;
  throwsWith("restore over buffer cap", function () {
    session.restore(new Uint8Array(cap + 1));
  }, "jb_event_buf_cap");
  if (session.states.length !== beforeCap) {
    fail("oversize restore emitted a snapshot");
  }
  process.stdout.write("web node contract: restore returns to initial state and emits a snapshot\n");

  // Malformed restore traps.
  function expectRestoreTrap(label, payload) {
    const broken = mount(bytes, null);
    if (broken.status !== 0) {
      fail("broken contract mount status " + broken.status);
    }
    const beforeStates = broken.states.length;
    let caught = null;
    try {
      broken.restore(payload);
    } catch (err) {
      caught = err;
    }
    if (!caught) {
      fail(label + " restore did not trap");
    }
    if (caught.code !== "JB_TRAP") {
      fail(label + " restore error code " + caught.code + " message " + caught.message);
    }
    if (broken.bag.state.stderr.length === 0 || caught.message.length === 0) {
      fail(label + " restore trap produced no stderr");
    }
    if (broken.states.length !== beforeStates) {
      fail(label + " restore trap emitted a state snapshot");
    }
    process.stdout.write("web node contract: " + label + " restore traps: " +
      JSON.stringify(broken.bag.state.stderr.trim()) + "\n");
  }
  const wrongVersion = encodeSnapshot(wantInitial);
  wrongVersion[0] = 2;
  expectRestoreTrap("wrong version byte", wrongVersion);
  expectRestoreTrap("bad JSON", snapshotFromText("{\"count\":"));
  expectRestoreTrap("wrong field type", encodeSnapshot(Object.assign({}, wantInitial, { count: "oops" })));
}

async function assertEffects(bytes) {
  const abi = moduleAbi(bytes);
  if (abi.major !== 2 || abi.minor !== 1) {
    fail("effects presented " + abi.major + "." + abi.minor + ", want 2.1");
  }
  const shape = boundaryShape(bytes);
  for (const name of ["jb.jb_schema", "jb.jb_effects", "jb.jb_state"]) {
    if (!shape.imports.includes(name)) {
      fail("effects does not import " + name);
    }
  }
  for (const name of ["jb_event", "jb_event_buf_ptr", "jb_event_buf_cap"]) {
    if (!shape.exports.includes(name)) {
      fail("effects is missing export " + name);
    }
  }

  // Default world handlers.
  const bagWorld = capabilityBag();
  bagWorld.world.save("k", "saved");
  if (bagWorld.world.load("k") !== "saved") {
    fail("default world save/load roundtrip failed");
  }
  throwsWith("default world missing key", function () {
    bagWorld.world.load("absent");
  }, "missing key");
  throwsWith("default world get", function () {
    bagWorld.world.get("https://example.test");
  }, "no network capability");
  let waited = false;
  await bagWorld.world.wait(0).then(function () { waited = true; });
  if (!waited) {
    fail("default world wait did not resolve");
  }
  const bagGet = capabilityBag({
    get: function (url) {
      return "got:" + url;
    },
  });
  if (bagGet.world.get("u") !== "got:u") {
    fail("capabilityBag world get override did not apply");
  }
  process.stdout.write("web node effects: default world save/load/wait/get checked\n");

  const bag = capabilityBag({
    load: function (key) {
      if (key !== "k") {
        throw new Error("bad key " + key);
      }
      return "hello";
    },
  });
  const session = mount(bytes, null, { bag: bag });
  if (session.status !== 0) {
    fail("effects entry status " + session.status + " stderr " + session.stderr);
  }
  const contract = session.contract;
  if (!contract || contract.version !== 1) {
    fail("effects did not publish a version 1 contract");
  }
  if (!contract.requestType || contract.requestType.kind !== "List") {
    fail("effects request type " + JSON.stringify(contract.requestType));
  }
  const hearingAction = actionOf(contract, "hearing", "effects");
  if (hearingAction.fields.length !== 1) {
    fail("effects hearing action " + JSON.stringify(hearingAction));
  }
  if (contract.actions.length !== 3 ||
      !same(contract.actions.map(function (a) { return a.name; }), ["start", "reset", "hearing"])) {
    fail("effects actions " + JSON.stringify(contract.actions.map(function (a) { return a.name; })));
  }
  if (!same(decodeState(session.states[0]), { loading: false, value: "" })) {
    fail("effects initial state " + JSON.stringify(decodeState(session.states[0])));
  }
  if (session.requests.length !== 1 || !same(session.requests[0], [])) {
    fail("effects initial requests " + JSON.stringify(session.requests));
  }
  if (session.bag.state.contracts.length < 1 || session.bag.state.effectLists.length < 1) {
    fail("effects bag slots contracts/effectLists " +
      session.bag.state.contracts.length + "/" + session.bag.state.effectLists.length);
  }

  session.sendAction("start");
  let state = decodeState(session.states[session.states.length - 1]);
  if (!same(state, { loading: true, value: "" })) {
    fail("effects start state " + JSON.stringify(state));
  }
  if (session.requests.length !== 2) {
    fail("effects requests after start " + JSON.stringify(session.requests));
  }
  const wantEffect = [{ load: { key: "k", reply: "loaded" } }];
  if (!same(session.requests[1], wantEffect)) {
    fail("effects request wire " + JSON.stringify(session.requests[1]));
  }
  if (session.bag.state.effectLists.length !== 2) {
    fail("effects bag recorded " + session.bag.state.effectLists.length + " request lists");
  }
  if (session.effects.performed.length !== 1 || session.effects.performed[0].kind !== "load" ||
      !same(session.effects.performed[0].effect, wantEffect[0])) {
    fail("effects performed " + JSON.stringify(session.effects.performed));
  }
  if (session.bag.state.effectsPerformed.length !== 1) {
    fail("bag.state.effectsPerformed " + JSON.stringify(session.bag.state.effectsPerformed));
  }
  const decodedRequest = decodeTyped(contract, contract.request, session.requests[1]);
  if (!same(decodedRequest, [{ role: "load", key: "k", reply: { role: "loaded" } }])) {
    fail("decoded request " + JSON.stringify(decodedRequest));
  }
  if (session.effects.discarded.length !== 0 || session.bag.state.receipts.length !== 0) {
    fail("effects settled before promise tick");
  }
  await tick();
  state = decodeState(session.states[session.states.length - 1]);
  if (!same(state, { loading: false, value: "hello" })) {
    fail("effects after load state " + JSON.stringify(state));
  }
  if (!same(session.requests[session.requests.length - 1], [])) {
    fail("effects request not cleared after hearing: " +
      JSON.stringify(session.requests[session.requests.length - 1]));
  }
  if (session.effects.performed.length !== 1 || session.effects.discarded.length !== 0) {
    fail("effects sync load performed/discarded " +
      session.effects.performed.length + "/" + session.effects.discarded.length);
  }
  if (session.bag.state.receipts.length !== 1) {
    fail("effects receipts " + JSON.stringify(session.bag.state.receipts));
  }
  const syncReceipt = session.bag.state.receipts[0];
  if (syncReceipt.delivered !== true ||
      !same(syncReceipt.receipt, { ok: { reply: "loaded", value: "hello" } })) {
    fail("effects okay receipt " + JSON.stringify(syncReceipt));
  }
  if (session.bag.state.snapshots !== session.states.length) {
    fail("effects snapshots count " + session.bag.state.snapshots + " vs " + session.states.length);
  }
  process.stdout.write("web node effects: load -> ok receipt -> hearing clears request\n");

  // Default world save/load roundtrip through the effects loop.
  const bagSaved = capabilityBag();
  bagSaved.world.save("k", "saved");
  const saved = mount(bytes, null, { bag: bagSaved });
  saved.sendAction("start");
  await tick();
  state = decodeState(saved.states[saved.states.length - 1]);
  if (!same(state, { loading: false, value: "saved" })) {
    fail("effects default world saved state " + JSON.stringify(state));
  }

  // Default world missing key -> failed receipt.
  const bagMissing = capabilityBag();
  const missing = mount(bytes, null, { bag: bagMissing });
  missing.sendAction("start");
  await tick();
  state = decodeState(missing.states[missing.states.length - 1]);
  if (!same(state, { loading: false, value: "missing key" })) {
    fail("effects missing key state " + JSON.stringify(state));
  }
  const missingReceipt = missing.bag.state.receipts[missing.bag.state.receipts.length - 1];
  if (missingReceipt.delivered !== true ||
      !same(missingReceipt.receipt, { failed: { reply: "loaded", detail: "missing key" } })) {
    fail("effects missing key receipt " + JSON.stringify(missingReceipt));
  }

  // Rejected promise -> failed receipt.
  const bagReject = capabilityBag({
    load: function () {
      return Promise.reject(new Error("nope"));
    },
  });
  const rejected = mount(bytes, null, { bag: bagReject });
  rejected.sendAction("start");
  await tick();
  state = decodeState(rejected.states[rejected.states.length - 1]);
  if (!same(state, { loading: false, value: "nope" })) {
    fail("effects rejected load state " + JSON.stringify(state));
  }
  const rejectedReceipt = rejected.bag.state.receipts[rejected.bag.state.receipts.length - 1];
  if (!same(rejectedReceipt.receipt, { failed: { reply: "loaded", detail: "nope" } })) {
    fail("effects rejected load receipt " + JSON.stringify(rejectedReceipt));
  }

  // Late receipt after the effect leaves the request is discarded.
  let release = null;
  const pending = new Promise(function (resolve) {
    release = resolve;
  });
  const bagLate = capabilityBag({
    load: function () {
      return pending;
    },
  });
  const late = mount(bytes, null, { bag: bagLate });
  late.sendAction("start");
  await tick();
  if (late.effects.performed.length !== 1) {
    fail("effects late start not performed");
  }
  if (late.bag.state.receipts.length !== 0) {
    fail("effects late receipt settled before load resolved");
  }
  if (!same(late.requests[late.requests.length - 1], wantEffect)) {
    fail("effects late request " + JSON.stringify(late.requests[late.requests.length - 1]));
  }
  late.sendAction("reset");
  state = decodeState(late.states[late.states.length - 1]);
  if (!same(state, { loading: false, value: "" })) {
    fail("effects late reset state " + JSON.stringify(state));
  }
  if (!same(late.requests[late.requests.length - 1], [])) {
    fail("effects late reset request " + JSON.stringify(late.requests[late.requests.length - 1]));
  }
  const statesBeforeRelease = late.states.length;
  const requestsBeforeRelease = late.requests.length;
  release("late");
  await tick();
  if (late.effects.discarded.length !== 1 || late.effects.performed.length !== 1) {
    fail("effects late performed/discarded " +
      late.effects.performed.length + "/" + late.effects.discarded.length);
  }
  if (late.bag.state.receipts.length !== 1 || late.bag.state.receipts[0].delivered !== false) {
    fail("effects late receipt " + JSON.stringify(late.bag.state.receipts));
  }
  if (late.states.length !== statesBeforeRelease) {
    fail("effects discarded receipt emitted a state snapshot");
  }
  if (late.requests.length !== requestsBeforeRelease) {
    fail("effects discarded receipt emitted a request");
  }
  state = decodeState(late.states[late.states.length - 1]);
  if (!same(state, { loading: false, value: "" })) {
    fail("effects late receipt changed state " + JSON.stringify(state));
  }
  process.stdout.write("web node effects: late receipt after reset is discarded\n");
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
process.stderr.write("compile contract\n");
const contractBytes = compileWasm(
  { name: "contract", src: join(root, "hosts/web/contract.jb") },
  dir,
);
assertContractModule(contractBytes);
process.stderr.write("compile effects\n");
const effectsBytes = compileWasm(
  { name: "effects", src: join(root, "hosts/web/effects.jb") },
  dir,
);
await assertEffects(effectsBytes);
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
