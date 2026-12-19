import path from "node:path";
import { fileURLToPath } from "node:url";
import { Duration, RemovalPolicy, Stack } from "aws-cdk-lib";
import * as dynamodb from "aws-cdk-lib/aws-dynamodb";
import * as iam from "aws-cdk-lib/aws-iam";
import * as lambda from "aws-cdk-lib/aws-lambda";
import { NodejsFunction, OutputFormat } from "aws-cdk-lib/aws-lambda-nodejs";
import * as logs from "aws-cdk-lib/aws-logs";
import * as ssm from "aws-cdk-lib/aws-ssm";
import { Construct } from "constructs";
import type { DocsApiConfig } from "./config.js";

const infraRoot = fileURLToPath(new URL("..", import.meta.url));
const PROFILE = /^(us|eu|apac|global)\./;

const modelStatement = (sid: string, resource: string, conditions?: iam.PolicyStatementProps["conditions"]): iam.PolicyStatement =>
  new iam.PolicyStatement({
    sid,
    actions: ["bedrock:InvokeModelWithResponseStream"],
    resources: [resource],
    ...(conditions === undefined ? {} : { conditions }),
  });

const profileStatements = (modelId: string, account: string): readonly iam.PolicyStatement[] => {
  const profileArn = `arn:aws:bedrock:us-east-1:${account}:inference-profile/${modelId}`;
  const base = modelId.replace(PROFILE, "");
  return [
    modelStatement("Model", profileArn),
    modelStatement("ModelViaProfile", `arn:aws:bedrock:*::foundation-model/${base}`, { StringEquals: { "bedrock:InferenceProfileArn": profileArn } }),
  ];
};

export const bedrockModelResources = (modelId: string, account: string): readonly iam.PolicyStatement[] =>
  PROFILE.test(modelId) ? profileStatements(modelId, account) : [modelStatement("Model", `arn:aws:bedrock:us-east-1::foundation-model/${modelId}`)];

export type DocsApiProps = {
  readonly config: DocsApiConfig;
  readonly retainBucket: boolean;
};

export class DocsApi extends Construct {
  readonly fn: NodejsFunction;
  readonly url: lambda.FunctionUrl;
  readonly table: dynamodb.TableV2;
  readonly killSwitch: ssm.StringParameter;

  constructor(scope: Construct, id: string, props: DocsApiProps) {
    super(scope, id);
    const removal = props.retainBucket ? RemovalPolicy.RETAIN : RemovalPolicy.DESTROY;
    this.table = new dynamodb.TableV2(this, "Ledger", {
      partitionKey: { name: "pk", type: dynamodb.AttributeType.STRING },
      billing: dynamodb.Billing.onDemand(),
      encryption: dynamodb.TableEncryptionV2.awsManagedKey(),
      timeToLiveAttribute: "expiresAt",
      // Counters expire within 40 days and rebuild from zero. Point-in-time recovery would cost more than the data is worth.
      pointInTimeRecoverySpecification: { pointInTimeRecoveryEnabled: false },
      removalPolicy: removal,
      deletionProtection: props.retainBucket,
    });
    this.killSwitch = new ssm.StringParameter(this, "KillSwitch", {
      parameterName: props.config.killSwitchParameter,
      stringValue: "false",
      tier: ssm.ParameterTier.STANDARD,
      description: "Junebug docs API: true serves the model, anything else serves the static fallback",
    });
    const logGroup = new logs.LogGroup(this, "DocsApiLogs", { retention: logs.RetentionDays.TWO_WEEKS, removalPolicy: removal });
    const role = new iam.Role(this, "DocsApiRole", { assumedBy: new iam.ServicePrincipal("lambda.amazonaws.com") });
    role.addToPolicy(new iam.PolicyStatement({ sid: "Ledger", actions: ["dynamodb:UpdateItem"], resources: [this.table.tableArn] }));
    role.addToPolicy(new iam.PolicyStatement({ sid: "KillSwitch", actions: ["ssm:GetParameter"], resources: [this.killSwitch.parameterArn] }));
    logGroup.grantWrite(role);
    for (const statement of bedrockModelResources(props.config.modelId, Stack.of(this).account)) {
      role.addToPolicy(statement);
    }
    const { config } = props;
    this.fn = new NodejsFunction(this, "Handler", {
      entry: path.join(infraRoot, "docs-api/src/handler.ts"),
      handler: "handler",
      runtime: lambda.Runtime.NODEJS_24_X,
      architecture: lambda.Architecture.ARM_64,
      memorySize: 512,
      timeout: Duration.seconds(25),
      reservedConcurrentExecutions: 10,
      role,
      logGroup,
      loggingFormat: lambda.LoggingFormat.JSON,
      depsLockFilePath: path.join(infraRoot, "package-lock.json"),
      projectRoot: infraRoot,
      bundling: {
        minify: true,
        sourceMap: false,
        target: "node24",
        format: OutputFormat.CJS,
        externalModules: ["@aws-sdk/*"],
      },
      environment: {
        TABLE_NAME: this.table.tableName,
        KILL_SWITCH_PARAMETER: config.killSwitchParameter,
        MODEL_ID: config.modelId,
        INPUT_USD_PER_MTOK: String(config.inputUsdPerMTok),
        OUTPUT_USD_PER_MTOK: String(config.outputUsdPerMTok),
        MONTHLY_CEILING_USD: String(config.monthlyCeilingUsd),
        DAILY_CEILING_USD: String(config.dailyCeilingUsd),
        PER_IP: JSON.stringify(config.perIp),
        ENABLED_WIDGETS: config.enabledWidgets.join(","),
        OPENUI_TELEMETRY_DISABLED: "1",
      },
    });
    this.url = this.fn.addFunctionUrl({
      authType: lambda.FunctionUrlAuthType.AWS_IAM,
      invokeMode: lambda.InvokeMode.RESPONSE_STREAM,
    });
  }
}
