/**
 * Federated host adapter for a junebug wasm32-unknown-unknown module.
 *
 * The guest imports the `jb` namespace from tools/codegen/proof/junebug-host.d.ts.
 * This adapter mounts that namespace from a capability bag: `ui`, `log`, and
 * `random` (WebCrypto `getRandomValues`). ABI_MAJOR 1 is that boundary.
 * A different major is rejected before WebAssembly.Module / instantiate.
 *
 * No imports: verify.mjs inlines this file into a classic script for Chrome.
 *
 * Contract 1.1. A module that exports jb_event_buf_ptr presents minor 1.
 * Minor 0 modules (no event buffer) still run. Minor 2 does not.
 */

export const ABI_MAJOR = 1;
export const ABI_MINOR = 1;

export function jb_host_abi_check(major, minor) {
  const gotMajor = major | 0;
  const gotMinor = minor | 0;
  if (gotMajor !== ABI_MAJOR || gotMinor > ABI_MINOR) {
    const err = new Error(
      "junebug host ABI " + gotMajor + "." + gotMinor +
      " is not supported by contract " + ABI_MAJOR + "." + ABI_MINOR,
    );
    err.code = "ABI_MISMATCH";
    throw err;
  }
}

export function hostAccepts(hostMajor, hostMinor, moduleMajor, moduleMinor) {
  return (moduleMajor | 0) === (hostMajor | 0) && (moduleMinor | 0) <= (hostMinor | 0);
}

const V1_IMPORTS = ["jb_print", "jb_panic", "jb_paint", "jb_random"];
const V1_EXPORTS = ["memory", "jb_entry", "jb_fail_ptr", "jb_fail_len", "jb_halt_code_get"];

function scanModule(bytes) {
  let tagged = null;
  let imports = null;
  let exports = null;
  let ok = false;
  try {
    ok = walk(bytes, function (id, body) {
      if (id === 0) {
        const payload = customPayload(body, "junebug-abi");
        if (payload && payload.length >= 4) {
          tagged = (payload[0] | (payload[1] << 8) | (payload[2] << 16) | (payload[3] << 24)) >>> 0;
        }
      } else if (id === 2) {
        imports = parseImports(body);
      } else if (id === 7) {
        exports = parseExports(body);
      }
    });
  } catch (err) {
    ok = false;
  }
  return { ok: ok, tagged: tagged, imports: imports, exports: exports };
}

function exportMinor(exports) {
  if (!exports) {
    return 0;
  }
  for (let i = 0; i < exports.length; i++) {
    const name = exports[i].name;
    if (name === "jb_event_buf_ptr" || name === "jb_event_buf_cap") {
      return 1;
    }
  }
  return 0;
}

export function moduleAbi(bytes) {
  const scan = scanModule(bytes);
  if (!scan.ok) {
    return { major: 0, minor: 0 };
  }
  const minor = exportMinor(scan.exports);
  if (scan.tagged !== null) {
    return { major: scan.tagged, minor: minor };
  }
  if (scan.imports && scan.exports && isV1(scan.imports, scan.exports)) {
    return { major: ABI_MAJOR, minor: minor };
  }
  return { major: 0, minor: 0 };
}

export function moduleAbiMajor(bytes) {
  return moduleAbi(bytes).major;
}

export function boundaryShape(bytes) {
  try {
    let imports = [];
    let exports = [];
    walk(bytes, function (id, body) {
      if (id === 2) {
        imports = parseImports(body);
      } else if (id === 7) {
        exports = parseExports(body);
      }
    });
    return {
      imports: imports.map(function (item) { return item.module + "." + item.name; }),
      exports: exports.map(function (item) { return item.name; }),
    };
  } catch (err) {
    return { error: String(err) };
  }
}

/** Append a `junebug-abi` custom section. Used to prove a major mismatch. */
export function appendAbiMajor(bytes, major) {
  const src = toBytes(bytes);
  const name = new TextEncoder().encode("junebug-abi");
  const nameLen = uleb(name.length);
  const majorBytes = new Uint8Array(4);
  const value = major >>> 0;
  majorBytes[0] = value & 0xff;
  majorBytes[1] = (value >>> 8) & 0xff;
  majorBytes[2] = (value >>> 16) & 0xff;
  majorBytes[3] = (value >>> 24) & 0xff;
  const bodyLen = nameLen.length + name.length + majorBytes.length;
  const size = uleb(bodyLen);
  const out = new Uint8Array(src.length + 1 + size.length + bodyLen);
  out.set(src, 0);
  let at = src.length;
  out[at] = 0;
  at += 1;
  out.set(size, at);
  at += size.length;
  out.set(nameLen, at);
  at += nameLen.length;
  out.set(name, at);
  at += name.length;
  out.set(majorBytes, at);
  return out;
}

