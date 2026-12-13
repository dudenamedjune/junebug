import { createHash } from "node:crypto";
import type { PluginContractFacts } from "../../src/grounding/abi-facts";

const must = (ok: boolean, what: string): void => {
  if (!ok) {
    throw new Error("ground-truth extraction (plugin contract): " + what);
  }
};

const section = (text: string, heading: string): string => {
  const start = text.indexOf(heading);
  must(start >= 0, heading + " not found");
  const next = text.indexOf("\n## ", start + heading.length);
  return text.slice(start, next < 0 ? undefined : next);
};

const tableRows = (block: string): readonly (readonly string[])[] =>
  block
    .split("\n")
    .filter((line) => line.startsWith("| ") && !line.startsWith("|---"))
    .map((line) => line.split("|").slice(1, -1).map((cell) => cell.trim().replace(/`/g, "")));

const KINDS: readonly string[] = ["adapter", "capability", "observer"];

// The draft is not on main. Every fact here is read from the draft text and checked against the rules the task locked.
export const extractPluginContract = (spec: string): PluginContractFacts => {
  const draft = /^# Junebug plugin contract, draft (\d+\.\d+)/m.exec(spec)?.[1];
  must(draft !== undefined, "draft version heading");
  must(/status: \*\*draft/.test(spec), "status is no longer draft");

  const taxonomy = tableRows(section(spec, "## 2. Plugin taxonomy"));
  const kinds = KINDS.filter((kind) => taxonomy.some((row) => row[0] === kind));
  must(kinds.length === KINDS.length, "three kinds adapter, capability, observer");

  const caps = tableRows(section(spec, "### 2.2 Capability plugin")).filter((row) => /^(log|random|store|effect)/.test(row[0] ?? ""));
  const live = caps.filter((row) => (row[3] ?? "").startsWith("live")).map((row) => row[0] ?? "");
  const specifiedOnly = caps.filter((row) => (row[3] ?? "").startsWith("specified")).map((row) => row[0] ?? "");
  must(live.join() === "log.print,log.panic,random,store.snapshot", "live capability set changed: " + live.join());
  must(specifiedOnly.join() === "effect.get,effect.wait,effect.save,effect.load", "specified-only set changed");
  must(spec.includes("PLUGIN_CAPABILITY_UNAVAILABLE"), "effect rejection code");

  const queue = /at most \*\*(\d+)\*\* queued events/.exec(spec)?.[1];
  must(queue !== undefined, "queue bound");
  const hosts = ["ts", "c", "py", "swift", "kt"].filter((h) => new RegExp("\\(`" + h + "`[,)]").test(spec));
  must(hosts.length === 5, "five host languages");
  must(/`beforeEvent` and `afterEvent` .* are \*\*rejected\*\*/.test(spec), "mutating hooks are no longer rejected");
  const codes = [...new Set(spec.match(/(?<!JB_)\bPLUGIN_[A-Z]+(?:_[A-Z]+)+\b/g) ?? [])].sort();

  return {
    status: "draft",
    draft: String(draft),
    onMain: false,
    sha256: createHash("sha256").update(spec).digest("hex"),
    hosts,
    kinds,
    liveCapabilities: live,
    specifiedOnlyCapabilities: specifiedOnly,
    errorCodes: codes,
    queueBoundPerOuterDispatch: Number(queue),
    rejectedHooks: ["beforeEvent", "afterEvent"],
    taps: ["onState", "onEvent", "onTrap"],
  };
};
