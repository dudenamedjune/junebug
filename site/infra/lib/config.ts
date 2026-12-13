export type CustomDomain = {
  readonly domainName: string;
  readonly certificateArn: string;
};

export type SiteConfig = {
  readonly customDomain: CustomDomain | undefined;
  readonly retainBucket: boolean;
  readonly webAclArn: string | undefined;
};

export type ContextReader = (key: string) => unknown;

const US_EAST_1_ACM_ARN = /^arn:aws:acm:us-east-1:\d{12}:certificate\/[0-9a-f-]{36}$/;
const WAF_GLOBAL_ACL_ARN = /^arn:aws:wafv2:us-east-1:\d{12}:global\/webacl\/[^/]+\/[0-9a-f-]{36}$/;
const HOSTNAME = /^(?=.{1,253}$)([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z]{2,63}$/;

const failConfig = (message: string): never => {
  throw new Error(`junebug-site-infra config: ${message}`);
};

const optionalString = (value: unknown): string | undefined =>
  typeof value === "string" && value.length > 0 ? value : undefined;

const requireMatch = (label: string, pattern: RegExp, value: string): string =>
  pattern.test(value) ? value : failConfig(`${label} is invalid: ${value}`);

const parseCustomDomain = (domainName: string | undefined, certificateArn: string | undefined): CustomDomain | undefined => {
  const provided = [domainName, certificateArn].filter((value) => value !== undefined).length;
  const byCount: Readonly<Record<number, () => CustomDomain | undefined>> = {
    0: () => undefined,
    1: () => failConfig("domainName and certificateArn must be supplied together"),
    2: () => ({
      domainName: requireMatch("domainName", HOSTNAME, domainName ?? ""),
      certificateArn: requireMatch("certificateArn (must be an ACM cert in us-east-1)", US_EAST_1_ACM_ARN, certificateArn ?? ""),
    }),
  };
  return byCount[provided]!();
};

const parseWebAclArn = (value: string | undefined): string | undefined =>
  value === undefined ? undefined : requireMatch("webAclArn (must be a CLOUDFRONT-scope WAFv2 web ACL)", WAF_GLOBAL_ACL_ARN, value);

const parseRetain = (value: unknown): boolean => value !== "false" && value !== false;

export const parseSiteConfig = (read: ContextReader): SiteConfig => ({
  customDomain: parseCustomDomain(optionalString(read("domainName")), optionalString(read("certificateArn"))),
  retainBucket: parseRetain(read("retainBucket")),
  webAclArn: parseWebAclArn(optionalString(read("webAclArn"))),
});
