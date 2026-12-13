/**
 * ABI v1 multi-module host stress.
 *
 * Capability bag (same layout as hosts/stress/c/abi_host.c):
 *   0..3 magic J B C B
 *   4    ABI major (only 1 is accepted)
 *   5    flags
 *   6    capability count
 *   7    reserved
 *   8..  ids: 1 print, 2 panic, 3 state, 4 random
 *
 * Several compiled modules stay instantiated together. Round-trips copy
 * print/panic bytes out of each module's linear memory, reject malformed
 * bags and ABI major mismatches, and recover after traps.
 */
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

const build = process.argv[2];
if (!build) {
  process.stderr.write("usage: abi-stress.mjs BUILD\n");
  process.exit(2);
}
if (typeof global.gc !== "function") {
  process.stderr.write("abi stress needs node --expose-gc\n");
  process.exit(2);
}

const decoder = new TextDecoder("utf-8");
const stats = {
  trips: 0,
  calls: 0,
  prints: 0,
  panics: 0,
  snapshots: 0,
  randoms: 0,
  bytes: 0,
  malformed: 0,
  abi: 0,
  traps: 0,
  retraps: 0,
  recoveries: 0,
  unexpectedReturn: 0,
  pq: 0,
};
let capture = "";

function fail(message) {
  process.stderr.write(`abi stress: ${message}\n`);
  process.exit(1);
}

function rssKb() {
  const text = readFileSync("/proc/self/status", "utf8");
  const match = text.match(/^VmRSS:\s+(\d+)\s+kB/m);
  if (!match) {
    fail("VmRSS missing");
  }
  return Number(match[1]);
}

function bag(major, caps) {
  const buf = new Uint8Array(8 + caps.length);
  buf[0] = 0x4a;
  buf[1] = 0x42;
  buf[2] = 0x43;
  buf[3] = 0x42;
  buf[4] = major & 255;
  buf[6] = caps.length & 255;
  for (let i = 0; i < caps.length; i++) {
    buf[8 + i] = caps[i];
  }
  return buf;
}

function accept(bytes) {
  if (!bytes || bytes.length < 8) {
    return "malformed";
  }
  if (bytes[0] !== 0x4a || bytes[1] !== 0x42 || bytes[2] !== 0x43 || bytes[3] !== 0x42) {
    return "malformed";
  }
  if (bytes[4] !== 1) {
    return "abi";
  }
  const count = bytes[6];
  if (8 + count > bytes.length) {
    return "malformed";
  }
  let sawPrint = false;
  let sawPanic = false;
  for (let i = 0; i < count; i++) {
    const id = bytes[8 + i];
    if (id < 1 || id > 4) {
      return "malformed";
    }
    if (id === 1) {
      sawPrint = true;
    }
    if (id === 2) {
      sawPanic = true;
    }
  }
  if (!sawPrint || !sawPanic) {
    return "malformed";
  }
  return "ok";
}

const GOOD = bag(1, [1, 2]);
const EMPTY = new Uint8Array();
const TRUNC = bag(1, [1, 2]).subarray(0, 4);
const BAD_MAGIC = bag(1, [1, 2]);
BAD_MAGIC[0] = 0;
const BAD_ID = bag(1, [9, 2]);
const SHORT = bag(1, [1]);
const MAJOR2 = bag(2, [1, 2]);
const MAJOR0 = bag(0, [1, 2]);
const MAJOR99 = bag(99, [1, 2]);

function readMem(instance, ptr, len) {
  const mem = new Uint8Array(instance.exports.memory.buffer);
  const start = ptr >>> 0;
  const n = len | 0;
  if (n <= 0 || start >= mem.length) {
    return "";
  }
  const end = Math.min(mem.length, start + n);
  return decoder.decode(mem.subarray(start, end));
}

