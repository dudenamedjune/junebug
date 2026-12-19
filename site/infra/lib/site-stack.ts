import { CfnOutput, Stack, type StackProps } from "aws-cdk-lib";
import type { Construct } from "constructs";
import type { DocsApiConfig, SiteConfig } from "./config.js";
import { DocsApi } from "./docs-api.js";
import { StaticSiteHosting } from "./static-site-hosting.js";

export type SiteStackProps = StackProps & {
  readonly config: SiteConfig;
  readonly docs: DocsApiConfig | undefined;
  readonly inlineScriptHashes: readonly string[];
};

export class SiteStack extends Stack {
  readonly hosting: StaticSiteHosting;

  constructor(scope: Construct, id: string, props: SiteStackProps) {
    super(scope, id, { terminationProtection: props.config.retainBucket, ...props });
    const docsApi = props.docs === undefined ? undefined : new DocsApi(this, "DocsApi", { config: props.docs, retainBucket: props.config.retainBucket });
    this.hosting = new StaticSiteHosting(this, "Hosting", {
      config: props.config,
      inlineScriptHashes: props.inlineScriptHashes,
      docsApi,
    });
    const { siteBucket, distribution } = this.hosting;
    const siteHost = props.config.customDomain?.domainName ?? distribution.distributionDomainName;

    new CfnOutput(this, "BucketName", { value: siteBucket.bucketName });
    new CfnOutput(this, "DistributionId", { value: distribution.distributionId });
    new CfnOutput(this, "DistributionDomainName", { value: distribution.distributionDomainName });
    new CfnOutput(this, "SiteUrl", { value: `https://${siteHost}` });
    if (docsApi !== undefined) {
      new CfnOutput(this, "DocsApiFunctionName", { value: docsApi.fn.functionName });
    }
  }
}