/**
 * Capability bag the adapter mounts.
 * `random.fill` writes WebCrypto bytes into the guest view and returns 0.
 */
export function capabilityBag() {
  const state = { stdout: "", stderr: "", paints: 0, randomFills: 0 };
  return {
    state: state,
    ui: {
      paint: function (bytes) {
        state.paints += 1;
        void bytes;
      },
    },
    log: {
      print: function (text) {
        state.stdout += text;
      },
      panic: function (text) {
        state.stderr += text;
      },
    },
    random: {
      fill: function (bytes) {
        state.randomFills += 1;
        fillRandom(bytes);
        return 0;
      },
    },
  };
}

export function execute(bytes, bag, opts) {
  const presented = moduleAbi(bytes);
  const major = opts && opts.abiMajor !== undefined && opts.abiMajor !== null
    ? opts.abiMajor >>> 0
    : presented.major;
  const minor = opts && opts.abiMinor !== undefined && opts.abiMinor !== null
    ? opts.abiMinor >>> 0
    : presented.minor;
  jb_host_abi_check(major, minor);

  let instance;
  let panicked = false;
  function memory() {
    return new Uint8Array(instance.exports.memory.buffer);
  }
  const imports = {
    jb: {
      jb_print: function (ptr, len) {
        bag.log.print(decode(memory(), ptr, len));
      },
      jb_panic: function (ptr, len) {
        panicked = true;
        bag.log.panic(decode(memory(), ptr, len));
      },
      jb_paint: function (ptr, len) {
        const mem = memory();
        const start = ptr >>> 0;
        const n = len < 0 ? 0 : len >>> 0;
        bag.ui.paint(mem.slice(start, start + n));
      },
      jb_random: function (ptr, len) {
        const n = len < 0 ? 0 : len >>> 0;
        if (n === 0) {
          return 0;
        }
        const mem = memory();
        const start = ptr >>> 0;
        return bag.random.fill(mem.subarray(start, start + n)) | 0;
      },
    },
  };

  const module = new WebAssembly.Module(bytes);
  instance = new WebAssembly.Instance(module, imports);
  let status = 0;
  try {
    status = instance.exports.jb_entry() | 0;
  } catch (err) {
    const code = instance.exports.jb_halt_code_get ? instance.exports.jb_halt_code_get() | 0 : 0;
    status = panicked || code === 70 ? 70 : 71;
    if (!panicked && bag.state.stderr.length === 0) {
      bag.log.panic(String(err) + "\n");
    }
  }
  if (status === 1 && instance.exports.jb_fail_len && instance.exports.jb_fail_ptr) {
    const n = instance.exports.jb_fail_len() | 0;
    const p = instance.exports.jb_fail_ptr() | 0;
    if (n > 0) {
      bag.log.panic(decode(memory(), p, n));
    }
  }
  return {
    status: status,
    stdout: bag.state.stdout,
    stderr: bag.state.stderr,
    randomFills: bag.state.randomFills,
    paints: bag.state.paints,
  };
}

function fillRandom(bytes) {
  const max = 65536;
  for (let off = 0; off < bytes.length; off += max) {
    crypto.getRandomValues(bytes.subarray(off, Math.min(bytes.length, off + max)));
  }
}

function decode(mem, ptr, len) {
  const n = len < 0 ? 0 : len >>> 0;
  const start = ptr >>> 0;
  return new TextDecoder("utf-8").decode(mem.subarray(start, start + n));
}

function isV1(imports, exports) {
  const allowed = {};
  for (let i = 0; i < V1_IMPORTS.length; i++) {
    allowed[V1_IMPORTS[i]] = 1;
  }
  let sawPrint = false;
  let sawPanic = false;
  for (let i = 0; i < imports.length; i++) {
    const item = imports[i];
    if (item.module !== "jb" || item.kind !== "func" || !allowed[item.name]) {
      return false;
    }
    if (item.name === "jb_print") {
      sawPrint = true;
    }
    if (item.name === "jb_panic") {
      sawPanic = true;
    }
  }
  if (!sawPrint || !sawPanic) {
    return false;
  }
  const have = {};
  for (let i = 0; i < exports.length; i++) {
    have[exports[i].name] = 1;
  }
  for (let i = 0; i < V1_EXPORTS.length; i++) {
    if (!have[V1_EXPORTS[i]]) {
      return false;
    }
  }
  return true;
}

