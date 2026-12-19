import { App } from "aws-cdk-lib";
import inlineScripts from "../config/inline-script-hashes.json" with { type: "json" };
import { parseDocsApiConfig, parseSiteConfig } from "../lib/config.js";
import { SiteStack } from "../lib/site-stack.js";

// CloudFront ACM certificates and standard logging v2 sources live in us-east-1.
const SITE_REGION = "us-east-1";

const app = new App();
const read = (key: string): unknown => app.node.tryGetContext(key);

new SiteStack(app, "JunebugSite", {
  env: { account: process.env.CDK_DEFAULT_ACCOUNT, region: SITE_REGION },
  description: "Junebug language site: private S3 + CloudFront (OAC)",
  config: parseSiteConfig(read),
  docs: parseDocsApiConfig(read),
  inlineScriptHashes: inlineScripts.hashes,
});
