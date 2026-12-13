// Parses docs-api/data/ground-truth.json. A bad file fails the cold start, never a request.
import type { HostAbiFacts, PluginContractFacts, VerifiedRun } from "./abi-facts";
import { DEMO_IDS, type DemoId } from "../catalog/spec";

export class GroundTruthError extends Error {
  readonly path: string;

  constructor(path: string, detail: string) {
    super(`${path}: ${detail}`);
    this.name = "GroundTruthError";
    this.path = path;
  }
}

export type GroundTruth = {
  readonly commit: string;
  readonly abi: { readonly major: number; readonly minor: number };
  readonly hostAbi: HostAbiFacts;
  readonly pluginContract: PluginContractFacts;
  readonly cliUsage: string;
  readonly diagnosticCodes: readonly { readonly code: string; readonly area: string }[];
  readonly demoExpected: Readonly<Record<DemoId, string>>;
  readonly specSections: readonly string[];
  readonly headings: Readonly<Record<string, readonly string[]>>;
  readonly repoPaths: readonly string[];
  readonly sentenceHashes: Readonly<Record<string, readonly number[]>>;
};

const TRAP_KEYS = ["preEntry", "oversize", "frame", "retainedState"] as const;

const isRecord = (value: unknown): value is Readonly<Record<string, unknown>> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

const join = (parent: string, key: string): string => (parent.length === 0 ? key : `${parent}.${key}`);

const needRecord = (value: unknown, path: string): Readonly<Record<string, unknown>> => {
  if (isRecord(value)) {
    return value;
  }
  throw new GroundTruthError(path, "expected an object");
};

const need = (record: Readonly<Record<string, unknown>>, key: string, path: string): unknown => {
  if (Object.prototype.hasOwnProperty.call(record, key)) {
    return record[key];
  }
  throw new GroundTruthError(join(path, key), "missing");
};

const needString = (value: unknown, path: string): string => {
  if (typeof value === "string") {
    return value;
  }
  throw new GroundTruthError(path, "expected a string");
};

const needBoolean = (value: unknown, path: string): boolean => {
  if (typeof value === "boolean") {
    return value;
  }
  throw new GroundTruthError(path, "expected a boolean");
};

const needStringList = (value: unknown, path: string): readonly string[] => {
  if (Array.isArray(value) && value.every((item) => typeof item === "string")) {
    return value;
  }
  throw new GroundTruthError(path, "expected a list of strings");
};

const needNumberList = (value: unknown, path: string): readonly number[] => {
  if (Array.isArray(value) && value.every((item) => typeof item === "number" && Number.isFinite(item))) {
    return value;
  }
  throw new GroundTruthError(path, "expected a list of finite numbers");
};

const needList = (value: unknown, path: string): readonly unknown[] => {
  if (Array.isArray(value)) {
    return value;
  }
  throw new GroundTruthError(path, "expected a list");
};

const needInt = (value: unknown, path: string): number => {
  if (typeof value === "number" && Number.isInteger(value) && value >= 0) {
    return value;
  }
  throw new GroundTruthError(path, "expected a non-negative integer");
};

const needCommit = (value: unknown, path: string): string => {
  const text = needString(value, path);
  if (/^[0-9a-f]{40}$/.test(text)) {
    return text;
  }
  throw new GroundTruthError(path, "expected 40 hex characters");
};

const needSha256 = (value: unknown, path: string): string => {
  const text = needString(value, path);
  if (/^[0-9a-f]{64}$/.test(text)) {
    return text;
  }
  throw new GroundTruthError(path, "expected 64 hex characters");
};

const needDemoMap = (value: unknown, path: string): Readonly<Record<DemoId, string>> => {
  const record = needRecord(value, path);
  const entries = DEMO_IDS.map((id) => [id, needString(need(record, id, path), join(path, id))] as const);
  return Object.fromEntries(entries) as Readonly<Record<DemoId, string>>;
};

const needDiagnostic = (value: unknown, path: string): GroundTruth["diagnosticCodes"][number] => {
  const record = needRecord(value, path);
  const code = needString(need(record, "code", path), join(path, "code"));
  if (!/^JB\d{4}$/.test(code)) {
    throw new GroundTruthError(join(path, "code"), "expected JB and four digits");
  }
  return { code, area: needString(need(record, "area", path), join(path, "area")) };
};

