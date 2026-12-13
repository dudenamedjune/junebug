import { Match } from "aws-cdk-lib/assertions";
import { describe, expect, it } from "vitest";
import { EXPECTED_CSP } from "./expected-csp.js";
import { synthSite } from "./synth.js";

const CACHING_DISABLED = "4135ea2d-6df8-44a3-9df3-4b5a84be39ad";
const CACHING_OPTIMIZED = "658327ea-f89d-4fab-a63d-7e88639e58f6";
const CERT = "arn:aws:acm:us-east-1:123456789012:certificate/0f0e0d0c-0b0a-0908-0706-050403020100";
const WAF = "arn:aws:wafv2:us-east-1:123456789012:global/webacl/site/0f0e0d0c-0b0a-0908-0706-050403020100";

const { stack, template } = synthSite();
const distributionConfig = () =>
  Object.values(template.findResources("AWS::CloudFront::Distribution"))[0]?.Properties.DistributionConfig;

type AssociatedBehavior = {
  readonly PathPattern?: string;
  readonly FunctionAssociations?: readonly { readonly EventType: string; readonly FunctionARN?: unknown }[];
};

const eventCount = (behavior: AssociatedBehavior, eventType: string): number =>
  (behavior.FunctionAssociations ?? []).filter((item) => item.EventType === eventType).length;

describe("private S3 bucket", () => {
  it("blocks all public access, encrypts with SSE-S3, disables ACLs and retains data", () => {
    template.resourceCountIs("AWS::S3::Bucket", 1);
    template.hasResource("AWS::S3::Bucket", {
      Properties: Match.objectLike({
        PublicAccessBlockConfiguration: {
          BlockPublicAcls: true,
          BlockPublicPolicy: true,
          IgnorePublicAcls: true,
          RestrictPublicBuckets: true,
        },
        BucketEncryption: {
          ServerSideEncryptionConfiguration: [{ ServerSideEncryptionByDefault: { SSEAlgorithm: "AES256" } }],
        },
        OwnershipControls: { Rules: [{ ObjectOwnership: "BucketOwnerEnforced" }] },
        VersioningConfiguration: { Status: "Enabled" },
      }),
      DeletionPolicy: "Retain",
      UpdateReplacePolicy: "Retain",
    });
    Object.values(template.findResources("AWS::S3::Bucket")).forEach((bucket) =>
      expect(bucket.Properties).not.toHaveProperty("AccessControl"),
    );
  });

  it("denies non-TLS and pre-TLS-1.2 requests", () => {
    template.hasResourceProperties("AWS::S3::BucketPolicy", {
      PolicyDocument: Match.objectLike({
        Statement: Match.arrayWith([
          Match.objectLike({ Effect: "Deny", Condition: { Bool: { "aws:SecureTransport": "false" } } }),
          Match.objectLike({ Effect: "Deny", Condition: { NumericLessThan: { "s3:TlsVersion": 1.2 } } }),
        ]),
      }),
    });
  });

  it("keeps the stateful logical IDs stable", () => {
    expect(Object.keys(template.findResources("AWS::S3::Bucket"))).toEqual(["HostingSiteBucket3431FC18"]);
    expect(Object.keys(template.findResources("AWS::CloudFront::Distribution"))).toEqual(["HostingDistributionC6A6E351"]);
    expect(Object.keys(template.findResources("AWS::WAFv2::WebACL"))).toEqual(["HostingWebAcl3011A718"]);
  });

  it("does not create the docs API unless docs context is set", () => {
    template.resourceCountIs("AWS::Lambda::Function", 0);
    template.resourceCountIs("AWS::Lambda::Url", 0);
    template.resourceCountIs("AWS::DynamoDB::GlobalTable", 0);
  });

  it("protects the stack from termination", () => {
    expect(stack.terminationProtection).toBe(true);
  });
});

describe("no logging resources", () => {
  it("has no log bucket, no S3 server access logging and no CloudFront standard logging", () => {
    expect(Object.keys(template.findResources("AWS::S3::Bucket"))).toHaveLength(1);
    template.resourceCountIs("AWS::Logs::DeliverySource", 0);
    template.resourceCountIs("AWS::Logs::DeliveryDestination", 0);
    template.resourceCountIs("AWS::Logs::Delivery", 0);
    Object.values(template.findResources("AWS::S3::Bucket")).forEach((bucket) =>
      expect(bucket.Properties).not.toHaveProperty("LoggingConfiguration"),
    );
    expect(distributionConfig()).not.toHaveProperty("Logging");
  });
});

