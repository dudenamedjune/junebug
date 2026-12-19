// Regenerates the corpus from Lang's snapshot checkout. The vendored JSON under docs-api/data is canonical;
// this script refuses to write when that snapshot is not in the working directory.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { fnv1a, quotableUnits } from "../src/grounding/hash";
import { extractHostAbi } from "./ground-truth/abi";
import { extractPluginContract } from "./ground-truth/plugin";

const COMMIT = "ad042948d5ce18582658b3aa4c9322f3b4005592";
const here = path.dirname(fileURLToPath(import.meta.url));
const docsApi = path.resolve(here, "..");
const snapshot = path.resolve(process.cwd(), "ground-truth/junebug");
const pluginSpec = path.resolve(process.cwd(), "ground-truth/plugins/plugin-contract-spec.md");

if (!existsSync(snapshot) || !existsSync(pluginSpec)) {
  throw new Error("ground-truth snapshot missing; docs-api/data/ground-truth.json is the canonical corpus and was left unchanged");
}

const GT = snapshot + path.sep;
const read = (relative: string): string => readFileSync(GT + relative, "utf8");

const QUOTABLE = [
  "SPEC.md",
  "docs/abi/v1-freeze.md",
  "changes/JCP-0012.md",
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

const repoPaths = read("tree.txt").split("\n").filter((line) => line.length > 0);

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

// SPEC §11.5 code table: one row per area, codes named inline.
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
const cliUsage = main.slice(usageStart, usageEnd).trim();

const hostAbi = extractHostAbi(read);
const abi = { major: hostAbi.major, minor: hostAbi.minor };
const pluginContract = extractPluginContract(readFileSync(pluginSpec, "utf8"));

const truthPath = path.join(docsApi, "data/ground-truth.json");
const factsDir = path.join(docsApi, "src/shared/generated");
mkdirSync(path.dirname(truthPath), { recursive: true });
writeFileSync(
  truthPath,
  JSON.stringify({ commit: COMMIT, abi, hostAbi, pluginContract, cliUsage, diagnosticCodes, demoExpected, specSections, headings, repoPaths, sentenceHashes }) + "\n",
);
mkdirSync(factsDir, { recursive: true });
writeFileSync(
  path.join(factsDir, "client-facts.json"),
  JSON.stringify({ commit: COMMIT, abi: { ...abi, eventBufCapBytes: hostAbi.eventBufCapBytes, retainedStateCapBytesPerSide: hostAbi.retainedStateCapBytesPerSide }, demoExpected }) + "\n",
);
console.log(
  JSON.stringify({ pluginDraft: pluginContract.draft, verifiedRuns: hostAbi.verifiedRuns.length, repoPaths: repoPaths.length, specSections: specSections.length, diagnosticCodes: diagnosticCodes.length, abi, quotable: Object.fromEntries(Object.entries(sentenceHashes).map(([k, v]) => [k, v.length])) }),
);
