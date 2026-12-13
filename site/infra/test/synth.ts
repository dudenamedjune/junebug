import { App } from "aws-cdk-lib";
import { Template } from "aws-cdk-lib/assertions";
import { readFileSync } from "node:fs";
import inlineScripts from "../config/inline-script-hashes.json" with { type: "json" };
import { parseSiteConfig } from "../lib/config.js";
import { SiteStack } from "../lib/site-stack.js";

const cdkJson = JSON.parse(readFileSync(new URL("../cdk.json", import.meta.url), "utf8")) as {
  readonly context: Record<string, unknown>;
};

export const synthSite = (context: Record<string, unknown> = {}): { readonly stack: SiteStack; readonly template: Template } => {
  const app = new App({ context: { ...cdkJson.context, ...context } });
  const stack = new SiteStack(app, "JunebugSite", {
    env: { account: "123456789012", region: "us-east-1" },
    config: parseSiteConfig((key) => app.node.tryGetContext(key)),
    inlineScriptHashes: inlineScripts.hashes,
  });
  return { stack, template: Template.fromStack(stack) };
};