describe("CloudFront with Origin Access Control", () => {
  it("signs every origin request with SigV4", () => {
    template.hasResourceProperties("AWS::CloudFront::OriginAccessControl", {
      OriginAccessControlConfig: Match.objectLike({ OriginAccessControlOriginType: "s3", SigningBehavior: "always", SigningProtocol: "sigv4" }),
    });
    expect(distributionConfig().Origins[0]).toMatchObject({ S3OriginConfig: { OriginAccessIdentity: "" } });
    expect(distributionConfig().Origins[0].OriginAccessControlId).toBeDefined();
  });

  it("grants s3:GetObject only to this distribution", () => {
    template.hasResourceProperties("AWS::S3::BucketPolicy", {
      PolicyDocument: Match.objectLike({
        Statement: Match.arrayWith([
          Match.objectLike({
            Effect: "Allow",
            Action: "s3:GetObject",
            Principal: { Service: "cloudfront.amazonaws.com" },
            Condition: { StringEquals: { "AWS:SourceArn": Match.anyValue() } },
          }),
        ]),
      }),
    });
  });

  it("serves index.html uncached and /assets/* with the long-TTL managed policy over HTTPS", () => {
    const config = distributionConfig();
    expect(config.DefaultRootObject).toBe("index.html");
    expect(config.DefaultCacheBehavior).toMatchObject({ CachePolicyId: CACHING_DISABLED, ViewerProtocolPolicy: "redirect-to-https" });
    expect(config.CacheBehaviors).toEqual([
      expect.objectContaining({ PathPattern: "/assets/*", CachePolicyId: CACHING_OPTIMIZED, ViewerProtocolPolicy: "redirect-to-https" }),
    ]);
    expect(config.HttpVersion).toBe("http2and3");
  });

  it("uses PriceClass_100", () => {
    expect(distributionConfig().PriceClass).toBe("PriceClass_100");
  });

  it("uses the CloudFront domain and default certificate when no domain is supplied", () => {
    const config = distributionConfig();
    expect(config).not.toHaveProperty("Aliases");
    expect(config.ViewerCertificate).toBeUndefined();
  });
});

