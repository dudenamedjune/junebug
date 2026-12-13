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

export type RateLimitConfig = { readonly limit: number; readonly windowSeconds: number };

export type DocsApiConfig = {
  readonly modelId: string;
  readonly inputUsdPerMTok: number;
  readonly outputUsdPerMTok: number;
  readonly monthlyCeilingUsd: number;
  readonly dailyCeilingUsd: number;
  readonly perIp: readonly RateLimitConfig[];
  readonly killSwitchParameter: string;
  readonly enabledWidgets: readonly string[];
};

const DOCS_KEYS = [
  "docsModelId",
  "docsInputUsdPerMTok",
  "docsOutputUsdPerMTok",
  "docsMonthlyCeilingUsd",
  "docsDailyCeilingUsd",
  "docsPerIp",
  "docsKillSwitchParameter",
  "docsEnabledWidgets",
] as const;

const DEFAULT_PER_IP: readonly RateLimitConfig[] = [
  { limit: 10, windowSeconds: 3600 },
  { limit: 40, windowSeconds: 86400 },
];
const DEFAULT_KILL_SWITCH = "/junebug/docs/enabled";
const DEFAULT_WIDGETS = "WasmDemo,AdapterRecipeDiff,DiagnosticExplainer,Callout";
const KILL_SWITCH_NAME = /^\/[A-Za-z0-9_./-]+$/;

const positiveNumber = (label: string, value: unknown): number => {
  const text = typeof value === "number" ? String(value) : typeof value === "string" ? value.trim() : "";
  const parsed = text.length > 0 ? Number(text) : Number.NaN;
  return Number.isFinite(parsed) && parsed > 0 ? parsed : failConfig(`${label} must be a number > 0`);
};

const parseJson = (text: string, label: string): unknown => {
  try {
    const value: unknown = JSON.parse(text);
    return value;
  } catch {
    return failConfig(`${label} must be JSON`);
  }
};

const parseRate = (value: unknown, index: number): RateLimitConfig => {
  const record = typeof value === "object" && value !== null && !Array.isArray(value) ? (value as Readonly<Record<string, unknown>>) : undefined;
  const limit = typeof record?.limit === "number" ? record.limit : Number.NaN;
  const windowSeconds = typeof record?.windowSeconds === "number" ? record.windowSeconds : Number.NaN;
  const ok = Number.isInteger(limit) && limit > 0 && Number.isInteger(windowSeconds) && windowSeconds > 0;
  return ok ? { limit, windowSeconds } : failConfig(`docsPerIp[${index}] needs positive integer limit and windowSeconds`);
};

const parsePerIp = (value: unknown): readonly RateLimitConfig[] => {
  if (value === undefined) {
    return DEFAULT_PER_IP;
  }
  const parsed = typeof value === "string" ? parseJson(value, "docsPerIp") : value;
  return Array.isArray(parsed) ? parsed.map((item, index) => parseRate(item, index)) : failConfig("docsPerIp must be a JSON array");
};

const parseWidgets = (value: unknown): readonly string[] => {
  const text = value === undefined ? DEFAULT_WIDGETS : value;
  const names = typeof text === "string" ? text.split(",").map((item) => item.trim()).filter((item) => item.length > 0) : failConfig("docsEnabledWidgets must be a CSV string");
  return names;
};

const readDocsApiConfig = (read: ContextReader): DocsApiConfig => {
  const monthlyCeilingUsd = positiveNumber("docsMonthlyCeilingUsd", read("docsMonthlyCeilingUsd"));
  const dailyCeilingUsd = positiveNumber("docsDailyCeilingUsd", read("docsDailyCeilingUsd"));
  return {
    modelId: optionalString(read("docsModelId")) ?? failConfig("docsModelId is required when any docs key is set"),
    inputUsdPerMTok: positiveNumber("docsInputUsdPerMTok", read("docsInputUsdPerMTok")),
    outputUsdPerMTok: positiveNumber("docsOutputUsdPerMTok", read("docsOutputUsdPerMTok")),
    monthlyCeilingUsd,
    dailyCeilingUsd: dailyCeilingUsd <= monthlyCeilingUsd ? dailyCeilingUsd : failConfig("docsDailyCeilingUsd must be <= docsMonthlyCeilingUsd"),
    perIp: parsePerIp(read("docsPerIp")),
    killSwitchParameter: requireMatch("docsKillSwitchParameter", KILL_SWITCH_NAME, optionalString(read("docsKillSwitchParameter")) ?? DEFAULT_KILL_SWITCH),
    enabledWidgets: parseWidgets(read("docsEnabledWidgets")),
  };
};

export const parseDocsApiConfig = (read: ContextReader): DocsApiConfig | undefined =>
  DOCS_KEYS.filter((key) => read(key) !== undefined).length === 0 ? undefined : readDocsApiConfig(read);
