import { CLI_COMMANDS, CLI_GLOBAL_FLAGS, EXPLAINERS, UNSHIPPED, VERIFIED_HOSTS } from "../grounding/registry";
import type { GroundTruth } from "../grounding/truth";

// Deterministic text the model receives as ModelRequest.groundTruth. The user query is not in here.
export const factsCard = (truth: GroundTruth): string =>
  [
    `commit ${truth.commit}`,
    `abi ${truth.abi.major}.${truth.abi.minor}`,
    `accepts ${truth.hostAbi.accepts.join(" ")}`,
    `rejects ${truth.hostAbi.rejects.join(" ")}`,
    `event cap ${truth.hostAbi.eventBufCapBytes}`,
    `state cap ${truth.hostAbi.retainedStateCapBytesPerSide}`,
    `retired ${truth.hostAbi.retired.join(" ")}`,
    `plugin draft ${truth.pluginContract.draft} status ${truth.pluginContract.status} onMain ${truth.pluginContract.onMain}`,
    `live ${truth.pluginContract.liveCapabilities.join(" ")}`,
    `specified-only ${truth.pluginContract.specifiedOnlyCapabilities.join(" ")}`,
    `plugin errors ${truth.pluginContract.errorCodes.join(" ")}`,
    "cli",
    truth.cliUsage,
    `flags ${CLI_GLOBAL_FLAGS.join(" ")}`,
    ...Object.keys(CLI_COMMANDS).sort().map((name) => `command ${name}`),
    ...truth.diagnosticCodes.map((entry) => `${entry.code} ${entry.area}`),
    ...Object.entries(truth.demoExpected).map(([id, text]) => `demo ${id}\n${text.trimEnd()}`),
    ...Object.entries(EXPLAINERS).map(([code, item]) => `explainer ${code} ${item.summary}`),
    ...VERIFIED_HOSTS.map((host) => `verified ${host.lang} ${host.platform} ${host.proof}`),
    ...UNSHIPPED.map((item) => `unshipped ${item.id}`),
  ].join("\n");
