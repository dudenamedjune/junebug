import { describe, expect, it } from "vitest";
import { parseSiteConfig } from "../lib/config.js";

const reader = (values: Record<string, unknown>) => (key: string) => values[key];
const CERT = "arn:aws:acm:us-east-1:123456789012:certificate/0f0e0d0c-0b0a-0908-0706-050403020100";

describe("parseSiteConfig", () => {
  it("defaults to the CloudFront domain, retained buckets and no WAF", () => {
    expect(parseSiteConfig(reader({}))).toEqual({ customDomain: undefined, retainBucket: true, webAclArn: undefined });
  });

  it("accepts a domain with a us-east-1 certificate", () => {
    expect(parseSiteConfig(reader({ domainName: "junebug.dev", certificateArn: CERT })).customDomain).toEqual({
      domainName: "junebug.dev",
      certificateArn: CERT,
    });
  });

  it("rejects a domain without a certificate and the reverse", () => {
    expect(() => parseSiteConfig(reader({ domainName: "junebug.dev" }))).toThrow(/supplied together/);
    expect(() => parseSiteConfig(reader({ certificateArn: CERT }))).toThrow(/supplied together/);
  });

  it("rejects a certificate outside us-east-1", () => {
    const euCert = CERT.replace("us-east-1", "eu-west-1");
    expect(() => parseSiteConfig(reader({ domainName: "junebug.dev", certificateArn: euCert }))).toThrow(/us-east-1/);
  });

  it("rejects a regional WAF ACL", () => {
    const regional = "arn:aws:wafv2:us-east-1:123456789012:regional/webacl/site/0f0e0d0c-0b0a-0908-0706-050403020100";
    expect(() => parseSiteConfig(reader({ webAclArn: regional }))).toThrow(/CLOUDFRONT-scope/);
  });

  it("reads retainBucket=false from the CLI as a string", () => {
    expect(parseSiteConfig(reader({ retainBucket: "false" })).retainBucket).toBe(false);
  });
});
