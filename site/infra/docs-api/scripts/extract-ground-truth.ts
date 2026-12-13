// Seeds docs-api/data/ground-truth.json from the repo checkout.
// The commit is origin/main, not HEAD: the file is committed, so HEAD cannot name itself and stay reproducible.
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fnv1a, quotableUnits } from "../src/grounding/hash";

const repoRoot = execFileSync("git", ["rev-parse", "--show-toplevel"], { encoding: "utf8" }).trim();
const commit = execFileSync("git", ["rev-parse", "origin/main"], { encoding: "utf8" }).trim();

const read = (relative: string): string => readFileSync(path.join(repoRoot, relative), "utf8");

const QUOTABLE = [
  "SPEC.md",
  "docs/adr/0001-targets.md",
  "docs/adr/0002-post-quantum.md",
  "site/src/generated/junebug-host.d.ts",
  "site/demos/pq-browser.jb",
  "tools/pkg/src/manifest.rs",
  "tools/cli/src/main.rs",
  "docs/reference/errors/JB2021.md",
  "docs/reference/errors/JB4001.md",
  "docs/reference/errors/JB4003.md",
  "docs/reference/errors/JB4101.md",
] as const;

const SWITCH = { kind: "switch" } as const;
const PATH_FLAG = { kind: "path" } as const;
const HELP = { "-h": SWITCH, "--help": SWITCH };

const commands = {
  check: { flags: { "--json": SWITCH, ...HELP }, positionals: 1, required: [] as readonly string[], passthrough: false },
  fmt: { flags: { "--check": SWITCH, ...HELP }, positionals: 1, required: [] as readonly string[], passthrough: false },
  build: {
    flags: {
      "--target": { kind: "one-of", values: ["native", "wasi", "browser"] },
      "-o": PATH_FLAG,
      "--emit-host": { kind: "one-of", values: ["ts", "c", "py", "swift", "kt"] },
      "--host-out": PATH_FLAG,
      ...HELP,
    },
    positionals: 1,
    required: ["--target"],
    passthrough: false,
  },
  pkg: { flags: {}, positionals: "unbounded", required: [] as readonly string[], passthrough: true },
  lsp: { flags: {}, positionals: 0, required: [] as readonly string[], passthrough: false },
};

const explainers = {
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

const demoSources = {
  "01-hello": "examples/01-hello/main.jb",
  "06-words": "examples/06-words/main.jb",
  "05-counter": "examples/05-counter/main.jb",
  "pq-browser": "site/demos/pq-browser.jb",
};

const verifiedHosts = [
  { lang: "ts", platform: "headless Chromium", proof: "hosts/web/verify.mjs" },
  { lang: "py", platform: "Linux native", proof: "hosts/python/verify.py" },
  { lang: "c", platform: "Linux native", proof: "hosts/c/verify.sh" },
];

const unverifiedPlatforms = ["iOS", "iPadOS", "Android", "macOS", "Windows", "watchOS"];

const unshipped = [
  { id: "crypto.hybrid", pattern: /crypto\.hybrid/i.source, flags: "i", source: "docs/adr/0002-post-quantum.md" },
  {
    id: "in-browser jb compilation",
    pattern: /\b(?:compiles?|compiling|builds?|building)\b(?:[^.\n]|\.\w){0,60}\b(?:in|inside) the browser\b|\bjb (?:build|check)\b(?:[^.\n]|\.\w){0,40}\bin the browser\b/i.source,
    flags: "i",
    source: "site/scripts/build-wasm.sh",
  },
  {
    id: "browser ML-KEM encapsulation",
    pattern: /\bencapsulat\w*\b(?:[^.\n]|\.\w){0,60}\bbrowser\b|\bbrowser\b(?:[^.\n]|\.\w){0,60}\bencapsulat\w*/i.source,
    flags: "i",
    source: "site/demos/pq-browser.jb",
  },
];

const repoPaths = execFileSync("git", ["ls-files"], { cwd: repoRoot, encoding: "utf8" })
  .split("\n")
  .filter((line) => line.length > 0)
  .sort();

const spec = read("SPEC.md");
const specSections = [...new Set(spec.match(/§\d+(?:\.\d+)*/g) ?? [])].sort();

const headings = Object.fromEntries(
  QUOTABLE.map((file) => [
    file,
    read(file)
      .split("\n")
      .filter((line) => /^#{1,6} /.test(line))
      .map((line) => line.replace(/^#+ /, "").trim()),
  ]),
);

const sentenceHashes = Object.fromEntries(
  QUOTABLE.map((file) => [file, [...new Set(quotableUnits(read(file)).map(fnv1a))].sort((a, b) => a - b)]),
);

const tableStart = spec.indexOf("§11.5 code ranges");
const tableRows = spec
  .slice(tableStart)
  .split("\n")
  .filter((line) => /^\| JB\dxxx/.test(line));
const diagnosticCodes = tableRows.flatMap((row) => {
  const cells = row.split("|").map((cell) => cell.trim());
  const area = cells[2] ?? "";
  const codes = [...new Set((cells[3] ?? "").match(/JB\d{4}/g) ?? [])];
  return codes.map((code) => ({ code, area }));
});

const demoExpected = {
  "01-hello": read("examples/01-hello/expected.txt"),
  "06-words": read("examples/06-words/expected.txt"),
  "05-counter": read("examples/05-counter/expected.txt"),
  "pq-browser": "pq ok\n",
};

const main = read("tools/cli/src/main.rs");
const usageStart = main.indexOf("usage:\n");
const usageEnd = main.indexOf("exit codes:", usageStart);
const usage = main.slice(usageStart, usageEnd).trim();

const hostRs = read("tools/codegen/src/host.rs");
const major = Number(/HOST_ABI_MAJOR: u32 = (\d+)/.exec(hostRs)?.[1]);
const minor = Number(/HOST_ABI_MINOR: u32 = (\d+)/.exec(hostRs)?.[1]);
if (!Number.isInteger(major) || !Number.isInteger(minor)) {
  throw new Error("extract-ground-truth: HOST_ABI_MAJOR and HOST_ABI_MINOR were not found");
}

const document = {
  schemaVersion: 2,
  commit,
  abi: { major, minor },
  cli: { usage, globalFlags: ["-h", "--help", "-V", "--version"], commands },
  diagnosticCodes,
  explainers,
  demoExpected,
  demoSources,
  verifiedHosts,
  unverifiedPlatforms,
  unshipped,
  repoPaths,
  specSections,
  headings,
  sentenceHashes,
};

const out = path.join(path.dirname(new URL(import.meta.url).pathname), "../data/ground-truth.json");
writeFileSync(out, JSON.stringify(document) + "\n");
console.log(JSON.stringify({ commit, abi: document.abi, repoPaths: repoPaths.length, diagnosticCodes: diagnosticCodes.length, specSections: specSections.length }));