function toBytes(bytes) {
  if (bytes instanceof Uint8Array) {
    return bytes;
  }
  return new Uint8Array(bytes);
}

function walk(bytes, onSection) {
  const src = toBytes(bytes);
  if (src.length < 8 || src[0] !== 0x00 || src[1] !== 0x61 || src[2] !== 0x73 || src[3] !== 0x6d) {
    return false;
  }
  if (src[4] !== 1 || src[5] !== 0 || src[6] !== 0 || src[7] !== 0) {
    return false;
  }
  let at = 8;
  while (at < src.length) {
    const id = src[at];
    at += 1;
    const sizePair = readUleb(src, at);
    at = sizePair[1];
    const end = at + sizePair[0];
    if (end > src.length) {
      return false;
    }
    onSection(id, src.subarray(at, end));
    at = end;
  }
  return true;
}

function customPayload(body, wanted) {
  const namePair = readName(body, 0);
  if (namePair[0] !== wanted) {
    return null;
  }
  return body.subarray(namePair[1]);
}

function parseImports(body) {
  const countPair = readUleb(body, 0);
  let at = countPair[1];
  const out = [];
  for (let i = 0; i < countPair[0]; i++) {
    const mod = readName(body, at);
    at = mod[1];
    const field = readName(body, at);
    at = field[1];
    const kind = body[at];
    at += 1;
    if (kind === 0x00) {
      at = readUleb(body, at)[1];
      out.push({ module: mod[0], name: field[0], kind: "func" });
    } else if (kind === 0x01) {
      at += 1;
      at = skipLimits(body, at);
      out.push({ module: mod[0], name: field[0], kind: "table" });
    } else if (kind === 0x02) {
      at = skipLimits(body, at);
      out.push({ module: mod[0], name: field[0], kind: "memory" });
    } else if (kind === 0x03) {
      at += 2;
      out.push({ module: mod[0], name: field[0], kind: "global" });
    } else {
      throw new Error("import kind " + kind);
    }
  }
  return out;
}

function parseExports(body) {
  const countPair = readUleb(body, 0);
  let at = countPair[1];
  const out = [];
  for (let i = 0; i < countPair[0]; i++) {
    const name = readName(body, at);
    at = name[1];
    at += 1;
    at = readUleb(body, at)[1];
    out.push({ name: name[0] });
  }
  return out;
}

function skipLimits(body, at) {
  const flags = body[at];
  at += 1;
  at = readUleb(body, at)[1];
  if (flags & 1) {
    at = readUleb(body, at)[1];
  }
  return at;
}

function readName(body, at) {
  const pair = readUleb(body, at);
  const end = pair[1] + pair[0];
  if (end > body.length) {
    throw new Error("name");
  }
  return [new TextDecoder("utf-8").decode(body.subarray(pair[1], end)), end];
}

function readUleb(bytes, at) {
  let result = 0;
  let shift = 0;
  let i = at;
  while (i < bytes.length) {
    const b = bytes[i];
    i += 1;
    result += (b & 0x7f) * Math.pow(2, shift);
    if ((b & 0x80) === 0) {
      return [result, i];
    }
    shift += 7;
    if (shift > 28) {
      throw new Error("uleb");
    }
  }
  throw new Error("uleb truncated");
}

export function encodeEvent(action) {
  const id = new TextEncoder().encode(String(action));
  const out = new Uint8Array(5 + id.length);
  const n = id.length;
  out[0] = 1;
  out[1] = n & 255;
  out[2] = (n >>> 8) & 255;
  out[3] = (n >>> 16) & 255;
  out[4] = (n >>> 24) & 255;
  out.set(id, 5);
  return out;
}

export function decodePaint(bytes) {
  const raw = toBytes(bytes);
  if (raw.length < 1 || raw[0] !== 1) {
    throw new Error("jb_paint byte 0 is not layout 1");
  }
  const json = new TextDecoder("utf-8").decode(raw.subarray(1));
  return JSON.parse(json);
}

