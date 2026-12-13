// Ground truth from dudenamedjune/junebug at ad042948 (host ABI 2.0). Every entry names the file it came from.
import raw from "../../data/ground-truth.json";
import type { DemoId } from "../catalog/spec";
import type { HostAbiFacts, PluginContractFacts } from "./abi-facts";
import { parseGroundTruth } from "./truth";

export { GROUND_TRUTH_COMMIT, DEMO_EXPECTED, VERIFIED_HOSTS } from "../shared/facts";

const truth = parseGroundTruth(raw);

export const groundTruth = truth;

// tools/codegen/src/host.rs:9-10
export const HOST_ABI = { major: truth.abi.major, minor: truth.abi.minor } as const;

// docs/abi/v1-freeze.md (the 2.0 contract), tools/codegen/rt/rt_more.c, tools/codegen/rt/state_emit.c, changes/JCP-0012.md.
export const HOST_ABI_FACTS: HostAbiFacts = truth.hostAbi;

// Draft 0.2, not on main. Source: ground-truth/plugins/plugin-contract-spec.md (a pinned copy of /workspace/junebug-plugins/plugin-contract-spec.md).
export const PLUGIN_CONTRACT: PluginContractFacts = truth.pluginContract;

type FlagValue = { readonly kind: "switch" } | { readonly kind: "path" } | { readonly kind: "one-of"; readonly values: readonly string[] };

export type CommandSpec = {
  readonly flags: Readonly<Record<string, FlagValue>>;
  readonly positionals: number;
  readonly required: readonly string[];
  readonly passthrough: boolean;
};

const SWITCH: FlagValue = { kind: "switch" };
const PATH: FlagValue = { kind: "path" };
const HELP = { "-h": SWITCH, "--help": SWITCH };

// tools/cli/src/main.rs usage() and run(): subcommands, their flags and values.
export const CLI_COMMANDS: Readonly<Record<string, CommandSpec>> = {
  check: { flags: { "--json": SWITCH, ...HELP }, positionals: 1, required: [], passthrough: false },
  fmt: { flags: { "--check": SWITCH, ...HELP }, positionals: 1, required: [], passthrough: false },
  build: {
    flags: {
      "--target": { kind: "one-of", values: ["native", "wasi", "browser"] },
      "-o": PATH,
      "--emit-host": { kind: "one-of", values: ["ts", "c", "py", "swift", "kt"] },
      "--host-out": PATH,
      ...HELP,
    },
    positionals: 1,
    required: ["--target"],
    passthrough: false,
  },
  pkg: { flags: {}, positionals: Number.POSITIVE_INFINITY, required: [], passthrough: true },
  lsp: { flags: {}, positionals: 0, required: [], passthrough: false },
};
export const CLI_GLOBAL_FLAGS: readonly string[] = ["-h", "--help", "-V", "--version"];
export const CLI_USAGE: string = truth.cliUsage;

// SPEC.md §11.5 code table.
export const DIAGNOSTIC_CODES: ReadonlyMap<string, string> = new Map(
  truth.diagnosticCodes.map((entry) => [entry.code, entry.area] as const),
);

export type Explainer = {
  readonly summary: string;
  readonly bad: string;
  readonly fixed: string;
  readonly source: string;
};

// Bad programs and messages come from conformance/, docs/reference/errors/ and tools/pkg/tests/golden/.
// "fixed" is empty where the repo attaches no fix (SPEC §11.5 "does not attach a span edit").
export const EXPLAINERS: Readonly<Record<string, Explainer>> = {
  JB2021: {
    summary: "a signing key has no text",
    bad: "Say the release key.",
    fixed: "",
    source: "conformance/negative/secret-print.jb",
  },
  JB4101: {
    summary: "this quoted text is a secret literal",
    bad: 'Say "sk-live-4eC39HqLyjWDarjtT1zdp7dc".',
    fixed: "",
    source: "conformance/negative/secret-literal.jb",
  },
  JB4001: {
    summary: "unknown capability `admin`.",
    bad: 'capabilities = ["admin"]\n\n[package]\nname = "app"\nversion = "0.1.0"',
    fixed: 'capabilities = ["stdout"]\n\n[package]\nname = "app"\nversion = "0.1.0"',
    source: "tools/pkg/tests/golden/errors/unknown-capability.toml",
  },
  JB4003: {
    summary: "install and build scripts are not allowed.",
    bad: '[package]\nname = "app"\nversion = "0.1.0"\nbuild = "build.rs"',
    fixed: '[package]\nname = "app"\nversion = "0.1.0"',
    source: "tools/pkg/tests/golden/errors/script.toml",
  },
};

