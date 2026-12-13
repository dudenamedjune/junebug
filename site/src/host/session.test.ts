import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { withAbiSection } from "./abi";
import { cell } from "./cell";
import { encodeEvent } from "./event";
import { JbAbiError, browserLoader, openRecording, startSession, type JbSnapshot, type WasmLoader } from "./junebug-host";
import { JbStateError, decodeStateJson, readCounterState } from "./state";
import { STATE_EVENT_AT, STATE_EVENT_CAP, stateModule } from "./state-fixture";

const wasmDir = join(dirname(fileURLToPath(import.meta.url)), "../wasm");

const readWasm = (id: string): Uint8Array => Uint8Array.from(readFileSync(join(wasmDir, `${id}.wasm`)));

const textOf = (snapshot: JbSnapshot): string => new TextDecoder().decode(snapshot.bytes.subarray(1));

const blockedLoader = (): { readonly loader: WasmLoader; readonly notes: ReturnType<typeof cell<readonly string[]>> } => {
  const notes = cell<readonly string[]>([]);
  const loader: WasmLoader = {
    compile: () => {
      notes.put([...notes.read(), "compile"]);
      return Promise.reject(new Error("compiled"));
    },
    instantiate: () => {
      notes.put([...notes.read(), "instantiate"]);
      throw new Error("instantiated");
    },
  };
  return { loader, notes };
};

const captureLoader = (): { readonly loader: WasmLoader; readonly instance: ReturnType<typeof cell<WebAssembly.Instance | null>> } => {
  const instance = cell<WebAssembly.Instance | null>(null);
  const loader: WasmLoader = {
    compile: (bytes) => browserLoader.compile(bytes),
    instantiate: (module, imports) => {
      const created = browserLoader.instantiate(module, imports);
      instance.put(created);
      return created;
    },
  };
  return { loader, instance };
};

const memoryCopy = (instance: WebAssembly.Instance | null): Uint8Array => {
  if (instance === null) {
    throw new Error("missing instance");
  }
  const memory = instance.exports.memory;
  if (!(memory instanceof WebAssembly.Memory)) {
    throw new Error("missing memory");
  }
  return new Uint8Array(memory.buffer).slice();
};

const sameBytes = (left: Uint8Array, right: Uint8Array): boolean =>
  left.length === right.length && left.every((byte, index) => byte === right[index]);

const eventRegion = (bytes: Uint8Array): Uint8Array => bytes.slice(STATE_EVENT_AT, STATE_EVENT_AT + STATE_EVENT_CAP);

describe("state bytes", () => {
  it("rejects a bad version and a missing counter field", () => {
    expect(decodeStateJson(Uint8Array.from([0x01, ...new TextEncoder().encode('{"count":0,"step":1}')]))).toEqual({
      count: 0,
      step: 1,
    });
    expect(() => decodeStateJson(Uint8Array.from([0x02, 0x7b, 0x7d]))).toThrow(JbStateError);
    expect(() => readCounterState({ count: 1 })).toThrow(/step/);
    expect(readCounterState({ count: -4, step: 5 })).toEqual({ count: -4, step: 5 });
  });
});

