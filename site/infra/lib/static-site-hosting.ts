import { fileURLToPath } from "node:url";
import { Duration, RemovalPolicy } from "aws-cdk-lib";
import * as acm from "aws-cdk-lib/aws-certificatemanager";
import * as cloudfront from "aws-cdk-lib/aws-cloudfront";
import { FunctionUrlOrigin, S3BucketOrigin } from "aws-cdk-lib/aws-cloudfront-origins";
import * as pricingplanmanager from "aws-cdk-lib/aws-pricingplanmanager";
import * as s3 from "aws-cdk-lib/aws-s3";
import { Construct } from "constructs";
import type { SiteConfig } from "./config.js";
import type { DocsApi } from "./docs-api.js";
import { contentSecurityPolicy, siteCspDirectives } from "./csp.js";
import { securityHeaders, viewerResponseFunctionCode } from "./security-headers.js";
import { createRateLimitWebAcl } from "./web-acl.js";

export type StaticSiteHostingProps = {
  readonly config: SiteConfig;
  readonly inlineScriptHashes: readonly string[];
  readonly docsApi?: DocsApi;
};

export const NONCURRENT_VERSION_DAYS = 30;

const siteBucketProps = (retain: boolean): s3.BucketProps => ({
  blockPublicAccess: s3.BlockPublicAccess.BLOCK_ALL,
  encryption: s3.BucketEncryption.S3_MANAGED,
  enforceSSL: true,
  minimumTLSVersion: 1.2,
  objectOwnership: s3.ObjectOwnership.BUCKET_OWNER_ENFORCED,
  removalPolicy: retain ? RemovalPolicy.RETAIN : RemovalPolicy.DESTROY,
  autoDeleteObjects: !retain,
  versioned: true,
  lifecycleRules: [
    { id: "expire-noncurrent", noncurrentVersionExpiration: Duration.days(NONCURRENT_VERSION_DAYS) },
    { id: "abort-incomplete-uploads", abortIncompleteMultipartUploadAfter: Duration.days(1) },
  ],
});

const apiBehavior = (scope: Construct, docsApi: DocsApi, headers: cloudfront.Function): cloudfront.BehaviorOptions => ({
  origin: FunctionUrlOrigin.withOriginAccessControl(docsApi.url, {
    originAccessControl: new cloudfront.FunctionUrlOriginAccessControl(scope, "DocsOac", { signing: cloudfront.Signing.SIGV4_ALWAYS }),
    readTimeout: Duration.seconds(30),
  }),
  cachePolicy: cloudfront.CachePolicy.CACHING_DISABLED,
  originRequestPolicy: cloudfront.OriginRequestPolicy.ALL_VIEWER_EXCEPT_HOST_HEADER,
  allowedMethods: cloudfront.AllowedMethods.ALLOW_GET_HEAD,
  cachedMethods: cloudfront.CachedMethods.CACHE_GET_HEAD,
  viewerProtocolPolicy: cloudfront.ViewerProtocolPolicy.HTTPS_ONLY,
  compress: false,
  functionAssociations: [{ function: headers, eventType: cloudfront.FunctionEventType.VIEWER_RESPONSE }],
});

const docsBehavior = (scope: Construct, docsApi: DocsApi | undefined, headers: cloudfront.Function): Record<string, cloudfront.BehaviorOptions> =>
  docsApi === undefined ? {} : { "/api/docs/*": apiBehavior(scope, docsApi, headers) };

const domainProps = (config: SiteConfig, scope: Construct): Partial<cloudfront.DistributionProps> =>
  config.customDomain === undefined
    ? {}
    : {
        domainNames: [config.customDomain.domainName],
        certificate: acm.Certificate.fromCertificateArn(scope, "Certificate", config.customDomain.certificateArn),
        minimumProtocolVersion: cloudfront.SecurityPolicyProtocol.TLS_V1_2_2021,
      };

export class StaticSiteHosting extends Construct {
  readonly siteBucket: s3.Bucket;
  readonly distribution: cloudfront.Distribution;
  readonly securityHeadersFunction: cloudfront.Function;
  readonly webAclArn: string;

  constructor(scope: Construct, id: string, props: StaticSiteHostingProps) {
    super(scope, id);
    const { config } = props;

    this.siteBucket = new s3.Bucket(this, "SiteBucket", siteBucketProps(config.retainBucket));

    const csp = contentSecurityPolicy(siteCspDirectives(props.inlineScriptHashes));
    this.securityHeadersFunction = new cloudfront.Function(this, "SecurityHeaders", {
      comment: "Junebug site: strict CSP with wasm-unsafe-eval, HSTS, nosniff, DENY framing",
      code: cloudfront.FunctionCode.fromInline(viewerResponseFunctionCode(securityHeaders(csp))),
      runtime: cloudfront.FunctionRuntime.JS_2_0,
    });

    this.webAclArn = config.webAclArn ?? createRateLimitWebAcl(this, "WebAcl").attrArn;

    const origin = S3BucketOrigin.withOriginAccessControl(this.siteBucket, {
      originAccessLevels: [cloudfront.AccessLevel.READ],
    });

    const docsRewrite = new cloudfront.Function(this, "DocsRewrite", {
      comment: "Rewrite /docs and /docs/ to /index.html. Leave the query string untouched.",
      code: cloudfront.FunctionCode.fromFile({ filePath: fileURLToPath(new URL("./functions/docs-rewrite.js", import.meta.url)) }),
      runtime: cloudfront.FunctionRuntime.JS_2_0,
    });

    const headersAssociation = { function: this.securityHeadersFunction, eventType: cloudfront.FunctionEventType.VIEWER_RESPONSE };
    const rewriteAssociation = { function: docsRewrite, eventType: cloudfront.FunctionEventType.VIEWER_REQUEST };

    const behavior = (cachePolicy: cloudfront.ICachePolicy, functions: readonly cloudfront.FunctionAssociation[]): cloudfront.BehaviorOptions => ({
      origin,
      cachePolicy,
      functionAssociations: [...functions],
      viewerProtocolPolicy: cloudfront.ViewerProtocolPolicy.REDIRECT_TO_HTTPS,
      allowedMethods: cloudfront.AllowedMethods.ALLOW_GET_HEAD,
      cachedMethods: cloudfront.CachedMethods.CACHE_GET_HEAD,
      compress: true,
    });

    this.distribution = new cloudfront.Distribution(this, "Distribution", {
      comment: "Junebug language site",
      defaultRootObject: "index.html",
      defaultBehavior: behavior(cloudfront.CachePolicy.CACHING_DISABLED, [rewriteAssociation, headersAssociation]),
      additionalBehaviors: {
        "/assets/*": behavior(cloudfront.CachePolicy.CACHING_OPTIMIZED, [headersAssociation]),
        ...docsBehavior(this, props.docsApi, this.securityHeadersFunction),
      },
      httpVersion: cloudfront.HttpVersion.HTTP2_AND_3,
      priceClass: cloudfront.PriceClass.PRICE_CLASS_100,
      enableIpv6: true,
      webAclId: this.webAclArn,
      ...domainProps(config, this),
    });

    // Flat-rate Free plan: $0, 1M requests and 100 GB a month, no overage charges.
    new pricingplanmanager.CfnSubscription(this, "FlatRateFreePlan", {
      planFamily: "CloudFront",
      planTier: "FREE",
      usageLevel: "DEFAULT",
      resourceArns: [this.distribution.distributionArn, this.webAclArn],
    });
  }
}
