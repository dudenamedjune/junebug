/**
 * Federated host adapter for a junebug wasm32-unknown-unknown module.
 *
 * The guest imports the `jb` namespace from tools/codegen/proof/junebug-host.d.ts.
 * This adapter mounts that namespace from a capability bag: `store`, `log`,
 * `random` (WebCrypto `getRandomValues`), `schema`, `effects`, and `world`.
 * ABI 2.1 adds `jb_schema`, `jb_effects`, `jb_restore`, event format 2, and
 * effect requests on top of 2.0. A different major is rejected before
 * WebAssembly.Module / instantiate.
 *
 * No imports: verify.mjs inlines this file into a classic script for Chrome.
 *
 * Contract 2.1. Hosts accept 2.0 and 2.1. Modules that import `jb_schema`
 * (or `jb_effects`) present as 2.1. Modules with only 2.0 imports present as
 * 2.0. Any newer minor is rejected before instantiation.
 *
 * Wire JSON (shared by jb_state, jb_schema, jb_effects, and event payloads):
 *   Int/Float -> number, Bool -> boolean, Text -> string, Nothing -> null
 *   List/Set -> array, Map -> object with string keys
 *   Or -> null, {"ok": value}, or {"failed": value}
 *   Record -> object of declared fields
 *   Enum -> nullary case is its name string; a case with fields is
 *           {"case": {field: value, ...}}
 * `decodeTyped` returns enums as friendly objects: {role: case, ...fields}
 * with nested enums decoded the same way. `encodeTyped` accepts that shape,
 * the {kind: case, ...fields} convenience shape, the single-key wire shape,
 * or a plain string for a nullary case.
 */

export const ABI_MAJOR = 2;
export const ABI_MINOR = 1;

export function jb_host_abi_check(major, minor) {
  const gotMajor = major | 0;
  const gotMinor = minor | 0;
  if (gotMajor !== ABI_MAJOR || gotMinor < 0 || gotMinor > ABI_MINOR) {
    const err = new Error(
      "junebug host ABI " + gotMajor + "." + gotMinor +
      " is not supported by contract " + ABI_MAJOR + "." + ABI_MINOR,
    );
    err.code = "ABI_MISMATCH";
    throw err;
  }
}

export function hostAccepts(hostMajor, hostMinor, moduleMajor, moduleMinor) {
  return (moduleMajor | 0) === (hostMajor | 0) &&
    (moduleMinor | 0) >= 0 &&
    (moduleMinor | 0) <= (hostMinor | 0);
}

const V1_IMPORTS = [
  "jb_print",
  "jb_panic",
  "jb_state",
  "jb_random",
  "jb_schema",
  "jb_effects",
];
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

function importMinor(imports) {
  if (!imports) {
    return 0;
  }
  for (let i = 0; i < imports.length; i++) {
    const item = imports[i];
    if (item.module === "jb" && (item.name === "jb_schema" || item.name === "jb_effects")) {
      return 1;
    }
  }
  return 0;
}

function exportMinor(imports, _exports) {
  return importMinor(imports);
}

