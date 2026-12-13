import type { JunebugExports, JunebugImports } from "../generated/junebug-host";
import { readModuleAbi } from "./abi";
import { cell, type Cell } from "./cell";
import { encodeEvent } from "./event";
import { openJournal, type Journal } from "./journal";
import { copyStateBytes, decodeStateJson } from "./state";

type DeclaredMajor = typeof import("../generated/junebug-host").JB_HOST_ABI_MAJOR;
type DeclaredMinor = typeof import("../generated/junebug-host").JB_HOST_ABI_MINOR;

export const JB_HOST_ABI_MAJOR = 2 satisfies DeclaredMajor;
export const JB_HOST_ABI_MINOR = 0 satisfies DeclaredMinor;

export const JB_HOST_TOKENS = [
  "--jb-host-accent",
  "--jb-host-corner",
  "--jb-host-on-accent",
  "--jb-host-on-surface",
  "--jb-host-outline",
  "--jb-host-role-body",
  "--jb-host-role-error-color",
  "--jb-host-role-title",
  "--jb-host-surface",
] as const;

export type JbHostToken = (typeof JB_HOST_TOKENS)[number];

export class JbAbiError extends Error {
  readonly code = "ABI_MISMATCH";
  readonly name = "JbAbiError";
  constructor(
    readonly major: number,
    readonly minor: number,
  ) {
    super(
      `junebug host ABI ${major}.${minor} is not supported by contract ${JB_HOST_ABI_MAJOR}.${JB_HOST_ABI_MINOR}`,
    );
  }
}

export type JbAbi = {
  readonly major: number;
  readonly minor: number;
};

export type JbSnapshot = {
  readonly bytes: Uint8Array;
  readonly value: unknown;
};

export type JbCapabilityBag = {
  readonly state: {
    readonly publish: (bytes: Uint8Array) => void;
  };
  readonly log: {
    readonly print: (text: string) => void;
    readonly panic: (text: string) => void;
  };
  readonly random: {
    readonly fill: (bytes: Uint8Array) => number;
  };
};

export type JbTranscript = {
  readonly stdout: string;
  readonly stderr: string;
  readonly states: number;
  readonly randomFills: number;
};

export type JbRecording = JbCapabilityBag & {
  readonly transcript: () => JbTranscript;
};

export type JbStatus = {
  readonly status: number;
};

export type WasmLoader = {
  readonly compile: (bytes: Uint8Array) => Promise<WebAssembly.Module>;
  readonly instantiate: (module: WebAssembly.Module, imports: WebAssembly.Imports) => WebAssembly.Instance;
};

const randomQuota = 65536;

const arrayBufferBytes = (bytes: Uint8Array): Uint8Array<ArrayBuffer> =>
  new Uint8Array(bytes.buffer as ArrayBuffer, bytes.byteOffset, bytes.byteLength);

const moduleBytes = (bytes: Uint8Array): ArrayBuffer => Uint8Array.from(bytes).buffer as ArrayBuffer;

export const fillRandom = (bytes: Uint8Array): number => {
  if (bytes.length === 0) {
    return 0;
  }
  const view = arrayBufferBytes(bytes);
  const size = Math.min(view.length, randomQuota);
  crypto.getRandomValues(view.subarray(0, size));
  if (view.length <= randomQuota) {
    return 0;
  }
  return fillRandom(view.subarray(randomQuota));
};

export const openRecording = (): JbRecording => {
  const stdout = openJournal();
  const stderr = openJournal();
  const stateCount = cell(0);
  const randomCount = cell(0);
  return {
    state: {
      publish: () => {
        stateCount.put(stateCount.read() + 1);
      },
    },
    log: {
      print: (text) => {
        stdout.note(text);
      },
      panic: (text) => {
        stderr.note(text);
      },
    },
    random: {
      fill: (bytes) => {
        randomCount.put(randomCount.read() + 1);
        return fillRandom(bytes);
      },
    },
    transcript: () => ({
      stdout: stdout.read().join(""),
      stderr: stderr.read().join(""),
      states: stateCount.read(),
      randomFills: randomCount.read(),
    }),
  };
};

