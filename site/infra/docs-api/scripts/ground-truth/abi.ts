import type { HostAbiFacts, VerifiedRun } from "../../src/grounding/abi-facts";

type Read = (path: string) => string;

const must = (ok: boolean, what: string): void => {
  if (!ok) {
    throw new Error("ground-truth extraction: " + what);
  }
};

const num = (text: string, pattern: RegExp, what: string): number => {
  const hit = pattern.exec(text)?.[1];
  must(hit !== undefined, what + " not found");
  return Number(hit);
};

// Same rule as host.rs emits: reject when major differs or minor is newer.
const accepts = (major: number, minor: number, contract: { major: number; minor: number }): boolean =>
  major === contract.major && minor <= contract.minor;

const PROBES = ["1.0", "1.1", "2.0", "2.1", "3.0"] as const;

const verifiedRuns = (freeze: string): readonly VerifiedRun[] => {
  const start = freeze.indexOf("## Verified platforms");
  must(start >= 0, "Verified platforms table");
  return freeze
    .slice(start)
    .split("\n")
    .filter((line) => line.startsWith("| ") && !line.startsWith("| Runner") && !line.startsWith("|---"))
    .map((line) => {
      const [runner = "", result = ""] = line.split("|").slice(1, 3).map((cell) => cell.trim());
      return { runner, result, executed: !/\bnot (?:run|executed)\b/i.test(result) };
    });
};

export const extractHostAbi = (read: Read): HostAbiFacts => {
  const hostRs = read("tools/codegen/src/host.rs");
  const dts = read("site/src/generated/junebug-host.d.ts");
  const rtMore = read("tools/codegen/rt/rt_more.c");
  const emit = read("tools/codegen/rt/state_emit.c");
  const freeze = read("docs/abi/v1-freeze.md");
  const jcp = read("changes/JCP-0012.md");
  const spec = read("SPEC.md");

  const contract = {
    major: num(hostRs, /HOST_ABI_MAJOR: u32 = (\d+)/, "HOST_ABI_MAJOR"),
    minor: num(hostRs, /HOST_ABI_MINOR: u32 = (\d+)/, "HOST_ABI_MINOR"),
  };
  must(hostRs.includes("major != JB_HOST_ABI_MAJOR || minor > JB_HOST_ABI_MINOR"), "host.rs check rule changed");
  must(dts.includes(`export const JB_HOST_ABI_MAJOR: ${contract.major};`), "d.ts major differs from host.rs");
  must(dts.includes(`export const JB_HOST_ABI_MINOR: ${contract.minor};`), "d.ts minor differs from host.rs");

  const eventBufCapBytes = num(rtMore, /#define JB_EVENT_MAX (\d+)/, "JB_EVENT_MAX");
  const retainedStateCapBytesPerSide = num(rtMore, /#define JB_STATE_CAP (\d+)/, "JB_STATE_CAP");
  const floatBufferBytes = num(emit, /emit_float\(JbBuf \*b, uint64_t bits\) \{\s*char num\[(\d+)\]/, "emit_float buffer");
  must(/__attribute__\(\(noinline\)\) void emit_float/.test(emit), "emit_float is not noinline");
  must(freeze.includes("`jb_event_buf_cap` is " + eventBufCapBytes), "freeze doc event cap differs from rt_more.c");
  must(freeze.includes(`(${retainedStateCapBytesPerSide} bytes)`), "freeze doc state cap differs from rt_more.c");

  const traps = (message: string): void => must(rtMore.includes(`bad("${message}")`), `trap "${message}" missing from rt_more.c`);
  ["event before entry", "event too long", "event layout", "store state"].forEach(traps);
  must(/memmove\(jb_ev_buf, bytes/.test(rtMore), "jb_event no longer uses memmove");
  must(freeze.includes("[0x01, u32 little-endian N, N UTF-8 bytes]"), "freeze doc event envelope changed");
  must(freeze.includes("Byte 0 is format version `0x01`"), "freeze doc jb_state format byte changed");

  const imports = { required: ["jb_print", "jb_panic"], optional: ["jb_state", "jb_random"] } as const;
  [...imports.required, ...imports.optional].forEach((name) => must(dts.includes(name), `${name} missing from d.ts`));
  const stateModuleOnly = ["jb_event", "jb_event_buf_ptr", "jb_event_buf_cap"];
  stateModuleOnly.forEach((name) => must(dts.includes(name), `${name} missing from d.ts`));
  must(!/jb_paint/.test(dts), "d.ts still declares jb_paint");

  const languageVersion = /\*\*(\d+\.\d+\.\d+) folds/.exec(spec)?.[1];
  must(languageVersion !== undefined, "SPEC status version");
  const jcpStatus = /status: \*\*(\w+)/.exec(jcp)?.[1];
  must(jcpStatus !== undefined, "JCP-0012 status");
  must(freeze.includes("An event before `jb_entry` traps with `event before entry`"), "freeze doc pre-entry trap changed");

  const runs = verifiedRuns(freeze);
  const node = runs.find((run) => run.runner === "Node");
  const soak = num(node?.result ?? "", /memory at (\d+) bytes/, "Node soak memory");

  return {
    major: contract.major,
    minor: contract.minor,
    accepts: PROBES.filter((p) => accepts(Number(p.split(".")[0]), Number(p.split(".")[1]), contract)),
    rejects: PROBES.filter((p) => !accepts(Number(p.split(".")[0]), Number(p.split(".")[1]), contract)),
    imports: { module: "jb", required: imports.required, optional: imports.optional },
    exports: { every: ["memory", "jb_entry", "jb_fail_ptr", "jb_fail_len", "jb_halt_code_get"], stateModuleOnly },
    nonStoreModules: ["01-hello", "06-words", "pq"],
    eventBufCapBytes,
    retainedStateCapBytesPerSide,
    floatBufferBytes,
    stateFormatByte: 1,
    eventEnvelope: { versionByte: 1, lengthBytes: 4, endian: "little", copy: "memmove" },
    traps: {
      preEntry: { message: "event before entry", haltCode: 71 },
      oversize: { message: "event too long", haltCode: 71 },
      frame: { message: "event layout", haltCode: 71 },
      retainedState: { message: "store state", haltCode: 71 },
    },
    stateModule: { hasMain: false, init: "init() gives S", update: "update(state: S, action: A) gives S" },
    languageVersion: languageVersion ?? "",
    jcp0012Status: jcpStatus ?? "",
    soakMemoryBytes: soak,
    verifiedRuns: runs,
    retired: ["std.ui", "jb_paint", "ui.paint", "PaintTree", "Role", "Axis", "Node", "jbScreenInit", "jbScreenOn", "view"],
  };
};