export function mount(bytes, parent, opts) {
  const presented = moduleAbi(bytes);
  const major = opts && opts.abiMajor !== undefined && opts.abiMajor !== null
    ? opts.abiMajor >>> 0
    : presented.major;
  const minor = opts && opts.abiMinor !== undefined && opts.abiMinor !== null
    ? opts.abiMinor >>> 0
    : presented.minor;
  jb_host_abi_check(major, minor);
  const bag = opts && opts.bag ? opts.bag : capabilityBag();
  const paints = [];
  const api = {
    sendEvent: function () {
      throw new Error("screen is not ready");
    },
  };
  const userPaint = bag.ui.paint;
  bag.ui.paint = function (payload) {
    if (userPaint) {
      userPaint(payload);
    }
    paints.push(payload);
    if (parent) {
      renderTree(parent, decodePaint(payload), function (action) {
        api.sendEvent(action);
      });
    }
  };

  let instance;
  let panicked = false;
  function memory() {
    return new Uint8Array(instance.exports.memory.buffer);
  }
  const imports = {
    jb: {
      jb_print: function (ptr, len) {
        bag.log.print(decode(memory(), ptr, len));
      },
      jb_panic: function (ptr, len) {
        panicked = true;
        bag.log.panic(decode(memory(), ptr, len));
      },
      jb_paint: function (ptr, len) {
        const mem = memory();
        const start = ptr >>> 0;
        const n = len < 0 ? 0 : len >>> 0;
        bag.ui.paint(mem.slice(start, start + n));
      },
      jb_random: function (ptr, len) {
        const n = len < 0 ? 0 : len >>> 0;
        if (n === 0) {
          return 0;
        }
        const mem = memory();
        const start = ptr >>> 0;
        return bag.random.fill(mem.subarray(start, start + n)) | 0;
      },
    },
  };
  const module = new WebAssembly.Module(bytes);
  instance = new WebAssembly.Instance(module, imports);
  let status = 0;
  const skipEntry = opts && opts.entry === false;
  if (!skipEntry) {
    try {
      status = instance.exports.jb_entry() | 0;
    } catch (err) {
      const code = instance.exports.jb_halt_code_get ? instance.exports.jb_halt_code_get() | 0 : 0;
      status = panicked || code === 70 ? 70 : 71;
      if (!panicked && bag.state.stderr.length === 0) {
        bag.log.panic(String(err) + "\n");
      }
    }
  }
  api.sendEvent = function (action) {
    const exp = instance.exports;
    if (typeof exp.jb_event !== "function" || typeof exp.jb_event_buf_ptr !== "function") {
      throw new Error("module does not export an event buffer");
    }
    const encoded = encodeEvent(action);
    const cap = exp.jb_event_buf_cap() | 0;
    if (encoded.length > cap) {
      throw new Error("event exceeds jb_event_buf_cap " + cap);
    }
    const ptr = exp.jb_event_buf_ptr() >>> 0;
    new Uint8Array(exp.memory.buffer).set(encoded, ptr);
    try {
      exp.jb_event(ptr, encoded.length);
    } catch (err) {
      if (!panicked && bag.state.stderr.length === 0) {
        bag.log.panic(String(err) + "\n");
      }
      const error = new Error(bag.state.stderr || String(err));
      error.code = "JB_TRAP";
      throw error;
    }
  };
  return {
    status: status,
    stdout: bag.state.stdout,
    stderr: bag.state.stderr,
    paints: paints,
    bag: bag,
    instance: instance,
    sendEvent: function (action) {
      return api.sendEvent(action);
    },
  };
}

function textOf(node) {
  if (!node || typeof node !== "object") {
    return "";
  }
  if (node.text != null) {
    return String(node.text);
  }
  if (node.label != null) {
    return String(node.label);
  }
  if (node.value != null && typeof node.value !== "boolean") {
    return String(node.value);
  }
  return "";
}

function renderTree(parent, nodes, send) {
  while (parent.firstChild) {
    parent.removeChild(parent.firstChild);
  }
  const list = Array.isArray(nodes) ? nodes : [nodes];
  for (let i = 0; i < list.length; i++) {
    parent.appendChild(renderNode(list[i], send));
  }
}

