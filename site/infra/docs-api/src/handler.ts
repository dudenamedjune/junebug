import { BedrockRuntimeClient } from "@aws-sdk/client-bedrock-runtime";
import { DynamoDBClient } from "@aws-sdk/client-dynamodb";
import { SSMClient } from "@aws-sdk/client-ssm";
import type { LambdaFunctionURLEvent } from "aws-lambda";
import type { Writable } from "node:stream";
import { groundTruth } from "./grounding/registry";
import { cell } from "./host/cell";
import { buildSystemPrompt } from "./server/prompt";
import { bedrockAdapter } from "./runtime/bedrock";
import { QUERY_BUDGET } from "./runtime/budget";
import { parseRuntimeEnv } from "./runtime/env";
import { factsCard } from "./runtime/facts-card";
import { responseMetadata, type Sink } from "./runtime/http";
import { ssmKillSwitch } from "./runtime/kill-switch";
import { dynamoLedger } from "./runtime/ledger";
import { dynamoRateLimiter } from "./runtime/rate-limit";
import { serve, type ServeDeps } from "./runtime/serve";

const env = parseRuntimeEnv(process.env);
const dynamo = new DynamoDBClient({});
const ssm = new SSMClient({});
const bedrock = new BedrockRuntimeClient({ region: env.region, maxAttempts: 2 });

const deps: ServeDeps = {
  maxQueryChars: QUERY_BUDGET.maxQueryChars,
  wallClockMs: QUERY_BUDGET.wallClockMs,
  killSwitch: ssmKillSwitch({ send: (command) => ssm.send(command), name: env.killSwitchParameter }),
  limiter: dynamoRateLimiter({ send: (command) => dynamo.send(command), tableName: env.tableName, windows: env.perIp }),
  model: bedrockAdapter({
    send: (command, options) => bedrock.send(command, options),
    modelId: env.modelId,
    pricing: env.pricing,
  }),
  ledger: dynamoLedger({
    send: (command) => dynamo.send(command),
    tableName: env.tableName,
    monthlyCeilingUsd: env.monthlyCeilingUsd,
    dailyCeilingUsd: env.dailyCeilingUsd,
    now: () => Date.now(),
  }),
  config: {
    budget: QUERY_BUDGET,
    monthlyCeilingUsd: env.monthlyCeilingUsd,
    dailyCeilingUsd: env.dailyCeilingUsd,
    perIp: env.perIp,
    killSwitchParameter: env.killSwitchParameter,
  },
  rules: { enabled: new Set(env.enabledWidgets), maxWidgets: QUERY_BUDGET.maxWidgets },
  system: buildSystemPrompt(env.enabledWidgets),
  groundTruth: factsCard(groundTruth),
  groundTruthCommit: groundTruth.commit,
  queryHash: "",
  record: () => undefined,
  now: () => Date.now(),
  log: (line) => {
    console.log(line);
  },
};

export const handler = awslambda.streamifyResponse(async (event: LambdaFunctionURLEvent, responseStream: Writable) => {
  const output = cell<Writable | null>(null);
  const closed = new AbortController();
  const sink: Sink = {
    open: (status) => {
      const stream = awslambda.HttpResponseStream.from(responseStream, responseMetadata(status));
      stream.on("close", () => closed.abort());
      output.put(stream);
    },
    write: (line) => {
      const stream = output.read();
      if (stream !== null) {
        stream.write(line);
      }
    },
    end: () => {
      const stream = output.read();
      if (stream !== null) {
        stream.end();
      }
    },
    closed: closed.signal,
  };
  await serve(deps, event, sink);
});
