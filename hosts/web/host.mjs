/**
 * Federated host adapter for a junebug wasm32-unknown-unknown module.
 *
 * The guest imports the `jb` namespace from tools/codegen/proof/junebug-host.d.ts.
 * This adapter mounts that namespace from a capability bag: `ui`, `log`, and
 * `random` (WebCrypto `getRandomValues`). ABI_MAJOR 1 is that boundary.
 * A different major is rejected before WebAssembly.Module / instantiate.
 *
 * No imports: verify.mjs inlines this file into a classic script for Chrome.
 */

export const ABI_MAJOR = 1;

const V1_IMPORTS = ["jb_print", "jb_panic", "jb_paint", "jb_random"];
const V1_EXPORTS = ["memory", "jb_entry", "jb_fail_ptr", "jb_fail_len", "jb_halt_code_get"];

export function moduleAbiMajor(bytes) {
  try {
    let tagged = null;
    let imports = null;
    let exports = null;
    const ok = walk(bytes, function (id, body) {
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
    if (!ok) {
      return 0;
    }
    if (tagged !== null) {
      return tagged;
    }
    if (imports && exports && isV1(imports, exports)) {
      return ABI_MAJOR;
    }
    return 0;
  } catch (err) {
    return 0;
  }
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
  const major = opts && opts.abiMajor !== undefined && opts.abiMajor !== null
    ? opts.abiMajor >>> 0
    : moduleAbiMajor(bytes);
  if (major !== ABI_MAJOR) {
    const err = new Error("ABI major mismatch: host " + ABI_MAJOR + ", module " + major);
    err.code = "ABI_MISMATCH";
    throw err;
  }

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
