import { Match } from "aws-cdk-lib/assertions";
import { describe, expect, it } from "vitest";
import { bedrockModelResources } from "../lib/docs-api.js";
import { synthSite } from "./synth.js";

const CACHING_DISABLED = "4135ea2d-6df8-44a3-9df3-4b5a84be39ad";
const ALL_VIEWER = "b689b0a8-53d0-40ab-baf2-68738e2966ac";
const ACCOUNT = "123456789012";

const context = (modelId: string) => ({
  docsModelId: modelId,
  docsInputUsdPerMTok: "0.06",
  docsOutputUsdPerMTok: "0.24",
  docsMonthlyCeilingUsd: "50",
  docsDailyCeilingUsd: "5",
});

type Statement = {
  readonly Sid?: string;
  readonly Action: string | readonly string[];
  readonly Resource: unknown;
  readonly Condition?: unknown;
};

const statementsOf = (template: ReturnType<typeof synthSite>["template"]): readonly Statement[] =>
  Object.values(template.findResources("AWS::IAM::Policy")).flatMap((policy) => {
    const document = policy.Properties.PolicyDocument as { readonly Statement: readonly Statement[] };
    return document.Statement;
  });

const actionsOf = (statement: Statement): readonly string[] => (typeof statement.Action === "string" ? [statement.Action] : statement.Action);

const behavior = (template: ReturnType<typeof synthSite>["template"], pathPattern: string) => {
  const config = Object.values(template.findResources("AWS::CloudFront::Distribution"))[0]?.Properties.DistributionConfig as {
    readonly CacheBehaviors: readonly { readonly PathPattern: string }[];
    readonly Origins: readonly { readonly CustomOriginConfig?: { readonly OriginReadTimeout: number } }[];
  };
  return { behavior: config.CacheBehaviors.find((item) => item.PathPattern === pathPattern), origins: config.Origins };
};

describe("docs API resources", () => {
  const { template } = synthSite(context("amazon.nova-lite-v1:0"));

  it("routes /api/docs/* with managed policies, GET/HEAD, and no response headers policy", () => {
    const found = behavior(template, "/api/docs/*").behavior as unknown as {
      readonly CachePolicyId: string;
      readonly OriginRequestPolicyId: string;
      readonly AllowedMethods: readonly string[];
      readonly ViewerProtocolPolicy: string;
      readonly Compress: boolean;
      readonly ResponseHeadersPolicyId?: string;
    };
    expect(found).toMatchObject({
      CachePolicyId: CACHING_DISABLED,
      OriginRequestPolicyId: ALL_VIEWER,
      AllowedMethods: ["GET", "HEAD"],
      ViewerProtocolPolicy: "https-only",
      Compress: false,
    });
    expect(found.ResponseHeadersPolicyId).toBeUndefined();
    expect(behavior(template, "/api/docs/*").origins[1]?.CustomOriginConfig?.OriginReadTimeout).toBe(30);
  });

  it("signs the Function URL origin with SigV4 always", () => {
    template.hasResourceProperties("AWS::CloudFront::OriginAccessControl", {
      OriginAccessControlConfig: Match.objectLike({
        OriginAccessControlOriginType: "lambda",
        SigningBehavior: "always",
        SigningProtocol: "sigv4",
      }),
    });
  });

  it("publishes an IAM Function URL in response-stream mode", () => {
    template.hasResourceProperties("AWS::Lambda::Url", { AuthType: "AWS_IAM", InvokeMode: "RESPONSE_STREAM" });
    const url = Object.values(template.findResources("AWS::Lambda::Url"))[0]?.Properties as { readonly Cors?: unknown };
    expect(url.Cors).toBeUndefined();
  });

  it("lets only this distribution invoke the Function URL", () => {
    template.resourceCountIs("AWS::Lambda::Permission", 2);
    const permissions = Object.values(template.findResources("AWS::Lambda::Permission")).map((permission) => permission.Properties as {
      readonly Action: string;
      readonly Principal: string;
      readonly SourceArn: unknown;
    });
    expect(permissions.map((permission) => permission.Action).sort()).toEqual(["lambda:InvokeFunction", "lambda:InvokeFunctionUrl"]);
    permissions.forEach((permission) => {
      expect(permission.Principal).toBe("cloudfront.amazonaws.com");
      expect(JSON.stringify(permission.SourceArn)).toContain("HostingDistributionC6A6E351");
    });
  });

  it("sizes the function for a 25s streamed response", () => {
    template.hasResourceProperties("AWS::Lambda::Function", {
      Runtime: "nodejs24.x",
      Architectures: ["arm64"],
      MemorySize: 512,
      Timeout: 25,
      ReservedConcurrentExecutions: 10,
      Environment: {
        Variables: Match.objectLike({
          TABLE_NAME: Match.anyValue(),
          KILL_SWITCH_PARAMETER: "/junebug/docs/enabled",
          MODEL_ID: "amazon.nova-lite-v1:0",
          INPUT_USD_PER_MTOK: "0.06",
          OUTPUT_USD_PER_MTOK: "0.24",
          MONTHLY_CEILING_USD: "50",
          DAILY_CEILING_USD: "5",
          PER_IP: Match.anyValue(),
          ENABLED_WIDGETS: "WasmDemo,AdapterRecipeDiff,DiagnosticExplainer,Callout",
          OPENUI_TELEMETRY_DISABLED: "1",
        }),
      },
    });
  });

  it("stores counters in an on-demand table with a TTL and no point-in-time recovery", () => {
    template.hasResourceProperties("AWS::DynamoDB::GlobalTable", {
      BillingMode: "PAY_PER_REQUEST",
      KeySchema: [{ AttributeName: "pk", KeyType: "HASH" }],
      SSESpecification: Match.objectLike({ SSEEnabled: true }),
      TimeToLiveSpecification: { AttributeName: "expiresAt", Enabled: true },
      Replicas: Match.arrayWith([Match.objectLike({ PointInTimeRecoverySpecification: { PointInTimeRecoveryEnabled: false } })]),
    });
    const table = Object.values(template.findResources("AWS::DynamoDB::GlobalTable"))[0]?.Properties as {
      readonly SSESpecification: { readonly KMSMasterKeyId?: string };
    };
    expect(table.SSESpecification.KMSMasterKeyId).toBeUndefined();
  });

  it("deploys the kill switch disabled", () => {
    template.hasResourceProperties("AWS::SSM::Parameter", {
      Name: "/junebug/docs/enabled",
      Type: "String",
      Value: "false",
    });
  });

  it("grants the foundation-model stream action and nothing broader", () => {
    const statements = statementsOf(template);
    const actions = statements.flatMap(actionsOf);
    expect(new Set(actions)).toEqual(new Set(["dynamodb:UpdateItem", "ssm:GetParameter", "logs:CreateLogStream", "logs:PutLogEvents", "bedrock:InvokeModelWithResponseStream"]));
    statements.forEach((statement) => expect(statement.Resource).not.toBe("*"));
    expect(statements.find((statement) => statement.Sid === "Model")?.Resource).toBe("arn:aws:bedrock:us-east-1::foundation-model/amazon.nova-lite-v1:0");
    expect(statements.some((statement) => statement.Sid === "ModelViaProfile")).toBe(false);
    Object.values(template.findResources("AWS::IAM::Role")).forEach((role) => expect(role.Properties.ManagedPolicyArns).toBeUndefined());
  });
});