const needStringMatrix = (value: unknown, path: string): Readonly<Record<string, readonly string[]>> => {
  const record = needRecord(value, path);
  return Object.fromEntries(Object.entries(record).map(([key, item]) => [key, needStringList(item, join(path, key))]));
};

const needHashMatrix = (value: unknown, path: string): Readonly<Record<string, readonly number[]>> => {
  const record = needRecord(value, path);
  return Object.fromEntries(Object.entries(record).map(([key, item]) => [key, needNumberList(item, join(path, key))]));
};

const mapList = <T>(value: unknown, path: string, parse: (item: unknown, itemPath: string) => T): readonly T[] =>
  needList(value, path).map((item, index) => parse(item, `${path}[${index}]`));

const needRun = (value: unknown, path: string): VerifiedRun => {
  const record = needRecord(value, path);
  return {
    runner: needString(need(record, "runner", path), join(path, "runner")),
    result: needString(need(record, "result", path), join(path, "result")),
    executed: needBoolean(need(record, "executed", path), join(path, "executed")),
  };
};

const needTrap = (record: Readonly<Record<string, unknown>>, key: (typeof TRAP_KEYS)[number], path: string): { readonly message: string; readonly haltCode: number } => {
  const itemPath = join(path, key);
  const item = needRecord(need(record, key, path), itemPath);
  return {
    message: needString(need(item, "message", itemPath), join(itemPath, "message")),
    haltCode: needInt(need(item, "haltCode", itemPath), join(itemPath, "haltCode")),
  };
};

const needHostAbi = (value: unknown, path: string): HostAbiFacts => {
  const record = needRecord(value, path);
  const imports = needRecord(need(record, "imports", path), join(path, "imports"));
  const exportsRecord = needRecord(need(record, "exports", path), join(path, "exports"));
  const envelope = needRecord(need(record, "eventEnvelope", path), join(path, "eventEnvelope"));
  const traps = needRecord(need(record, "traps", path), join(path, "traps"));
  const stateModule = needRecord(need(record, "stateModule", path), join(path, "stateModule"));
  return {
    major: needInt(need(record, "major", path), join(path, "major")),
    minor: needInt(need(record, "minor", path), join(path, "minor")),
    accepts: needStringList(need(record, "accepts", path), join(path, "accepts")),
    rejects: needStringList(need(record, "rejects", path), join(path, "rejects")),
    imports: {
      module: needString(need(imports, "module", join(path, "imports")), join(join(path, "imports"), "module")),
      required: needStringList(need(imports, "required", join(path, "imports")), join(join(path, "imports"), "required")),
      optional: needStringList(need(imports, "optional", join(path, "imports")), join(join(path, "imports"), "optional")),
    },
    exports: {
      every: needStringList(need(exportsRecord, "every", join(path, "exports")), join(join(path, "exports"), "every")),
      stateModuleOnly: needStringList(need(exportsRecord, "stateModuleOnly", join(path, "exports")), join(join(path, "exports"), "stateModuleOnly")),
    },
    nonStoreModules: needStringList(need(record, "nonStoreModules", path), join(path, "nonStoreModules")),
    eventBufCapBytes: needInt(need(record, "eventBufCapBytes", path), join(path, "eventBufCapBytes")),
    retainedStateCapBytesPerSide: needInt(need(record, "retainedStateCapBytesPerSide", path), join(path, "retainedStateCapBytesPerSide")),
    floatBufferBytes: needInt(need(record, "floatBufferBytes", path), join(path, "floatBufferBytes")),
    stateFormatByte: needInt(need(record, "stateFormatByte", path), join(path, "stateFormatByte")),
    eventEnvelope: {
      versionByte: needInt(need(envelope, "versionByte", join(path, "eventEnvelope")), join(join(path, "eventEnvelope"), "versionByte")),
      lengthBytes: needInt(need(envelope, "lengthBytes", join(path, "eventEnvelope")), join(join(path, "eventEnvelope"), "lengthBytes")),
      endian: needString(need(envelope, "endian", join(path, "eventEnvelope")), join(join(path, "eventEnvelope"), "endian")),
      copy: needString(need(envelope, "copy", join(path, "eventEnvelope")), join(join(path, "eventEnvelope"), "copy")),
    },
    traps: {
      preEntry: needTrap(traps, "preEntry", join(path, "traps")),
      oversize: needTrap(traps, "oversize", join(path, "traps")),
      frame: needTrap(traps, "frame", join(path, "traps")),
      retainedState: needTrap(traps, "retainedState", join(path, "traps")),
    },
    stateModule: {
      hasMain: needBoolean(need(stateModule, "hasMain", join(path, "stateModule")), join(join(path, "stateModule"), "hasMain")),
      init: needString(need(stateModule, "init", join(path, "stateModule")), join(join(path, "stateModule"), "init")),
      update: needString(need(stateModule, "update", join(path, "stateModule")), join(join(path, "stateModule"), "update")),
    },
    languageVersion: needString(need(record, "languageVersion", path), join(path, "languageVersion")),
    jcp0012Status: needString(need(record, "jcp0012Status", path), join(path, "jcp0012Status")),
    soakMemoryBytes: needInt(need(record, "soakMemoryBytes", path), join(path, "soakMemoryBytes")),
    verifiedRuns: mapList(need(record, "verifiedRuns", path), join(path, "verifiedRuns"), needRun),
    retired: needStringList(need(record, "retired", path), join(path, "retired")),
  };
};