describe("startSession", () => {
  it("keeps one snapshot, copies it out of guest memory, and applies increment", async () => {
    const session = await startSession(stateModule(), openRecording());
    expect(session.status).toBe(0);
    expect(session.retained()).toBe(1);
    const initial = session.snapshot();
    if (initial === null) {
      throw new Error("missing snapshot");
    }
    expect(initial.bytes[0]).toBe(0x01);
    expect(textOf(initial)).toBe('{"count":0,"step":1}');
    const first = session.send("increment");
    const held = Uint8Array.from(first.bytes);
    expect(textOf(session.send("nope"))).toBe('{"count":0,"step":1}');
    expect(textOf(session.send("increment"))).toBe('{"count":1,"step":1}');
    expect([...held]).toEqual([...first.bytes]);
    expect(session.retained()).toBe(1);
  });

  it("accepts an envelope that fills jb_event_buf_cap and rejects cap + 1 before any guest write", async () => {
    const captured = captureLoader();
    const session = await startSession(stateModule(), openRecording(), captured.loader);
    const exact = "x".repeat(STATE_EVENT_CAP - 5);
    const over = "x".repeat(STATE_EVENT_CAP - 4);
    expect(encodeEvent(exact).byteLength).toBe(STATE_EVENT_CAP);
    expect(encodeEvent(over).byteLength).toBe(STATE_EVENT_CAP + 1);
    expect(textOf(session.send(exact))).toBe('{"count":0,"step":1}');
    const before = eventRegion(memoryCopy(captured.instance.read()));
    expect(before).toEqual(encodeEvent(exact));
    expect(() => session.send(over)).toThrow(`event exceeds jb_event_buf_cap ${STATE_EVENT_CAP}`);
    expect(sameBytes(eventRegion(memoryCopy(captured.instance.read())), before)).toBe(true);
    expect(session.retained()).toBe(1);
  });

  it("rejects ABI 1.0, 1.1, 2.1, and 3.0 before compile or instantiate", async () => {
    const gate = blockedLoader();
    const versions = [
      [1, 0],
      [1, 1],
      [2, 1],
      [3, 0],
    ] as const;
    const rejected = await Promise.all(
      versions.map(async ([major, minor]) => {
        try {
          await startSession(withAbiSection(stateModule(), major, minor), openRecording(), gate.loader);
          return null;
        } catch (error) {
          return error;
        }
      }),
    );
    expect(rejected.every((error) => error instanceof JbAbiError)).toBe(true);
    expect(gate.notes.read()).toEqual([]);
  });
});

describe("compiled counter store", () => {
  it("decodes the golden initial snapshot and keeps one snapshot across 2000 increments", async () => {
    const session = await startSession(readWasm("05-counter"), openRecording());
    const initial = session.snapshot();
    if (initial === null) {
      throw new Error("missing snapshot");
    }
    expect(initial.bytes[0]).toBe(0x01);
    expect(textOf(initial)).toBe('{"count":0,"step":1}');
    expect(readCounterState(initial.value)).toEqual({ count: 0, step: 1 });
    const steps = Array.from({ length: 2000 }, () => "increment");
    const finalCount = steps.reduce((count) => {
      const next = session.send("increment");
      if (!textOf(next).includes("count")) {
        throw new Error(`bad snapshot at ${count}: ${textOf(next)}`);
      }
      const read = readCounterState(next.value).count;
      if (read !== count + 1) {
        throw new Error(`count moved to ${read} text ${textOf(next)}`);
      }
      return read;
    }, 0);
    expect(finalCount).toBe(2000);
    expect(textOf(session.send("decrement"))).toBe('{"count":1999,"step":1}');
    expect(textOf(session.send("reset"))).toBe('{"count":0,"step":1}');
    expect(session.retained()).toBe(1);
    expect(session.snapshot()?.bytes.byteLength).toBe(initial.bytes.byteLength);
  });

  it("rejects a real counter envelope one byte over jb_event_buf_cap before writing guest memory", async () => {
    const captured = captureLoader();
    const session = await startSession(readWasm("05-counter"), openRecording(), captured.loader);
    const instance = captured.instance.read();
    if (instance === null) {
      throw new Error("missing instance");
    }
    const capFn = instance.exports.jb_event_buf_cap;
    const ptrFn = instance.exports.jb_event_buf_ptr;
    if (typeof capFn !== "function" || typeof ptrFn !== "function") {
      throw new Error("missing event buffer");
    }
    const cap = Number(capFn());
    const ptr = Number(ptrFn()) >>> 0;
    const before = memoryCopy(instance).slice(ptr, ptr + cap);
    expect(() => session.send("x".repeat(cap - 4))).toThrow(`event exceeds jb_event_buf_cap ${cap}`);
    const after = memoryCopy(captured.instance.read()).slice(ptr, ptr + cap);
    expect(sameBytes(before, after)).toBe(true);
    expect(encodeEvent("x".repeat(cap - 5)).byteLength).toBe(cap);
  });
});