function instantiate(slot) {
  let instance;
  const imports = {
    jb: {
      jb_print(ptr, len) {
        const text = readMem(instance, ptr, len);
        capture += text;
        stats.prints += 1;
        stats.bytes += text.length;
      },
      jb_panic(ptr, len) {
        const text = readMem(instance, ptr, len);
        capture += text;
        stats.panics += 1;
        stats.bytes += text.length;
      },
      jb_state(ptr, len) {
        const text = readMem(instance, ptr, len);
        stats.snapshots += 1;
        stats.bytes += text.length;
      },
      jb_random(ptr, len) {
        stats.randoms += 1;
        const mem = new Uint8Array(instance.exports.memory.buffer);
        let n = len | 0;
        const start = ptr >>> 0;
        if (n < 0) {
          n = 0;
        }
        for (let i = 0; i < n && start + i < mem.length; i++) {
          mem[start + i] = (i * 17 + 3) & 255;
        }
        return 0;
      },
    },
  };
  instance = new WebAssembly.Instance(slot.module, imports);
  if (!instance.exports.memory) {
    fail("ABI v1 memory export missing");
  }
  for (const name of ["jb_entry", "jb_fail_ptr", "jb_fail_len", "jb_halt_code_get"]) {
    if (typeof instance.exports[name] !== "function") {
      fail(`ABI v1 export ${name} missing`);
    }
  }
  slot.instance = instance;
  return instance;
}

function load(name, file, trap) {
  const path = join(build, file);
  if (!existsSync(path)) {
    fail(`missing ${path}`);
  }
  const slot = {
    name,
    trap,
    module: new WebAssembly.Module(readFileSync(path)),
    instance: null,
  };
  instantiate(slot);
  return slot;
}

const mods = {
  hello: load("hello", "01-hello.wasm", false),
  words: load("words", "06-words.wasm", false),
  divzero: load("divzero", "divzero.wasm", true),
  overflow: load("overflow", "overflow.wasm", true),
};
if (existsSync(join(build, "pq.wasm"))) {
  mods.pq = load("pq", "pq.wasm", false);
}

function memBytes(name) {
  return mods[name].instance.exports.memory.buffer.byteLength;
}

function callEntry(name) {
  capture = "";
  stats.calls += 1;
  return mods[name].instance.exports.jb_entry() | 0;
}

function prime(name, expect) {
  let rc = 0;
  let threw = false;
  try {
    rc = callEntry(name);
  } catch (err) {
    threw = true;
    capture += "";
    void err;
  }
  if (mods[name].trap) {
    if (!threw) {
      fail(`${name} did not trap on prime (status ${rc})`);
    }
    let code = -1;
    try {
      code = mods[name].instance.exports.jb_halt_code_get() | 0;
    } catch {
      code = -1;
    }
    if (code !== 70 && code !== -1) {
      fail(`${name} halt code ${code}`);
    }
    return;
  }
  if (threw || rc !== 0) {
    fail(`${name} prime status ${rc} threw=${threw} out=${capture}`);
  }
  if (expect != null && capture !== expect) {
    fail(`${name} stdout ${JSON.stringify(capture)}`);
  }
}

prime("hello", "hello, world\n");
prime("words", null);
if (!capture.includes("distinct words")) {
  fail(`words stdout ${JSON.stringify(capture)}`);
}
prime("divzero", null);
prime("overflow", null);
if (mods.pq) {
  const rc = callEntry("pq");
  stats.pq = 1;
  if (rc !== 0 || !capture.includes("pq")) {
    fail(`pq status ${rc} out=${JSON.stringify(capture)}`);
  }
}

const helloMem = memBytes("hello");
const wordsMem = memBytes("words");
const loaded = Object.keys(mods).length;
if (loaded < 4) {
  fail(`expected simultaneous modules, have ${loaded}`);
}

function roundTrip(name, raw) {
  stats.trips += 1;
  const verdict = accept(raw);
  if (verdict === "abi") {
    stats.abi += 1;
    return;
  }
  if (verdict !== "ok") {
    stats.malformed += 1;
    return;
  }
  const slot = mods[name];
  try {
    const rc = callEntry(name);
    if (slot.trap) {
      stats.unexpectedReturn += 1;
      fail(`${name} returned ${rc} from a trap program`);
    }
    if (rc !== 0) {
      fail(`${name} returned ${rc}`);
    }
  } catch (err) {
    if (!slot.trap) {
      fail(`${name} trapped: ${err}`);
    }
    stats.traps += 1;
    let code = -1;
    try {
      code = slot.instance.exports.jb_halt_code_get() | 0;
    } catch {
      code = -1;
    }
    if (code !== 70 && code !== -1) {
      fail(`${name} halt ${code}`);
    }
    const hello = callEntry("hello");
    if (hello !== 0) {
      fail(`hello returned ${hello} after ${name} trap`);
    }
    stats.recoveries += 1;
    let retrapped = false;
    try {
      slot.instance.exports.jb_entry();
    } catch {
      retrapped = true;
    }
    if (!retrapped) {
      fail(`${name} did not trap again`);
    }
    stats.retraps += 1;
    if (stats.traps % 10 === 0) {
      instantiate(slot);
    }
  }
}