const requiredImport = <T>(value: T | undefined, name: string): T => {
  if (value === undefined) {
    throw new Error(`missing ${name}`);
  }
  return value;
};

const wasmImports = (imports: JunebugImports): WebAssembly.Imports => ({
  jb: {
    jb_print: imports.jb.jb_print,
    jb_panic: imports.jb.jb_panic,
    jb_state: requiredImport(imports.jb.jb_state, "jb_state"),
    jb_random: requiredImport(imports.jb.jb_random, "jb_random"),
  },
});

// Compile only after readModuleAbi accepts the bytes. Streaming compile would start before that handshake.
export const browserLoader: WasmLoader = {
  compile: (bytes) => WebAssembly.compile(moduleBytes(bytes)),
  instantiate: (module, imports) => new WebAssembly.Instance(module, imports),
};

export const jb_host_abi_check = (major: number, minor: number): void => {
  if (major === JB_HOST_ABI_MAJOR && minor === JB_HOST_ABI_MINOR) {
    return;
  }
  throw new JbAbiError(major, minor);
};

const textDecoder = new TextDecoder("utf-8");

const decodeGuest = (bytes: Uint8Array, ptr: number, len: number): string => {
  const start = ptr >>> 0;
  const size = len <= 0 ? 0 : len >>> 0;
  return textDecoder.decode(bytes.subarray(start, start + size));
};

const guestBytes = (guest: WebAssembly.Instance | null): Uint8Array => {
  if (guest === null) {
    return new Uint8Array();
  }
  const memory = guest.exports.memory;
  if (!(memory instanceof WebAssembly.Memory)) {
    return new Uint8Array();
  }
  return new Uint8Array(memory.buffer);
};

const importsFor = (bag: JbCapabilityBag, bytes: () => Uint8Array): JunebugImports => ({
  jb: {
    jb_print: (ptr, len) => {
      bag.log.print(decodeGuest(bytes(), ptr, len));
    },
    jb_panic: (ptr, len) => {
      bag.log.panic(decodeGuest(bytes(), ptr, len));
    },
    jb_state: (ptr, len) => {
      bag.state.publish(copyStateBytes(bytes(), ptr, len));
    },
    jb_random: (ptr, len) => {
      const size = len <= 0 ? 0 : len >>> 0;
      if (size === 0) {
        return 0;
      }
      const start = ptr >>> 0;
      return bag.random.fill(bytes().subarray(start, start + size)) | 0;
    },
  },
});

const asGuest = (instance: WebAssembly.Instance): JunebugExports => {
  const exports = instance.exports as unknown as JunebugExports;
  if (typeof exports.jb_entry !== "function") {
    throw new Error("wasm module does not export jb_entry");
  }
  if (!(exports.memory instanceof WebAssembly.Memory)) {
    throw new Error("wasm module does not export memory");
  }
  return exports;
};

const haltCode = (guest: JunebugExports): number => {
  if (!guest.jb_halt_code_get) {
    return 0;
  }
  return guest.jb_halt_code_get() | 0;
};

const statusAfterTrap = (panicked: boolean, code: number): number => {
  if (panicked) {
    return 70;
  }
  if (code === 70) {
    return 70;
  }
  return 71;
};

const noteTrap = (bag: JbCapabilityBag, panicked: boolean, err: unknown): void => {
  if (panicked) {
    return;
  }
  bag.log.panic(`${String(err)}\n`);
};

const readStatus = (guest: JunebugExports, bag: JbCapabilityBag, panicked: () => boolean): number => {
  try {
    return guest.jb_entry() | 0;
  } catch (err) {
    const code = haltCode(guest);
    const already = panicked();
    noteTrap(bag, already, err);
    return statusAfterTrap(already, code);
  }
};

const noteFailure = (guest: JunebugExports, bag: JbCapabilityBag, status: number): void => {
  if (status !== 1) {
    return;
  }
  if (!guest.jb_fail_len || !guest.jb_fail_ptr) {
    return;
  }
  const length = guest.jb_fail_len() | 0;
  if (length <= 0) {
    return;
  }
  bag.log.panic(decodeGuest(new Uint8Array(guest.memory.buffer), guest.jb_fail_ptr() | 0, length));
};