export function moduleAbi(bytes) {
  const scan = scanModule(bytes);
  if (!scan.ok) {
    return { major: 0, minor: 0 };
  }
  const minor = exportMinor(scan.imports, scan.exports);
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

function makeWorld(overrides) {
  const store = new Map();
  const world = {
    wait: function (millis) {
      const ms = Number(millis) || 0;
      return new Promise(function (resolve) {
        setTimeout(resolve, ms < 0 ? 0 : ms);
      });
    },
    save: function (key, value) {
      store.set(String(key), String(value));
    },
    load: function (key) {
      const k = String(key);
      if (!store.has(k)) {
        throw new Error("missing key");
      }
      return store.get(k);
    },
    get: function (_url) {
      throw new Error("no network capability");
    },
  };
  if (overrides && typeof overrides === "object") {
    const keys = Object.keys(overrides);
    for (let i = 0; i < keys.length; i++) {
      const key = keys[i];
      if (overrides[key] !== undefined) {
        world[key] = overrides[key];
      }
    }
  }
  return world;
}

/**
 * Capability bag the adapter mounts.
 * `random.fill` writes WebCrypto bytes into the guest view and returns 0.
 * `schema.snapshot` stores raw `jb_schema` payloads in `state.contracts`.
 * `effects.snapshot` stores raw `jb_effects` payloads in `state.effectLists`.
 * `world` supplies get/wait/save/load, with optional overrides.
 * `state` also logs `effectsPerformed` and `receipts`.
 */
export function capabilityBag(worldOverrides) {
  const state = {
    stdout: "",
    stderr: "",
    snapshots: 0,
    randomFills: 0,
    contracts: [],
    effectLists: [],
    effectsPerformed: [],
    receipts: [],
  };
  return {
    state: state,
    store: {
      snapshot: function (bytes) {
        state.snapshots += 1;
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
    schema: {
      snapshot: function (bytes) {
        state.contracts.push(bytes);
      },
    },
    effects: {
      snapshot: function (bytes) {
        state.effectLists.push(bytes);
      },
    },
    world: makeWorld(worldOverrides),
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
      jb_state: function (ptr, len) {
        const mem = memory();
        const start = ptr >>> 0;
        const n = len < 0 ? 0 : len >>> 0;
        bag.store.snapshot(mem.slice(start, start + n));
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
      jb_schema: function (ptr, len) {
        const bytes = copySlice(memory(), ptr, len);
        if (bag.schema && typeof bag.schema.snapshot === "function") {
          bag.schema.snapshot(bytes);
        }
      },
      jb_effects: function (ptr, len) {
        const bytes = copySlice(memory(), ptr, len);
        if (bag.effects && typeof bag.effects.snapshot === "function") {
          bag.effects.snapshot(bytes);
        }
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
    snapshots: bag.state.snapshots,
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

function copySlice(mem, ptr, len) {
  const start = ptr >>> 0;
  const n = len < 0 ? 0 : len >>> 0;
  return mem.slice(start, start + n);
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

function writeU32(out, at, value) {
  const v = value >>> 0;
  out[at] = v & 255;
  out[at + 1] = (v >>> 8) & 255;
  out[at + 2] = (v >>> 16) & 255;
  out[at + 3] = (v >>> 24) & 255;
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

/**
 * One action envelope. Without payloadJson the envelope is format 1:
 *   [0x01, u32le nameLength, name]
 * With payloadJson it is format 2:
 *   [0x02, u32le nameLength, name, u32le payloadLength, payloadJson]
 * payloadJson is a JSON string (or UTF-8 bytes) of the action's named fields.
 */
export function encodeEvent(name, payloadJson) {
  const id = new TextEncoder().encode(String(name));
  const n = id.length;
  if (payloadJson === undefined || payloadJson === null) {
    const out = new Uint8Array(5 + n);
    out[0] = 1;
    writeU32(out, 1, n);
    out.set(id, 5);
    return out;
  }
  const payload = typeof payloadJson === "string"
    ? new TextEncoder().encode(payloadJson)
    : toBytes(payloadJson);
  const m = payload.length;
  const out = new Uint8Array(5 + n + 4 + m);
  out[0] = 2;
  writeU32(out, 1, n);
  out.set(id, 5);
  writeU32(out, 5 + n, m);
  out.set(payload, 9 + n);
  return out;
}

function decodeEnvelope(bytes, what) {
  const raw = toBytes(bytes);
  if (raw.length < 1 || raw[0] !== 1) {
    throw new Error(what + " byte 0 is not format 1");
  }
  const json = new TextDecoder("utf-8").decode(raw.subarray(1));
  return JSON.parse(json);
}

export function decodeState(bytes) {
  return decodeEnvelope(bytes, "jb_state");
}

function rawSchema(schema) {
  if (schema && typeof schema === "object" && schema.schema && schema.schema.types !== undefined) {
    return schema.schema;
  }
  return schema;
}

function isPlainObject(value) {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

function hasOwn(object, key) {
  return Object.prototype.hasOwnProperty.call(object, key);
}

function typeEntry(schema, ref, where) {
  if (!schema || !Array.isArray(schema.types)) {
    throw new Error(where + ": schema has no types array");
  }
  if (typeof ref === "number") {
    const entry = schema.types[ref];
    if (!entry) {
      throw new Error(where + ": type id " + ref + " is missing");
    }
    return entry;
  }
  if (typeof ref === "string") {
    for (let i = 0; i < schema.types.length; i++) {
      const entry = schema.types[i];
      if (entry && entry.name === ref) {
        return entry;
      }
    }
    throw new Error(where + ": type " + JSON.stringify(ref) + " is missing");
  }
  if (isPlainObject(ref)) {
    return ref;
  }
  throw new Error(where + ": bad type reference " + JSON.stringify(ref));
}

/**
 * Validate and decode a published contract schema into a friendly object.
 * Returns { version, state, action, request, types, stateType, actionType,
 * requestType, actions: [{name, fields: [{name, type}]}], schema }.
 * `type` in actions[].fields is the resolved type entry; nested references
 * still use the schema's type ids.
 */
export function decodeContract(schema) {
  const raw = rawSchema(schema);
  if (!isPlainObject(raw)) {
    throw new Error("schema must be an object");
  }
  if (raw.version !== 1) {
    throw new Error("schema version " + JSON.stringify(raw.version) + " is not 1");
  }
  if (!Array.isArray(raw.types)) {
    throw new Error("schema types must be an array");
  }
  if (raw.state === undefined || raw.state === null) {
    throw new Error("schema has no state type");
  }
  if (raw.action === undefined || raw.action === null) {
    throw new Error("schema has no action type");
  }
  const baseStateType = typeEntry(raw, raw.state, "schema.state");
  const stateType = baseStateType.kind === "Record"
    ? Object.assign({}, baseStateType, {
        fields: (baseStateType.fields || []).map(function (field) {
          return {
            name: field.name,
            type: typeEntry(raw, field.type, "schema.state." + field.name),
          };
        }),
      })
    : baseStateType;
  const actionType = typeEntry(raw, raw.action, "schema.action");
  if (actionType.kind !== "Enum") {
    throw new Error("schema action type is not an Enum");
  }
  const request = raw.request === undefined || raw.request === null || raw.request === -1 ? null : raw.request;
  const requestType = request === null ? null : typeEntry(raw, request, "schema.request");
  const actions = (actionType.cases || []).map(function (item) {
    const fields = (item.fields || []).map(function (field) {
      return {
        name: field.name,
        type: typeEntry(raw, field.type, "schema.action." + item.name + "." + field.name),
      };
    });
    return { name: item.name, fields: fields };
  });
  return {
    version: raw.version,
    state: raw.state,
    action: raw.action,
    request: request,
    types: raw.types,
    stateType: stateType,
    actionType: actionType,
    requestType: requestType,
    actions: actions,
    schema: raw,
  };
}

function decodeMapKey(schema, keyRef, key, path) {
  const t = typeEntry(schema, keyRef, path);
  if (t.kind === "Text") {
    return key;
  }
  if (t.kind === "Int") {
    if (!/^-?(0|[1-9][0-9]*)$/.test(key)) {
      throw new Error(path + ": map key " + JSON.stringify(key) + " is not an Int");
    }
    return key;
  }
  if (t.kind === "Bool") {
    if (key !== "true" && key !== "false") {
      throw new Error(path + ": map key " + JSON.stringify(key) + " is not a Bool");
    }
    return key;
  }
  if (t.kind === "Enum") {
    const cases = t.cases || [];
    for (let i = 0; i < cases.length; i++) {
      const c = cases[i];
      if (c.name === key && (c.fields || []).length === 0) {
        return key;
      }
    }
    throw new Error(path + ": map key " + JSON.stringify(key) + " is not a nullary enum case");
  }
  throw new Error(path + ": unsupported map key kind " + t.kind);
}

function decodeType(schema, ref, value, path) {
  const t = typeEntry(schema, ref, path);
  switch (t.kind) {
    case "Int":
      if (typeof value !== "number" || !Number.isFinite(value) || !Number.isInteger(value)) {
        throw new Error(path + ": expected Int, got " + JSON.stringify(value));
      }
      return value;
    case "Float":
      if (typeof value !== "number" || !Number.isFinite(value)) {
        throw new Error(path + ": expected Float, got " + JSON.stringify(value));
      }
      return value;
    case "Bool":
      if (typeof value !== "boolean") {
        throw new Error(path + ": expected Bool, got " + JSON.stringify(value));
      }
      return value;
    case "Text":
      if (typeof value !== "string") {
        throw new Error(path + ": expected Text, got " + JSON.stringify(value));
      }
      return value;
    case "Nothing":
      if (value !== null) {
        throw new Error(path + ": expected Nothing, got " + JSON.stringify(value));
      }
      return null;
    case "List":
    case "Set":
      if (!Array.isArray(value)) {
        throw new Error(path + ": expected " + t.kind + ", got " + JSON.stringify(value));
      }
      return value.map(function (item, index) {
        return decodeType(schema, t.of, item, path + "[" + index + "]");
      });
    case "Map": {
      if (!isPlainObject(value)) {
        throw new Error(path + ": expected Map, got " + JSON.stringify(value));
      }
      const out = {};
      const keys = Object.keys(value);
      for (let i = 0; i < keys.length; i++) {
        const key = keys[i];
        decodeMapKey(schema, t.key, key, path + "." + key);
        out[key] = decodeType(schema, t.value, value[key], path + "." + key);
      }
      return out;
    }
    case "Or": {
      const hasFail = t.failed !== null && t.failed !== undefined && t.failed !== -1;
      if (value === null) {
        return null;
      }
      if (isPlainObject(value)) {
        const keys = Object.keys(value);
        if (keys.length === 1 && keys[0] === "ok") {
          return { ok: decodeType(schema, t.ok, value.ok, path + ".ok") };
        }
        if (keys.length === 1 && keys[0] === "failed") {
          if (!hasFail) {
            throw new Error(path + ": failed variant on a maybe");
          }
          return { failed: decodeType(schema, t.failed, value.failed, path + ".failed") };
        }
      }
      if (!hasFail) {
        return { ok: decodeType(schema, t.ok, value, path) };
      }
      throw new Error(path + ": expected {ok}, {failed}, or null");
    }
    case "Record": {
      if (!isPlainObject(value)) {
        throw new Error(path + ": expected Record, got " + JSON.stringify(value));
      }
      const fields = t.fields || [];
      const declared = {};
      const out = {};
      for (let i = 0; i < fields.length; i++) {
        const field = fields[i];
        declared[field.name] = true;
        if (!hasOwn(value, field.name)) {
          throw new Error(path + ": missing field " + field.name);
        }
        out[field.name] = decodeType(schema, field.type, value[field.name], path + "." + field.name);
      }
      const keys = Object.keys(value);
      for (let i = 0; i < keys.length; i++) {
        if (!declared[keys[i]]) {
          throw new Error(path + ": unknown field " + keys[i]);
        }
      }
      return out;
    }
    case "Enum": {
      const cases = t.cases || [];
      let caseName = null;
      let rawFields = null;
      let hasFields = false;
      if (typeof value === "string") {
        caseName = value;
      } else if (isPlainObject(value)) {
        const keys = Object.keys(value);
        if (keys.length !== 1) {
          throw new Error(path + ": expected a single-key enum object, got " + JSON.stringify(value));
        }
        caseName = keys[0];
        rawFields = value[caseName];
        hasFields = true;
      } else {
        throw new Error(path + ": expected Enum, got " + JSON.stringify(value));
      }
      let found = null;
      for (let i = 0; i < cases.length; i++) {
        if (cases[i].name === caseName) {
          found = cases[i];
          break;
        }
      }
      if (!found) {
        throw new Error(path + ": unknown case " + JSON.stringify(caseName));
      }
      const fields = found.fields || [];
      if (!hasFields) {
        if (fields.length !== 0) {
          throw new Error(path + ": case " + caseName + " needs fields");
        }
        return { role: caseName };
      }
      if (!isPlainObject(rawFields)) {
        throw new Error(path + "." + caseName + ": expected fields object");
      }
      const declared = {};
      const out = { role: caseName };
      for (let i = 0; i < fields.length; i++) {
        const field = fields[i];
        declared[field.name] = true;
        if (!hasOwn(rawFields, field.name)) {
          throw new Error(path + "." + caseName + ": missing field " + field.name);
        }
        out[field.name] = decodeType(
          schema,
          field.type,
          rawFields[field.name],
          path + "." + caseName + "." + field.name,
        );
      }
      const keys = Object.keys(rawFields);
      for (let i = 0; i < keys.length; i++) {
        if (!declared[keys[i]]) {
          throw new Error(path + "." + caseName + ": unknown field " + keys[i]);
        }
      }
      return out;
    }
    default:
      throw new Error(path + ": unknown type kind " + JSON.stringify(t.kind));
  }
}

/** Decode a wire JSON value against a schema type id (or resolved type). */
export function decodeTyped(schema, id, value) {
  return decodeType(rawSchema(schema), id, value, "$");
}

function encodeMapKey(schema, keyRef, key, path) {
  const t = typeEntry(schema, keyRef, path);
  if (t.kind === "Text" || t.kind === "Int" || t.kind === "Bool") {
    decodeMapKey(schema, keyRef, key, path);
    return key;
  }
  if (t.kind === "Enum") {
    decodeMapKey(schema, keyRef, key, path);
    return key;
  }
  throw new Error(path + ": unsupported map key kind " + t.kind);
}

function encodeEnumCase(schema, item, object, providedKeys, path) {
  const fields = item.fields || [];
  const declared = {};
  for (let i = 0; i < fields.length; i++) {
    declared[fields[i].name] = true;
  }
  if (fields.length === 0) {
    if (providedKeys.length !== 0) {
      throw new Error(path + ": case " + item.name + " takes no fields");
    }
    return item.name;
  }
  const out = {};
  for (let i = 0; i < fields.length; i++) {
    const field = fields[i];
    if (!hasOwn(object, field.name)) {
      throw new Error(path + ": case " + item.name + " is missing field " + field.name);
    }
    out[field.name] = encodeType(
      schema,
      field.type,
      object[field.name],
      path + "." + field.name,
    );
  }
  for (let i = 0; i < providedKeys.length; i++) {
    if (!declared[providedKeys[i]]) {
      throw new Error(path + ": case " + item.name + " has no field " + providedKeys[i]);
    }
  }
  const wire = {};
  wire[item.name] = out;
  return wire;
}

function encodeType(schema, ref, value, path) {
  const t = typeEntry(schema, ref, path);
  switch (t.kind) {
    case "Int":
      if (typeof value !== "number" || !Number.isFinite(value) || !Number.isInteger(value)) {
        throw new Error(path + ": expected Int, got " + JSON.stringify(value));
      }
      return value;
    case "Float":
      if (typeof value !== "number" || !Number.isFinite(value)) {
        throw new Error(path + ": expected Float, got " + JSON.stringify(value));
      }
      return value;
    case "Bool":
      if (typeof value !== "boolean") {
        throw new Error(path + ": expected Bool, got " + JSON.stringify(value));
      }
      return value;
    case "Text":
      if (typeof value !== "string") {
        throw new Error(path + ": expected Text, got " + JSON.stringify(value));
      }
      return value;
    case "Nothing":
      if (value !== null && value !== undefined) {
        throw new Error(path + ": expected Nothing, got " + JSON.stringify(value));
      }
      return null;
    case "List":
    case "Set":
      if (!Array.isArray(value)) {
        throw new Error(path + ": expected " + t.kind + ", got " + JSON.stringify(value));
      }
      return value.map(function (item, index) {
        return encodeType(schema, t.of, item, path + "[" + index + "]");
      });
    case "Map": {
      if (!isPlainObject(value)) {
        throw new Error(path + ": expected Map, got " + JSON.stringify(value));
      }
      const out = {};
      const keys = Object.keys(value);
      for (let i = 0; i < keys.length; i++) {
        const key = keys[i];
        encodeMapKey(schema, t.key, key, path + "." + key);
        out[key] = encodeType(schema, t.value, value[key], path + "." + key);
      }
      return out;
    }
    case "Or": {
      const hasFail = t.failed !== null && t.failed !== undefined && t.failed !== -1;
      if (value === null || value === undefined) {
        if (hasFail) {
          throw new Error(path + ": expected {ok} or {failed}");
        }
        return null;
      }
      if (hasFail) {
        if (!isPlainObject(value)) {
          throw new Error(path + ": expected {ok} or {failed}");
        }
        const keys = Object.keys(value);
        if (keys.length !== 1) {
          throw new Error(path + ": expected {ok} or {failed}");
        }
        if (keys[0] === "ok") {
          return { ok: encodeType(schema, t.ok, value.ok, path + ".ok") };
        }
        if (keys[0] === "failed") {
          return { failed: encodeType(schema, t.failed, value.failed, path + ".failed") };
        }
        throw new Error(path + ": expected {ok} or {failed}");
      }
      if (isPlainObject(value) && Object.keys(value).length === 1 && hasOwn(value, "ok")) {
        return { ok: encodeType(schema, t.ok, value.ok, path + ".ok") };
      }
      return { ok: encodeType(schema, t.ok, value, path) };
    }
    case "Record": {
      if (!isPlainObject(value)) {
        throw new Error(path + ": expected Record, got " + JSON.stringify(value));
      }
      const fields = t.fields || [];
      const declared = {};
      const out = {};
      for (let i = 0; i < fields.length; i++) {
        const field = fields[i];
        declared[field.name] = true;
        if (!hasOwn(value, field.name) || value[field.name] === undefined) {
          throw new Error(path + ": missing field " + field.name);
        }
        out[field.name] = encodeType(schema, field.type, value[field.name], path + "." + field.name);
      }
      const keys = Object.keys(value);
      for (let i = 0; i < keys.length; i++) {
        if (!declared[keys[i]]) {
          throw new Error(path + ": unknown field " + keys[i]);
        }
      }
      return out;
    }
    case "Enum": {
      const cases = t.cases || [];
      function findCase(name) {
        for (let i = 0; i < cases.length; i++) {
          if (cases[i].name === name) {
            return cases[i];
          }
        }
        return null;
      }
      if (typeof value === "string") {
        const item = findCase(value);
        if (!item) {
          throw new Error(path + ": unknown case " + JSON.stringify(value));
        }
        if ((item.fields || []).length !== 0) {
          throw new Error(path + ": case " + value + " needs fields");
        }
        return value;
      }
      if (!isPlainObject(value)) {
        throw new Error(path + ": expected Enum, got " + JSON.stringify(value));
      }
      const keys = Object.keys(value);
      if (keys.indexOf("kind") !== -1 || keys.indexOf("role") !== -1) {
        const tagKey = keys.indexOf("kind") !== -1 ? "kind" : "role";
        const name = value[tagKey];
        if (typeof name === "string") {
          const item = findCase(name);
          if (!item) {
            throw new Error(path + ": unknown case " + JSON.stringify(name));
          }
          const rest = keys.filter(function (key) { return key !== tagKey; });
          return encodeEnumCase(schema, item, value, rest, path + "." + name);
        }
      }
      if (keys.length === 1) {
        const name = keys[0];
        const item = findCase(name);
        if (!item) {
          throw new Error(path + ": unknown case " + JSON.stringify(name));
        }
        const raw = value[name];
        if ((item.fields || []).length === 0) {
          if (raw === undefined || raw === null || (isPlainObject(raw) && Object.keys(raw).length === 0)) {
            return name;
          }
          throw new Error(path + ": case " + name + " takes no fields");
        }
        if (!isPlainObject(raw)) {
          throw new Error(path + ": case " + name + " needs a fields object");
        }
        return encodeEnumCase(schema, item, raw, Object.keys(raw), path + "." + name);
      }
      throw new Error(path + ": expected an enum case");
    }
    default:
      throw new Error(path + ": unknown type kind " + JSON.stringify(t.kind));
  }
}

/** Encode a friendly JS value into wire JSON for a schema type id. */
export function encodeTyped(schema, id, value) {
  return encodeType(rawSchema(schema), id, value, "$");
}

/**
 * Encode an action by name. A nullary action (or no fields argument) uses
 * the 1.x envelope. An action with declared fields validates and encodes
 * each field with encodeTyped and uses the payload envelope (format 2).
 */
export function encodeAction(schema, name, fields) {
  const raw = rawSchema(schema);
  const contract = schema && schema.actions && schema.schema && schema.schema.types !== undefined
    ? schema
    : decodeContract(raw);
  let action = null;
  for (let i = 0; i < contract.actions.length; i++) {
    if (contract.actions[i].name === name) {
      action = contract.actions[i];
      break;
    }
  }
  if (!action) {
    throw new Error("unknown action " + JSON.stringify(name));
  }
  if (fields === undefined || fields === null) {
    if (action.fields.length === 0) {
      return encodeEvent(name);
    }
    throw new Error(
      "action " + name + " needs fields: " +
      action.fields.map(function (field) { return field.name; }).join(", "),
    );
  }
  if (!isPlainObject(fields)) {
    throw new Error("action " + name + " fields must be an object");
  }
  const keys = Object.keys(fields);
  if (action.fields.length === 0) {
    if (keys.length === 0) {
      return encodeEvent(name);
    }
    throw new Error("action " + name + " takes no fields");
  }
  const declared = {};
  const wire = {};
  for (let i = 0; i < action.fields.length; i++) {
    const field = action.fields[i];
    declared[field.name] = true;
    if (!hasOwn(fields, field.name) || fields[field.name] === undefined) {
      throw new Error("action " + name + " is missing field " + field.name);
    }
    wire[field.name] = encodeTyped(raw, field.type, fields[field.name]);
  }
  for (let i = 0; i < keys.length; i++) {
    if (!declared[keys[i]]) {
      throw new Error("action " + name + " has no field " + keys[i]);
    }
  }
  return encodeEvent(name, JSON.stringify(wire));
}

function deepEqual(a, b) {
  if (a === b) {
    return true;
  }
  if (typeof a !== "object" || typeof b !== "object" || a === null || b === null) {
    return false;
  }
  const aArray = Array.isArray(a);
  const bArray = Array.isArray(b);
  if (aArray !== bArray) {
    return false;
  }
  if (aArray) {
    if (a.length !== b.length) {
      return false;
    }
    for (let i = 0; i < a.length; i++) {
      if (!deepEqual(a[i], b[i])) {
        return false;
      }
    }
    return true;
  }
  const aKeys = Object.keys(a);
  const bKeys = Object.keys(b);
  if (aKeys.length !== bKeys.length) {
    return false;
  }
  for (let i = 0; i < aKeys.length; i++) {
    const key = aKeys[i];
    if (!hasOwn(b, key) || !deepEqual(a[key], b[key])) {
      return false;
    }
  }
  return true;
}

function containsDeep(list, item) {
  if (!Array.isArray(list)) {
    return false;
  }
  for (let i = 0; i < list.length; i++) {
    if (deepEqual(list[i], item)) {
      return true;
    }
  }
  return false;
}

function errorDetail(err) {
  if (err && typeof err === "object" && err.message) {
    return String(err.message);
  }
  return String(err);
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
  const world = bag.world || makeWorld();
  const states = [];
  const requests = [];
  const effects = { performed: [], discarded: [], errors: [] };
  let latestRequests = [];
  let instance;
  let panicked = false;

  const session = {
    status: 0,
    stdout: "",
    stderr: "",
    states: states,
    bag: bag,
    instance: null,
    schema: null,
    contract: null,
    requests: requests,
    effects: effects,
    sendEvent: null,
    sendAction: null,
    restore: null,
  };

  function memory() {
    return new Uint8Array(instance.exports.memory.buffer);
  }

  function dispatchEnvelope(encoded) {
    const exp = instance.exports;
    if (typeof exp.jb_event !== "function" || typeof exp.jb_event_buf_ptr !== "function") {
      throw new Error("module does not export an event buffer");
    }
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
  }

  function deliverReceipt(effect, kind, fields, receipt) {
    const still = containsDeep(latestRequests, effect);
    const record = { kind: kind, effect: effect, receipt: receipt, delivered: still };
    if (bag.state && Array.isArray(bag.state.receipts)) {
      bag.state.receipts.push(record);
    }
    if (!still) {
      effects.discarded.push({ kind: kind, effect: effect, reason: "left request" });
      return;
    }
    const contract = session.contract;
    let hearing = null;
    if (contract && Array.isArray(contract.actions)) {
      for (let i = 0; i < contract.actions.length; i++) {
        if (contract.actions[i].name === "hearing") {
          hearing = contract.actions[i];
          break;
        }
      }
    }
    if (!hearing || hearing.fields.length === 0) {
      effects.discarded.push({ kind: kind, effect: effect, reason: "no hearing action" });
      return;
    }
    const wire = {};
    wire[hearing.fields[0].name] = receipt;
    const envelope = encodeEvent("hearing", JSON.stringify(wire));
    try {
      dispatchEnvelope(envelope);
    } catch (err) {
      effects.errors.push(err);
    }
  }

  function performEffect(effect) {
    let kind;
    let fields;
    if (typeof effect === "string") {
      kind = effect;
      fields = {};
    } else if (isPlainObject(effect)) {
      const keys = Object.keys(effect);
      if (keys.length !== 1) {
        effects.errors.push(new Error("malformed effect " + JSON.stringify(effect)));
        return;
      }
      kind = keys[0];
      fields = isPlainObject(effect[kind]) ? effect[kind] : {};
    } else {
      effects.errors.push(new Error("malformed effect " + JSON.stringify(effect)));
      return;
    }
    const record = { kind: kind, effect: effect };
    effects.performed.push(record);
    if (bag.state && Array.isArray(bag.state.effectsPerformed)) {
      bag.state.effectsPerformed.push(record);
    }
    let outcome;
    try {
      const handler = world[kind];
      if (typeof handler !== "function") {
        throw new Error("no " + kind + " capability");
      }
      if (kind === "get") {
        outcome = handler.call(world, fields.url);
      } else if (kind === "wait") {
        outcome = handler.call(world, fields.millis);
      } else if (kind === "save") {
        outcome = handler.call(world, fields.key, fields.value);
      } else if (kind === "load") {
        outcome = handler.call(world, fields.key);
      } else {
        throw new Error("unknown effect " + kind);
      }
    } catch (err) {
      const receipt = { failed: { reply: fields.reply, detail: errorDetail(err) } };
      Promise.resolve().then(function () {
        deliverReceipt(effect, kind, fields, receipt);
      });
      return;
    }
    Promise.resolve(outcome).then(function (value) {
      const receipt = {
        ok: {
          reply: fields.reply,
          value: value === null || value === undefined ? "" : String(value),
        },
      };
      deliverReceipt(effect, kind, fields, receipt);
    }, function (err) {
      const receipt = { failed: { reply: fields.reply, detail: errorDetail(err) } };
      deliverReceipt(effect, kind, fields, receipt);
    });
  }

  function handleRequests(list) {
    requests.push(list);
    const previous = latestRequests;
    latestRequests = list;
    for (let i = 0; i < list.length; i++) {
      const effect = list[i];
      if (!containsDeep(previous, effect)) {
        performEffect(effect);
      }
    }
  }

  const userSnapshot = bag.store.snapshot;
  bag.store.snapshot = function (payload) {
    if (userSnapshot) {
      userSnapshot(payload);
    }
    states.push(payload);
    if (parent) {
      renderState(parent, decodeState(payload), function (action) {
        session.sendEvent(action);
      });
    }
  };

  const imports = {
    jb: {
      jb_print: function (ptr, len) {
        bag.log.print(decode(memory(), ptr, len));
      },
      jb_panic: function (ptr, len) {
        panicked = true;
        bag.log.panic(decode(memory(), ptr, len));
      },
      jb_state: function (ptr, len) {
        const bytes = copySlice(memory(), ptr, len);
        bag.store.snapshot(bytes);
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
      jb_schema: function (ptr, len) {
        const bytes = copySlice(memory(), ptr, len);
        if (bag.schema && typeof bag.schema.snapshot === "function") {
          bag.schema.snapshot(bytes);
        }
        const schema = decodeEnvelope(bytes, "jb_schema");
        session.schema = schema;
        session.contract = decodeContract(schema);
      },
      jb_effects: function (ptr, len) {
        const bytes = copySlice(memory(), ptr, len);
        if (bag.effects && typeof bag.effects.snapshot === "function") {
          bag.effects.snapshot(bytes);
        }
        const list = decodeEnvelope(bytes, "jb_effects");
        if (!Array.isArray(list)) {
          throw new Error("jb_effects payload is not a list");
        }
        handleRequests(list);
      },
    },
  };

  const module = new WebAssembly.Module(bytes);
  instance = new WebAssembly.Instance(module, imports);
  session.instance = instance;

  function sendEvent(action, fields) {
    if (fields !== undefined) {
      if (!session.contract) {
        throw new Error("module did not publish a schema");
      }
      return dispatchEnvelope(encodeAction(session.contract, action, fields));
    }
    return dispatchEnvelope(encodeEvent(action));
  }

  function restore(bytes) {
    const exp = instance.exports;
    if (typeof exp.jb_restore !== "function") {
      throw new Error("module does not export jb_restore");
    }
    if (typeof exp.jb_event_buf_ptr !== "function") {
      throw new Error("module does not export an event buffer");
    }
    const snapshot = typeof bytes === "string"
      ? new TextEncoder().encode(bytes)
      : toBytes(bytes);
    const cap = typeof exp.jb_event_buf_cap === "function" ? exp.jb_event_buf_cap() | 0 : 0;
    if (snapshot.length > cap) {
      throw new Error("snapshot exceeds jb_event_buf_cap " + cap);
    }
    const ptr = exp.jb_event_buf_ptr() >>> 0;
    new Uint8Array(exp.memory.buffer).set(snapshot, ptr);
    try {
      exp.jb_restore(ptr, snapshot.length);
    } catch (err) {
      if (!panicked && bag.state.stderr.length === 0) {
        bag.log.panic(String(err) + "\n");
      }
      const error = new Error(bag.state.stderr || String(err));
      error.code = "JB_TRAP";
      throw error;
    }
  }

  session.sendEvent = sendEvent;
  session.sendAction = sendEvent;
  session.restore = restore;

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
  session.status = status;
  session.stdout = bag.state.stdout;
  session.stderr = bag.state.stderr;
  return session;
}

/* Adapter-owned presentation. junebug knows nothing about this view; the
 * adapter reads State and sends Action. */
function renderState(parent, value, send) {
  while (parent.firstChild) {
    parent.removeChild(parent.firstChild);
  }
  if (!value || typeof value !== "object" || typeof value.count !== "number") {
    const pre = document.createElement("pre");
    pre.textContent = JSON.stringify(value);
    parent.appendChild(pre);
    return;
  }
  const heading = document.createElement("h1");
  heading.textContent = String(value.count);
  parent.appendChild(heading);
  const plus = document.createElement("button");
  plus.type = "button";
  plus.textContent = "+";
  plus.addEventListener("click", function () { send("add1ToCount"); });
  const minus = document.createElement("button");
  minus.type = "button";
  minus.textContent = "-";
  minus.addEventListener("click", function () { send("subtract1FromCount"); });
  parent.appendChild(plus);
  parent.appendChild(minus);
}
