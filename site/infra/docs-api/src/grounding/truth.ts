// Parses docs-api/data/ground-truth.json. A bad file fails the cold start, never a request.
import { DEMO_IDS, HOST_LANGS, type DemoId, type HostLang } from "../catalog/spec";

export class GroundTruthError extends Error {
  readonly path: string;

  constructor(path: string, detail: string) {
    super(`${path}: ${detail}`);
    this.name = "GroundTruthError";
    this.path = path;
  }
}

export type FlagValueJson =
  | { readonly kind: "switch" }
  | { readonly kind: "path" }
  | { readonly kind: "one-of"; readonly values: readonly string[] };

export type CommandSpecJson = {
  readonly flags: Readonly<Record<string, FlagValueJson>>;
  readonly positionals: number | "unbounded";
  readonly required: readonly string[];
  readonly passthrough: boolean;
};

export type ExplainerJson = {
  readonly summary: string;
  readonly bad: string;
  readonly fixed: string;
  readonly source: string;
};

export type GroundTruth = {
  readonly schemaVersion: 2;
  readonly commit: string;
  readonly abi: { readonly major: number; readonly minor: number };
  readonly cli: {
    readonly usage: string;
    readonly globalFlags: readonly string[];
    readonly commands: Readonly<Record<string, CommandSpecJson>>;
  };
  readonly diagnosticCodes: readonly { readonly code: string; readonly area: string }[];
  readonly explainers: Readonly<Record<string, ExplainerJson>>;
  readonly demoExpected: Readonly<Record<DemoId, string>>;
  readonly demoSources: Readonly<Record<DemoId, string>>;
  readonly verifiedHosts: readonly { readonly lang: HostLang; readonly platform: string; readonly proof: string }[];
  readonly unverifiedPlatforms: readonly string[];
  readonly unshipped: readonly { readonly id: string; readonly pattern: string; readonly flags: string; readonly source: string }[];
  readonly repoPaths: readonly string[];
  readonly specSections: readonly string[];
  readonly headings: Readonly<Record<string, readonly string[]>>;
  readonly sentenceHashes: Readonly<Record<string, readonly number[]>>;
};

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

const needPositionals = (value: unknown, path: string): number | "unbounded" => {
  if (value === "unbounded") {
    return value;
  }
  if (typeof value === "number" && Number.isInteger(value) && value >= 0) {
    return value;
  }
  throw new GroundTruthError(path, 'expected a non-negative integer or "unbounded"');
};

const needFlag = (value: unknown, path: string): FlagValueJson => {
  const record = needRecord(value, path);
  const kind = needString(need(record, "kind", path), join(path, "kind"));
  if (kind === "switch" || kind === "path") {
    return { kind };
  }
  if (kind === "one-of") {
    return { kind, values: needStringList(need(record, "values", path), join(path, "values")) };
  }
  throw new GroundTruthError(join(path, "kind"), "expected switch, path, or one-of");
};

const needCommand = (value: unknown, path: string): CommandSpecJson => {
  const record = needRecord(value, path);
  const flags = needRecord(need(record, "flags", path), join(path, "flags"));
  return {
    flags: Object.fromEntries(Object.entries(flags).map(([name, flag]) => [name, needFlag(flag, join(join(path, "flags"), name))])),
    positionals: needPositionals(need(record, "positionals", path), join(path, "positionals")),
    required: needStringList(need(record, "required", path), join(path, "required")),
    passthrough: needBoolean(need(record, "passthrough", path), join(path, "passthrough")),
  };
};

const needCommands = (value: unknown, path: string): Readonly<Record<string, CommandSpecJson>> => {
  const record = needRecord(value, path);
  return Object.fromEntries(Object.entries(record).map(([name, spec]) => [name, needCommand(spec, join(path, name))]));
};

const needExplainer = (value: unknown, path: string): ExplainerJson => {
  const record = needRecord(value, path);
  return {
    summary: needString(need(record, "summary", path), join(path, "summary")),
    bad: needString(need(record, "bad", path), join(path, "bad")),
    fixed: needString(need(record, "fixed", path), join(path, "fixed")),
    source: needString(need(record, "source", path), join(path, "source")),
  };
};