const withPanicNote = (bag: JbCapabilityBag, notes: Journal): JbCapabilityBag => ({
  state: bag.state,
  random: bag.random,
  log: {
    print: bag.log.print,
    panic: (text) => {
      notes.note(text);
      bag.log.panic(text);
    },
  },
});

const acceptedAbi = (bytes: Uint8Array): JbAbi => {
  const abi = readModuleAbi(bytes);
  if (abi === null) {
    throw new JbAbiError(0, 0);
  }
  jb_host_abi_check(abi.major, abi.minor);
  return abi;
};

const bootModule = async (
  bytes: Uint8Array,
  bag: JbCapabilityBag,
  loader: WasmLoader,
): Promise<{ readonly status: number; readonly guest: JunebugExports }> => {
  const panicNotes = openJournal();
  const wrapped = withPanicNote(bag, panicNotes);
  const guest = cell<WebAssembly.Instance | null>(null);
  const imports = wasmImports(importsFor(wrapped, () => guestBytes(guest.read())));
  const module = await loader.compile(bytes);
  const instance = loader.instantiate(module, imports);
  guest.put(instance);
  const exports = asGuest(instance);
  const status = readStatus(exports, wrapped, () => panicNotes.read().length > 0);
  noteFailure(exports, wrapped, status);
  return { status, guest: exports };
};

export const runModule = async (
  bytes: Uint8Array,
  bag: JbCapabilityBag,
  loader: WasmLoader = browserLoader,
): Promise<JbStatus> => {
  acceptedAbi(bytes);
  const booted = await bootModule(bytes, bag, loader);
  return { status: booted.status };
};

const withSnapshot = (bag: JbCapabilityBag, snapshot: Cell<JbSnapshot | null>): JbCapabilityBag => ({
  log: bag.log,
  random: bag.random,
  state: {
    publish: (copied) => {
      snapshot.put({ bytes: copied, value: decodeStateJson(copied) });
      bag.state.publish(copied);
    },
  },
});

const writeEnvelope = (memory: WebAssembly.Memory, ptr: number, bytes: Uint8Array): void => {
  const view = new Uint8Array(memory.buffer);
  if (ptr > view.length || bytes.byteLength > view.length - ptr) {
    throw new Error("event buffer is outside guest memory");
  }
  view.set(bytes, ptr);
};

const eventExports = (
  guest: JunebugExports,
): {
  readonly ptr: () => number;
  readonly cap: () => number;
  readonly send: (ptr: number, len: number) => void;
} => {
  const ptr = guest.jb_event_buf_ptr;
  const cap = guest.jb_event_buf_cap;
  const send = guest.jb_event;
  if (ptr === undefined || cap === undefined || send === undefined) {
    throw new Error("module does not export an event buffer");
  }
  return { ptr, cap, send };
};

export type JbSession = {
  readonly status: number;
  readonly snapshot: () => JbSnapshot | null;
  readonly retained: () => number;
  readonly send: (action: string) => JbSnapshot;
};

const retainedCount = (snapshot: Cell<JbSnapshot | null>): number => {
  if (snapshot.read() === null) {
    return 0;
  }
  return 1;
};

export const startSession = async (
  bytes: Uint8Array,
  bag: JbCapabilityBag,
  loader: WasmLoader = browserLoader,
): Promise<JbSession> => {
  acceptedAbi(bytes);
  const snapshot = cell<JbSnapshot | null>(null);
  const booted = await bootModule(bytes, withSnapshot(bag, snapshot), loader);
  const events = eventExports(booted.guest);
  const send = (action: string): JbSnapshot => {
    const encoded = encodeEvent(action);
    const cap = events.cap() | 0;
    if (encoded.byteLength > cap) {
      throw new Error(`event exceeds jb_event_buf_cap ${cap}`);
    }
    const ptr = events.ptr() >>> 0;
    writeEnvelope(booted.guest.memory, ptr, encoded);
    events.send(ptr, encoded.byteLength);
    const latest = snapshot.read();
    if (latest === null) {
      throw new Error("event did not publish state");
    }
    return latest;
  };
  return { status: booted.status, snapshot: snapshot.read, retained: () => retainedCount(snapshot), send };
};