const needPlugin = (value: unknown, path: string): PluginContractFacts => {
  const record = needRecord(value, path);
  return {
    status: needString(need(record, "status", path), join(path, "status")),
    draft: needString(need(record, "draft", path), join(path, "draft")),
    onMain: needBoolean(need(record, "onMain", path), join(path, "onMain")),
    sha256: needSha256(need(record, "sha256", path), join(path, "sha256")),
    hosts: needStringList(need(record, "hosts", path), join(path, "hosts")),
    kinds: needStringList(need(record, "kinds", path), join(path, "kinds")),
    liveCapabilities: needStringList(need(record, "liveCapabilities", path), join(path, "liveCapabilities")),
    specifiedOnlyCapabilities: needStringList(need(record, "specifiedOnlyCapabilities", path), join(path, "specifiedOnlyCapabilities")),
    errorCodes: needStringList(need(record, "errorCodes", path), join(path, "errorCodes")),
    queueBoundPerOuterDispatch: needInt(need(record, "queueBoundPerOuterDispatch", path), join(path, "queueBoundPerOuterDispatch")),
    rejectedHooks: needStringList(need(record, "rejectedHooks", path), join(path, "rejectedHooks")),
    taps: needStringList(need(record, "taps", path), join(path, "taps")),
  };
};

export const parseGroundTruth = (input: unknown): GroundTruth => {
  const root = needRecord(input, "");
  const abiRecord = needRecord(need(root, "abi", ""), "abi");
  const abi = { major: needInt(need(abiRecord, "major", "abi"), "abi.major"), minor: needInt(need(abiRecord, "minor", "abi"), "abi.minor") };
  const hostAbi = needHostAbi(need(root, "hostAbi", ""), "hostAbi");
  if (hostAbi.major !== abi.major || hostAbi.minor !== abi.minor) {
    throw new GroundTruthError("hostAbi.major", "differs from abi");
  }
  return {
    commit: needCommit(need(root, "commit", ""), "commit"),
    abi,
    hostAbi,
    pluginContract: needPlugin(need(root, "pluginContract", ""), "pluginContract"),
    cliUsage: needString(need(root, "cliUsage", ""), "cliUsage"),
    diagnosticCodes: mapList(need(root, "diagnosticCodes", ""), "diagnosticCodes", needDiagnostic),
    demoExpected: needDemoMap(need(root, "demoExpected", ""), "demoExpected"),
    specSections: needStringList(need(root, "specSections", ""), "specSections"),
    headings: needStringMatrix(need(root, "headings", ""), "headings"),
    repoPaths: needStringList(need(root, "repoPaths", ""), "repoPaths"),
    sentenceHashes: needHashMatrix(need(root, "sentenceHashes", ""), "sentenceHashes"),
  };
};
