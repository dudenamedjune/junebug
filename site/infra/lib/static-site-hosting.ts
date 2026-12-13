import { Duration, RemovalPolicy } from "aws-cdk-lib";
import * as acm from "aws-cdk-lib/aws-certificatemanager";
import * as cloudfront from "aws-cdk-lib/aws-cloudfront";
import { S3BucketOrigin } from "aws-cdk-lib/aws-cloudfront-origins";
import * as pricingplanmanager from "aws-cdk-lib/aws-pricingplanmanager";
import * as s3 from "aws-cdk-lib/aws-s3";
import { Construct } from "constructs";
import type { SiteConfig } from "./config.js";
import { contentSecurityPolicy, siteCspDirectives } from "./csp.js";
import { securityHeaders, viewerResponseFunctionCode } from "./security-headers.js";
import { createRateLimitWebAcl } from "./web-acl.js";

export type StaticSiteHostingProps = {
  readonly config: SiteConfig;
  readonly inlineScriptHashes: readonly string[];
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

    const behavior = (cachePolicy: cloudfront.ICachePolicy): cloudfront.BehaviorOptions => ({
      origin,
      cachePolicy,
      functionAssociations: [{ function: this.securityHeadersFunction, eventType: cloudfront.FunctionEventType.VIEWER_RESPONSE }],
      viewerProtocolPolicy: cloudfront.ViewerProtocolPolicy.REDIRECT_TO_HTTPS,
      allowedMethods: cloudfront.AllowedMethods.ALLOW_GET_HEAD,
      cachedMethods: cloudfront.CachedMethods.CACHE_GET_HEAD,
      compress: true,
    });

    this.distribution = new cloudfront.Distribution(this, "Distribution", {
      comment: "Junebug language site",
      defaultRootObject: "index.html",
      defaultBehavior: behavior(cloudfront.CachePolicy.CACHING_DISABLED),
      additionalBehaviors: { "/assets/*": behavior(cloudfront.CachePolicy.CACHING_OPTIMIZED) },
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
