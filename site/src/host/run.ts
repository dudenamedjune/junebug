import { moduleAbiMajor } from "./abi";
import { cell } from "./cell";
import {
  type DemoId,
  type DemoResult,
  type JunebugHost,
  jb_host_abi_check,
} from "./types";

const wasmBuffer = (bytes: Uint8Array): ArrayBuffer => {
  const sliced = bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
  if (sliced instanceof ArrayBuffer) {
    return sliced;
  }
  return new ArrayBuffer(0);
};

const textOf = (bytes: Uint8Array, ptr: number, len: number): string => {
  const count = len < 0 ? 0 : len >>> 0;
  const start = ptr >>> 0;
  return new TextDecoder().decode(bytes.subarray(start, start + count));
};

const linesOf = (text: string): readonly string[] => {
  const parts = text.split("\n");
  const last = parts[parts.length - 1];
  if (last !== "") {
    return parts;
  }
  return parts.slice(0, -1);
};

const memoryBytes = (instance: WebAssembly.Instance): Uint8Array => {
  const memory = instance.exports.memory;
  if (!(memory instanceof WebAssembly.Memory)) {
    return new Uint8Array();
  }
  return new Uint8Array(memory.buffer);
};

const copySlice = (bytes: Uint8Array, ptr: number, len: number): Uint8Array => {
  const count = len < 0 ? 0 : len >>> 0;
  const start = ptr >>> 0;
  return bytes.slice(start, start + count);
};

const fillStarts = (length: number, step: number, at = 0): readonly number[] => {
  if (at >= length) {
    return [];
  }
  return [at, ...fillStarts(length, step, at + step)];
};

const fillRandom = (bytes: Uint8Array): number => {
  fillStarts(bytes.length, 65536).forEach((start) => {
    crypto.getRandomValues(bytes.subarray(start, Math.min(bytes.length, start + 65536)));
  });
  return 0;
};

const exportNumber = (instance: WebAssembly.Instance, name: string): number | null => {
  const value = instance.exports[name];
  if (typeof value !== "function") {
    return null;
  }
  return value() | 0;
};

const failureText = (instance: WebAssembly.Instance): string => {
  const length = exportNumber(instance, "jb_fail_len");
  const pointer = exportNumber(instance, "jb_fail_ptr");
  if (length === null || pointer === null || length <= 0) {
    return "";
  }
  return textOf(memoryBytes(instance), pointer, length);
};

const missingModule = (moduleId: DemoId): DemoResult => ({
  kind: "unavailable",
  title: "The module is not on this site.",
  detail: `/wasm/${moduleId}.wasm`,
  hint: "This site runs host ABI 1.0. It does not invent output when the module is missing.",
});

const abiMismatch = (hostMajor: number, moduleMajor: number): DemoResult => ({
  kind: "error",
  title: "The module did not start.",
  detail: `ABI major mismatch: host ${hostMajor}, module ${moduleMajor}`,
  hint: "This site runs host ABI 1.0. Reload to fetch the current build.",
});

const halted = (status: number, stderr: string): DemoResult => ({
  kind: "error",
  title: "The module did not start.",
  detail: stderr.trim() === "" ? `halt ${status}` : stderr.trim(),
  hint: "This site runs host ABI 1.0. Reload to fetch the current build.",
});

type EntryOutcome = { readonly status: number; readonly stderr: string };

const callEntry = (
  instance: WebAssembly.Instance,
  panicked: boolean,
  stderr: string,
): EntryOutcome => {
  const entry = instance.exports.jb_entry;
  if (typeof entry !== "function") {
    return { status: 71, stderr };
  }
  try {
    return { status: entry() | 0, stderr };
  } catch (error) {
    const halt = exportNumber(instance, "jb_halt_code_get") ?? 0;
    const status = panicked || halt === 70 ? 70 : 71;
    if (panicked || stderr.length > 0) {
      return { status, stderr };
    }
    return { status, stderr: `${String(error)}\n` };
  }
};

const resultFromStatus = (
  status: number,
  stdout: string,
  stderr: string,
  paints: readonly Uint8Array[],
  instance: WebAssembly.Instance,
): DemoResult => {
  if (status === 0) {
    return { kind: "success", entry: 0, lines: linesOf(stdout), paints };
  }
  if (status === 1) {
    const detail = failureText(instance);
    return halted(status, detail === "" ? stderr : detail);
  }
  return halted(status, stderr);
};

const instantiateAndRun = (bytes: Uint8Array): DemoResult => {
  const stdout = cell("");
  const stderr = cell("");
  const paints = cell<readonly Uint8Array[]>([]);
  const panicked = cell(false);
  const instanceSlot = cell<WebAssembly.Instance | null>(null);
  const view = (): Uint8Array => {
    const instance = instanceSlot.read();
    if (instance === null) {
      return new Uint8Array();
    }
    return memoryBytes(instance);
  };
  const imports = {
    jb: {
      jb_print: (ptr: number, len: number) => {
        stdout.put(stdout.read() + textOf(view(), ptr, len));
      },
      jb_panic: (ptr: number, len: number) => {
        panicked.put(true);
        stderr.put(stderr.read() + textOf(view(), ptr, len));
      },
      jb_paint: (ptr: number, len: number) => {
        paints.put([...paints.read(), copySlice(view(), ptr, len)]);
      },
      jb_random: (ptr: number, len: number) => {
        const count = len < 0 ? 0 : len >>> 0;
        if (count === 0) {
          return 0;
        }
        const start = ptr >>> 0;
        return fillRandom(view().subarray(start, start + count));
      },
    },
  };
  const module = new WebAssembly.Module(wasmBuffer(bytes));
  const instance = new WebAssembly.Instance(module, imports);
  instanceSlot.put(instance);
  const outcome = callEntry(instance, panicked.read(), stderr.read());
  return resultFromStatus(outcome.status, stdout.read(), outcome.stderr, paints.read(), instance);
};

const runBytes = (host: JunebugHost, bytes: Uint8Array): DemoResult => {
  jb_host_abi_check(host.abiMajor, host.abiMinor);
  const major = moduleAbiMajor(bytes);
  if (major !== host.abiMajor) {
    return abiMismatch(host.abiMajor, major);
  }
  try {
    return instantiateAndRun(bytes);
  } catch (error) {
    return halted(71, String(error));
  }
};

export const runJunebugDemo = (
  host: JunebugHost,
  moduleId: DemoId,
  bytes: Uint8Array | null,
): DemoResult => {
  if (bytes === null || bytes.byteLength === 0) {
    return missingModule(moduleId);
  }
  return runBytes(host, bytes);
};