describe("Free-plan compatible headers", () => {
  it("creates no custom response headers policy, which the Free plan does not allow", () => {
    template.resourceCountIs("AWS::CloudFront::ResponseHeadersPolicy", 0);
    const config = distributionConfig();
    [config.DefaultCacheBehavior, ...config.CacheBehaviors].forEach((behavior) =>
      expect(behavior).not.toHaveProperty("ResponseHeadersPolicyId"),
    );
  });

  it("runs one viewer-response CloudFront Function on every behavior", () => {
    template.resourceCountIs("AWS::CloudFront::Function", 2);
    template.hasResourceProperties("AWS::CloudFront::Function", {
      FunctionConfig: { Runtime: "cloudfront-js-2.0" },
      AutoPublish: true,
      FunctionCode: Match.stringLikeRegexp(EXPECTED_CSP.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")),
    });
    const config = distributionConfig();
    const behaviors = [config.DefaultCacheBehavior, ...config.CacheBehaviors] as readonly AssociatedBehavior[];
    behaviors.forEach((behavior) => expect(eventCount(behavior, "viewer-response")).toBe(1));
    expect(eventCount(config.DefaultCacheBehavior, "viewer-request")).toBe(1);
    config.CacheBehaviors.forEach((behavior: AssociatedBehavior) => expect(eventCount(behavior, "viewer-request")).toBe(0));
  });
});

describe("CloudFront flat-rate Free plan", () => {
  it("subscribes the distribution and its web ACL to the FREE tier", () => {
    template.resourceCountIs("AWS::PricingPlanManager::Subscription", 1);
    template.hasResourceProperties("AWS::PricingPlanManager::Subscription", {
      PlanFamily: "CloudFront",
      PlanTier: "FREE",
      UsageLevel: "DEFAULT",
    });
    const [subscription] = Object.values(template.findResources("AWS::PricingPlanManager::Subscription"));
    const [distributionArn, webAclArn] = subscription?.Properties.ResourceArns;
    expect(JSON.stringify(distributionArn)).toContain("HostingDistributionC6A6E351");
    expect(webAclArn).toEqual({ "Fn::GetAtt": ["HostingWebAcl3011A718", "Arn"] });
  });

  it("creates one CLOUDFRONT-scope web ACL with one rate rule, within the 5-rule Free limit", () => {
    template.resourceCountIs("AWS::WAFv2::WebACL", 1);
    template.hasResourceProperties("AWS::WAFv2::WebACL", {
      Scope: "CLOUDFRONT",
      DefaultAction: { Allow: {} },
      Rules: [Match.objectLike({ Action: { Block: {} }, Statement: { RateBasedStatement: Match.objectLike({ Limit: 2000, AggregateKeyType: "IP" }) } })],
    });
    expect(distributionConfig().WebACLId).toBeDefined();
  });
});

describe("optional inputs", () => {
  it("binds a custom domain with TLS 1.2 and SNI when supplied", () => {
    const custom = synthSite({ domainName: "junebug.dev", certificateArn: CERT }).template;
    custom.hasResourceProperties("AWS::CloudFront::Distribution", {
      DistributionConfig: Match.objectLike({
        Aliases: ["junebug.dev"],
        ViewerCertificate: { AcmCertificateArn: CERT, MinimumProtocolVersion: "TLSv1.2_2021", SslSupportMethod: "sni-only" },
      }),
    });
  });

  it("uses a supplied web ACL instead of creating one, for the distribution and the plan", () => {
    const withWaf = synthSite({ webAclArn: WAF }).template;
    withWaf.resourceCountIs("AWS::WAFv2::WebACL", 0);
    withWaf.hasResourceProperties("AWS::CloudFront::Distribution", { DistributionConfig: Match.objectLike({ WebACLId: WAF }) });
    withWaf.hasResourceProperties("AWS::PricingPlanManager::Subscription", { ResourceArns: Match.arrayWith([WAF]) });
  });

  it("lets dev stacks delete their bucket", () => {
    const dev = synthSite({ retainBucket: "false" });
    dev.template.allResources("AWS::S3::Bucket", { DeletionPolicy: "Delete", UpdateReplacePolicy: "Delete" });
    expect(dev.stack.terminationProtection).toBe(false);
  });
});

const DOCS = {
  docsModelId: "us.amazon.nova-lite-v1:0",
  docsInputUsdPerMTok: "0.06",
  docsOutputUsdPerMTok: "0.24",
  docsMonthlyCeilingUsd: "50",
  docsDailyCeilingUsd: "5",
};

describe("docs API behavior on the same distribution", () => {
  const docs = synthSite(DOCS);

  it("adds /api/docs/* and keeps the existing logical IDs", () => {
    const config = Object.values(docs.template.findResources("AWS::CloudFront::Distribution"))[0]?.Properties.DistributionConfig;
    const behaviors = [config.DefaultCacheBehavior, ...config.CacheBehaviors];
    expect(behaviors).toHaveLength(3);
    expect(behaviors.length).toBeLessThanOrEqual(5);
    expect(config.CacheBehaviors.map((behavior: { PathPattern: string }) => behavior.PathPattern)).toEqual(["/assets/*", "/api/docs/*"]);
    behaviors.forEach((behavior: AssociatedBehavior) => expect(eventCount(behavior, "viewer-response")).toBe(1));
    expect(eventCount(config.DefaultCacheBehavior, "viewer-request")).toBe(1);
    config.CacheBehaviors.forEach((behavior: AssociatedBehavior) => expect(eventCount(behavior, "viewer-request")).toBe(0));
    expect(Object.keys(docs.template.findResources("AWS::S3::Bucket"))).toEqual(["HostingSiteBucket3431FC18"]);
    expect(Object.keys(docs.template.findResources("AWS::CloudFront::Distribution"))).toEqual(["HostingDistributionC6A6E351"]);
    expect(Object.keys(docs.template.findResources("AWS::WAFv2::WebACL"))).toEqual(["HostingWebAcl3011A718"]);
  });

  it("associates exactly one viewer-request function with the default behavior", () => {
    const config = Object.values(docs.template.findResources("AWS::CloudFront::Distribution"))[0]?.Properties.DistributionConfig;
    const [assets, api] = config.CacheBehaviors as readonly AssociatedBehavior[];
    expect(assets?.PathPattern).toBe("/assets/*");
    expect(api?.PathPattern).toBe("/api/docs/*");
    expect(eventCount(config.DefaultCacheBehavior, "viewer-request")).toBe(1);
    expect(eventCount(assets ?? {}, "viewer-request")).toBe(0);
    expect(eventCount(api ?? {}, "viewer-request")).toBe(0);
    const rewriteId = Object.entries(docs.template.findResources("AWS::CloudFront::Function")).find(([, resource]) => {
      const code = (resource as { readonly Properties?: { readonly FunctionCode?: unknown } }).Properties?.FunctionCode;
      return String(code).includes('"/docs/"');
    })?.[0];
    const requestAssociation = (config.DefaultCacheBehavior.FunctionAssociations as readonly { readonly EventType: string; readonly FunctionARN: unknown }[]).find(
      (item) => item.EventType === "viewer-request",
    );
    expect(JSON.stringify(requestAssociation?.FunctionARN)).toContain(rewriteId);
    const otherArns = [assets, api].flatMap((behavior) => behavior?.FunctionAssociations ?? []).map((item) => JSON.stringify(item.FunctionARN));
    expect(otherArns.some((arn) => arn.includes(String(rewriteId)))).toBe(false);
  });

  it("keeps one WAF rule and the Free subscription", () => {
    docs.template.resourceCountIs("AWS::WAFv2::WebACL", 1);
    docs.template.hasResourceProperties("AWS::WAFv2::WebACL", {
      Rules: [Match.objectLike({ Statement: { RateBasedStatement: Match.objectLike({ Limit: 2000 }) } })],
    });
    docs.template.resourceCountIs("AWS::PricingPlanManager::Subscription", 1);
    docs.template.hasResourceProperties("AWS::PricingPlanManager::Subscription", { PlanFamily: "CloudFront", PlanTier: "FREE" });
    const rules = Object.values(docs.template.findResources("AWS::WAFv2::WebACL"))[0]?.Properties.Rules;
    expect(rules).toHaveLength(1);
  });
});