const samples = [];
function sample(trip) {
  global.gc();
  samples.push({
    trip,
    rss: rssKb(),
    heap: process.memoryUsage().heapUsed,
  });
}

const TRIPS = 12000;
for (let i = 0; i < TRIPS; i++) {
  const slot = i % 20;
  if (slot === 0) {
    roundTrip(i % 40 === 0 ? "divzero" : "overflow", GOOD);
  } else if (slot === 1) {
    roundTrip("hello", EMPTY);
  } else if (slot === 2) {
    roundTrip("hello", slot === 2 && i % 60 === 2 ? MAJOR0 : MAJOR2);
  } else if (slot === 3) {
    roundTrip("words", i % 40 === 3 ? TRUNC : BAD_MAGIC);
  } else if (slot === 4) {
    roundTrip("hello", i % 40 === 4 ? SHORT : BAD_ID);
  } else if (slot === 19) {
    roundTrip("words", MAJOR99);
  } else if (slot % 2 === 0) {
    roundTrip("words", GOOD);
  } else {
    roundTrip("hello", GOOD);
  }
  if ((i + 1) % 1000 === 0) {
    sample(i + 1);
  }
}

if (memBytes("hello") !== helloMem) {
  fail(`hello wasm memory grew ${helloMem} -> ${memBytes("hello")}`);
}
if (memBytes("words") !== wordsMem) {
  fail(`words wasm memory grew ${wordsMem} -> ${memBytes("words")}`);
}
if (stats.trips < 10000) {
  fail(`trips ${stats.trips}`);
}
if (stats.prints < 1000 || stats.bytes < 1000) {
  fail(`string traffic prints=${stats.prints} bytes=${stats.bytes}`);
}
if (stats.malformed < 100 || stats.abi < 100) {
  fail(`rejects malformed=${stats.malformed} abi=${stats.abi}`);
}
if (stats.traps < 100 || stats.recoveries < 100 || stats.retraps < 100) {
  fail(`traps ${stats.traps} recoveries ${stats.recoveries}`);
}
if (stats.unexpectedReturn !== 0) {
  fail(`unexpected returns ${stats.unexpectedReturn}`);
}
if (samples.length < 2) {
  fail("no rss samples");
}

let spikes = 0;
for (let i = 1; i < samples.length; i++) {
  const dRss = samples[i].rss - samples[i - 1].rss;
  const dHeap = samples[i].heap - samples[i - 1].heap;
  // A 4 MiB RSS jump or a 1 MiB heap jump in one thousand trips is a spike.
  if (dRss > 4096 || dHeap > 1024 * 1024) {
    spikes += 1;
  }
}
const rssDelta = samples[samples.length - 1].rss - samples[0].rss;
const heapDelta = samples[samples.length - 1].heap - samples[0].heap;
// Steady runs sit near 5 MiB RSS and a few dozen KiB of heap. These caps
// still fail a leak on the order of 1 KiB per round-trip.
if (spikes > 1 || rssDelta > 10240 || heapDelta > 1024 * 1024) {
  fail(
    `memory growth spikes=${spikes} rss_delta_kb=${rssDelta} heap_delta=${heapDelta} samples=${JSON.stringify(samples)}`,
  );
}

const finalHello = callEntry("hello");
if (finalHello !== 0 || capture !== "hello, world\n") {
  fail(`final hello ${finalHello} ${JSON.stringify(capture)}`);
}

process.stdout.write(
  `stress modules=${loaded} trips=${stats.trips} calls=${stats.calls} prints=${stats.prints} panics=${stats.panics} bytes=${stats.bytes} bag_rejects=${stats.malformed} abi_rejects=${stats.abi} traps=${stats.traps} recoveries=${stats.recoveries} retraps=${stats.retraps} pq=${stats.pq} rss_delta_kb=${rssDelta} heap_delta=${heapDelta} wasm_hello=${helloMem} wasm_words=${wordsMem} wasm_stable=1 spikes=${spikes}\n`,
);