function renderNode(node, send) {
  if (!node || typeof node !== "object") {
    return document.createElement("span");
  }
  const kind = node.kind;
  if (kind === "text") {
    const tag = node.role === "title" ? "h1"
      : node.role === "label" ? "label"
      : node.role === "smallPrint" ? "small"
      : node.role === "code" ? "code"
      : "p";
    const el = document.createElement(tag);
    if (node.role === "error") {
      el.setAttribute("role", "alert");
    }
    if (node.role) {
      el.setAttribute("data-role", node.role);
    }
    el.textContent = textOf(node);
    return el;
  }
  if (kind === "button") {
    const el = document.createElement("button");
    el.type = "button";
    el.textContent = textOf(node);
    if (node.action != null) {
      el.setAttribute("data-action", String(node.action));
    }
    if (node.enabled === false) {
      el.disabled = true;
    }
    el.addEventListener("click", function () {
      if (node.action != null && !el.disabled) {
        send(String(node.action));
      }
    });
    return el;
  }
  if (kind === "link") {
    const el = document.createElement("a");
    el.href = "#";
    el.textContent = textOf(node);
    if (node.action != null) {
      el.setAttribute("data-action", String(node.action));
    }
    el.addEventListener("click", function (ev) {
      ev.preventDefault();
      if (node.action != null) {
        send(String(node.action));
      }
    });
    return el;
  }
  if (kind === "stack") {
    const el = document.createElement("div");
    el.setAttribute("role", "group");
    el.style.display = "flex";
    el.style.flexDirection = node.axis === "beside" ? "row" : "column";
    el.style.gap = "8px";
    const kids = node.children || [];
    for (let i = 0; i < kids.length; i++) {
      el.appendChild(renderNode(kids[i], send));
    }
    return el;
  }
  if (kind === "list") {
    const ul = document.createElement("ul");
    const rows = node.rows || [];
    for (let i = 0; i < rows.length; i++) {
      const row = rows[i];
      const li = document.createElement("li");
      if (row.action != null && row.action !== "") {
        const button = document.createElement("button");
        button.type = "button";
        button.textContent = textOf(row);
        button.setAttribute("data-action", String(row.action));
        button.addEventListener("click", function () {
          send(String(row.action));
        });
        li.appendChild(button);
      } else {
        li.textContent = textOf(row);
      }
      ul.appendChild(li);
    }
    return ul;
  }
  if (kind === "field") {
    const wrap = document.createElement("label");
    if (node.field) {
      wrap.appendChild(document.createTextNode(String(node.field)));
    }
    const input = document.createElement("input");
    input.type = "text";
    input.value = node.value != null ? String(node.value) : "";
    input.setAttribute("aria-label", String(node.field || node.hint || "field"));
    if (node.hint) {
      input.placeholder = String(node.hint);
    }
    wrap.appendChild(input);
    return wrap;
  }
  if (kind === "picture") {
    const el = document.createElement("img");
    el.src = node.source ? String(node.source) : "";
    el.alt = node.description != null ? String(node.description) : textOf(node);
    return el;
  }
  if (kind === "gap") {
    const el = document.createElement("div");
    el.setAttribute("aria-hidden", "true");
    const size = typeof node.size === "number" ? node.size : 0;
    el.style.height = size + "px";
    return el;
  }
  if (kind === "scrolling") {
    const el = document.createElement("div");
    el.setAttribute("role", "region");
    el.style.overflow = "auto";
    if (node.child) {
      el.appendChild(renderNode(node.child, send));
    }
    return el;
  }
  if (kind === "waiting") {
    const el = document.createElement("div");
    el.setAttribute("role", "status");
    el.textContent = textOf(node);
    return el;
  }
  if (kind === "switch") {
    const wrap = document.createElement("label");
    const input = document.createElement("input");
    input.type = "checkbox";
    input.setAttribute("role", "switch");
    input.checked = !!node.value;
    input.setAttribute("aria-label", String(node.field || node.label || "switch"));
    wrap.appendChild(input);
    wrap.appendChild(document.createTextNode(textOf(node)));
    return wrap;
  }
  if (kind === "rule") {
    return document.createElement("hr");
  }
  const fallback = document.createElement("div");
  fallback.textContent = textOf(node);
  return fallback;
}

function uleb(n) {
  const out = [];
  let value = n >>> 0;
  do {
    let byte = value & 0x7f;
    value = Math.floor(value / 128);
    if (value !== 0) {
      byte |= 0x80;
    }
    out.push(byte);
  } while (value !== 0);
  return Uint8Array.from(out);
}