const needDemoMap = (value: unknown, path: string): Readonly<Record<DemoId, string>> => {
  const record = needRecord(value, path);
  const entries = DEMO_IDS.map((id) => [id, needString(need(record, id, path), join(path, id))] as const);
  return Object.fromEntries(entries) as Readonly<Record<DemoId, string>>;
};

const needLang = (value: unknown, path: string): HostLang => {
  const text = needString(value, path);
  const langs: readonly string[] = HOST_LANGS;
  if (langs.includes(text)) {
    return text as HostLang;
  }
  throw new GroundTruthError(path, "expected a host language");
};

const needHost = (value: unknown, path: string): GroundTruth["verifiedHosts"][number] => {
  const record = needRecord(value, path);
  return {
    lang: needLang(need(record, "lang", path), join(path, "lang")),
    platform: needString(need(record, "platform", path), join(path, "platform")),
    proof: needString(need(record, "proof", path), join(path, "proof")),
  };
};

const compilePattern = (pattern: string, flags: string, path: string): void => {
  try {
    new RegExp(pattern, flags);
  } catch (error) {
    const detail = error instanceof Error ? error.message : "invalid pattern";
    throw new GroundTruthError(path, detail);
  }
};

const needUnshipped = (value: unknown, path: string): GroundTruth["unshipped"][number] => {
  const record = needRecord(value, path);
  const pattern = needString(need(record, "pattern", path), join(path, "pattern"));
  const flags = needString(need(record, "flags", path), join(path, "flags"));
  compilePattern(pattern, flags, join(path, "pattern"));
  return {
    id: needString(need(record, "id", path), join(path, "id")),
    pattern,
    flags,
    source: needString(need(record, "source", path), join(path, "source")),
  };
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

export const parseGroundTruth = (input: unknown): GroundTruth => {
  const root = needRecord(input, "");
  const version = need(root, "schemaVersion", "");
  if (version !== 2) {
    throw new GroundTruthError("schemaVersion", "expected 2");
  }
  const abi = needRecord(need(root, "abi", ""), "abi");
  const cli = needRecord(need(root, "cli", ""), "cli");
  return {
    schemaVersion: 2,
    commit: needCommit(need(root, "commit", ""), "commit"),
    abi: { major: needInt(need(abi, "major", "abi"), "abi.major"), minor: needInt(need(abi, "minor", "abi"), "abi.minor") },
    cli: {
      usage: needString(need(cli, "usage", "cli"), "cli.usage"),
      globalFlags: needStringList(need(cli, "globalFlags", "cli"), "cli.globalFlags"),
      commands: needCommands(need(cli, "commands", "cli"), "cli.commands"),
    },
    diagnosticCodes: mapList(need(root, "diagnosticCodes", ""), "diagnosticCodes", needDiagnostic),
    explainers: Object.fromEntries(
      Object.entries(needRecord(need(root, "explainers", ""), "explainers")).map(([key, item]) => [key, needExplainer(item, join("explainers", key))]),
    ),
    demoExpected: needDemoMap(need(root, "demoExpected", ""), "demoExpected"),
    demoSources: needDemoMap(need(root, "demoSources", ""), "demoSources"),
    verifiedHosts: mapList(need(root, "verifiedHosts", ""), "verifiedHosts", needHost),
    unverifiedPlatforms: needStringList(need(root, "unverifiedPlatforms", ""), "unverifiedPlatforms"),
    unshipped: mapList(need(root, "unshipped", ""), "unshipped", needUnshipped),
    repoPaths: needStringList(need(root, "repoPaths", ""), "repoPaths"),
    specSections: needStringList(need(root, "specSections", ""), "specSections"),
    headings: needStringMatrix(need(root, "headings", ""), "headings"),
    sentenceHashes: needHashMatrix(need(root, "sentenceHashes", ""), "sentenceHashes"),
  };
};