export const DEMO_SOURCES: Readonly<Record<DemoId, string>> = {
  "01-hello": "examples/01-hello/main.jb",
  "06-words": "examples/06-words/main.jb",
  "05-counter": "examples/05-counter/main.jb",
  "pq-browser": "site/demos/pq-browser.jb",
};

// docs/adr/0001-targets.md: "iOS, Android, ... stay unclaimed until both programs have run there too."
export const UNVERIFIED_PLATFORMS: readonly string[] = ["iOS", "iPadOS", "Android", "macOS", "Windows", "watchOS"];

export type Unshipped = { readonly id: string; readonly pattern: RegExp; readonly source: string };

export const UNSHIPPED: readonly Unshipped[] = [
  // JCP-0012 retired std.ui and jb_paint. The host ABI is 2.0: typed State out through jb_state, Action in through jb_event.
  { id: "std.ui / jb_paint / PaintTree", pattern: /\bstd\.ui\b|\bjb_paint\b|\bPaintTree\b|\bui\.paint\b/i, source: "changes/JCP-0012.md" },
  // Plugin contract draft 0.2 is a draft. Nothing in it exists on main.
  {
    id: "plugin contract implemented",
    pattern: /\bplugins?\b(?:[^.\n]|\.\w){0,60}\b(?:ships?|shipped|shipping|implemented|is available|are available|is supported|are supported|runs? today)\b/i,
    source: "docs/abi/v1-freeze.md",
  },
  // Plugin draft 0.2 section 2.2: effect.* has no ABI 2.0 symbol, so a provider is rejected with PLUGIN_CAPABILITY_UNAVAILABLE.
  { id: "effect.* plugin capability", pattern: /\beffect\.(?:get|wait|save|load)\b/i, source: "docs/abi/v1-freeze.md" },
  // Plugin draft 0.2 section 5.3: mutating hooks are rejected. Only onState, onEvent, onTrap exist.
  { id: "mutating event hooks", pattern: /\b(?:beforeEvent|afterEvent)\b/, source: "docs/abi/v1-freeze.md" },
  // docs/adr/0002-post-quantum.md: "`jb-rt-crypto` does not build it."
  { id: "crypto.hybrid", pattern: /crypto\.hybrid/i, source: "docs/adr/0002-post-quantum.md" },
  // site/scripts/build-wasm.sh compiles ahead of time; the jb CLI is a native binary.
  {
    id: "in-browser jb compilation",
    pattern: /\b(?:compiles?|compiling|builds?|building)\b(?:[^.\n]|\.\w){0,60}\b(?:in|inside) the browser\b|\bjb (?:build|check)\b(?:[^.\n]|\.\w){0,40}\bin the browser\b/i,
    source: "site/scripts/build-wasm.sh",
  },
  // site/demos/pq-browser.jb: "They do not lower encapsulate."
  {
    id: "browser ML-KEM encapsulation",
    pattern: /\bencapsulat\w*\b(?:[^.\n]|\.\w){0,60}\bbrowser\b|\bbrowser\b(?:[^.\n]|\.\w){0,60}\bencapsulat\w*/i,
    source: "site/demos/pq-browser.jb",
  },
];

export const REPO_PATHS: ReadonlySet<string> = new Set(truth.repoPaths);
export const SPEC_SECTIONS: ReadonlySet<string> = new Set(truth.specSections);
export const HEADINGS: Readonly<Record<string, readonly string[]>> = truth.headings;
export const SENTENCE_HASHES: Readonly<Record<string, ReadonlySet<number>>> = Object.fromEntries(
  Object.entries(truth.sentenceHashes).map(([file, hashes]) => [file, new Set(hashes)]),
);