describe("inference profile IAM", () => {
  const profile = "us.amazon.nova-lite-v1:0";

  it("allows the profile and the destination foundation model only through that profile", () => {
    const statements = statementsOf(synthSite(context(profile)).template);
    const model = statements.find((statement) => statement.Sid === "Model");
    const via = statements.find((statement) => statement.Sid === "ModelViaProfile");
    expect(model?.Resource).toBe(`arn:aws:bedrock:us-east-1:${ACCOUNT}:inference-profile/${profile}`);
    expect(via?.Resource).toBe("arn:aws:bedrock:*::foundation-model/amazon.nova-lite-v1:0");
    expect(via?.Condition).toEqual({ StringEquals: { "bedrock:InferenceProfileArn": `arn:aws:bedrock:us-east-1:${ACCOUNT}:inference-profile/${profile}` } });
    expect(statements.flatMap(actionsOf).filter((action) => action.startsWith("bedrock:"))).toEqual([
      "bedrock:InvokeModelWithResponseStream",
      "bedrock:InvokeModelWithResponseStream",
    ]);
  });

  it("builds the same statements from bedrockModelResources", () => {
    const json = bedrockModelResources(profile, ACCOUNT).map((statement) => statement.toStatementJson());
    expect(json).toEqual([
      {
        Action: "bedrock:InvokeModelWithResponseStream",
        Effect: "Allow",
        Resource: `arn:aws:bedrock:us-east-1:${ACCOUNT}:inference-profile/${profile}`,
        Sid: "Model",
      },
      {
        Action: "bedrock:InvokeModelWithResponseStream",
        Condition: { StringEquals: { "bedrock:InferenceProfileArn": `arn:aws:bedrock:us-east-1:${ACCOUNT}:inference-profile/${profile}` } },
        Effect: "Allow",
        Resource: "arn:aws:bedrock:*::foundation-model/amazon.nova-lite-v1:0",
        Sid: "ModelViaProfile",
      },
    ]);
  });
});
