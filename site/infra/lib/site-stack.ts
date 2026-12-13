import { CfnOutput, Stack, type StackProps } from "aws-cdk-lib";
import type { Construct } from "constructs";
import type { SiteConfig } from "./config.js";
import { StaticSiteHosting } from "./static-site-hosting.js";

export type SiteStackProps = StackProps & {
  readonly config: SiteConfig;
  readonly inlineScriptHashes: readonly string[];
};

export class SiteStack extends Stack {
  readonly hosting: StaticSiteHosting;

  constructor(scope: Construct, id: string, props: SiteStackProps) {
    super(scope, id, { terminationProtection: props.config.retainBucket, ...props });
    this.hosting = new StaticSiteHosting(this, "Hosting", props);
    const { siteBucket, distribution } = this.hosting;
    const siteHost = props.config.customDomain?.domainName ?? distribution.distributionDomainName;

    new CfnOutput(this, "BucketName", { value: siteBucket.bucketName });
    new CfnOutput(this, "DistributionId", { value: distribution.distributionId });
    new CfnOutput(this, "DistributionDomainName", { value: distribution.distributionDomainName });
    new CfnOutput(this, "SiteUrl", { value: `https://${siteHost}` });
  }
}
