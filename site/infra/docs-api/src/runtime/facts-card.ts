import type { GroundTruth } from "../grounding/truth";

// Deterministic text the model receives as ModelRequest.groundTruth. The user query is not in here.
export const factsCard = (truth: GroundTruth): string =>
  [
    `commit ${truth.commit}`,
    `abi ${truth.abi.major}.${truth.abi.minor}`,
    "cli",
    truth.cli.usage,
    `flags ${truth.cli.globalFlags.join(" ")}`,
    ...Object.keys(truth.cli.commands).sort().map((name) => `command ${name}`),
    ...truth.diagnosticCodes.map((entry) => `${entry.code} ${entry.area}`),
    ...Object.entries(truth.demoExpected).map(([id, text]) => `demo ${id}\n${text.trimEnd()}`),
    ...Object.entries(truth.explainers).map(([code, item]) => `explainer ${code} ${item.summary}`),
    ...truth.verifiedHosts.map((host) => `verified ${host.lang} ${host.platform} ${host.proof}`),
    ...truth.unshipped.map((item) => `unshipped ${item.id}`),
  ].join("\n");
