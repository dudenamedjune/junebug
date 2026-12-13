// Ground truth parsed once at load. A bad file fails the cold start.
import raw from "../../data/ground-truth.json";
import type { DemoId, HostLang } from "../catalog/spec";
import { parseGroundTruth, type ExplainerJson, type FlagValueJson } from "./truth";

const truth = parseGroundTruth(raw);

export const groundTruth = truth;
export const GROUND_TRUTH_COMMIT: string = truth.commit;

export const HOST_ABI = { major: truth.abi.major, minor: truth.abi.minor } as const;

type FlagValue = FlagValueJson;

export type CommandSpec = {
  readonly flags: Readonly<Record<string, FlagValue>>;
  readonly positionals: number;
  readonly required: readonly string[];
  readonly passthrough: boolean;
};

const positions = (value: number | "unbounded"): number => (value === "unbounded" ? Number.POSITIVE_INFINITY : value);

export const CLI_COMMANDS: Readonly<Record<string, CommandSpec>> = Object.fromEntries(
  Object.entries(truth.cli.commands).map(([name, spec]) => [
    name,
    { flags: spec.flags, positionals: positions(spec.positionals), required: spec.required, passthrough: spec.passthrough },
  ]),
);
export const CLI_GLOBAL_FLAGS: readonly string[] = truth.cli.globalFlags;
export const CLI_USAGE: string = truth.cli.usage;

export const DIAGNOSTIC_CODES: ReadonlyMap<string, string> = new Map(truth.diagnosticCodes.map((entry) => [entry.code, entry.area] as const));

export type Explainer = ExplainerJson;

export const EXPLAINERS: Readonly<Record<string, Explainer>> = truth.explainers;
export const DEMO_EXPECTED: Readonly<Record<DemoId, string>> = truth.demoExpected;
export const DEMO_SOURCES: Readonly<Record<DemoId, string>> = truth.demoSources;
export const VERIFIED_HOSTS: readonly { readonly lang: HostLang; readonly platform: string; readonly proof: string }[] = truth.verifiedHosts;
export const UNVERIFIED_PLATFORMS: readonly string[] = truth.unverifiedPlatforms;

export type Unshipped = { readonly id: string; readonly pattern: RegExp; readonly source: string };

export const UNSHIPPED: readonly Unshipped[] = truth.unshipped.map((item) => ({
  id: item.id,
  pattern: new RegExp(item.pattern, item.flags),
  source: item.source,
}));

export const REPO_PATHS: ReadonlySet<string> = new Set(truth.repoPaths);
export const SPEC_SECTIONS: ReadonlySet<string> = new Set(truth.specSections);
export const HEADINGS: Readonly<Record<string, readonly string[]>> = truth.headings;
export const SENTENCE_HASHES: Readonly<Record<string, ReadonlySet<number>>> = Object.fromEntries(
  Object.entries(truth.sentenceHashes).map(([file, hashes]) => [file, new Set(hashes)]),
);
