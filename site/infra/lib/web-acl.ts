import * as wafv2 from "aws-cdk-lib/aws-wafv2";
import type { Construct } from "constructs";

export const RATE_LIMIT_PER_FIVE_MINUTES = 2_000;
const METRIC_NAME = "junebug-site";

// The flat-rate plan requires one CLOUDFRONT-scope web ACL. The Free plan allows 5 rules; this uses 1.
export const createRateLimitWebAcl = (scope: Construct, id: string): wafv2.CfnWebACL =>
  new wafv2.CfnWebACL(scope, id, {
    scope: "CLOUDFRONT",
    defaultAction: { allow: {} },
    description: "Junebug site: per-IP rate limit",
    visibilityConfig: { cloudWatchMetricsEnabled: true, sampledRequestsEnabled: true, metricName: METRIC_NAME },
    rules: [
      {
        name: "rate-limit-per-ip",
        priority: 0,
        action: { block: {} },
        statement: { rateBasedStatement: { limit: RATE_LIMIT_PER_FIVE_MINUTES, aggregateKeyType: "IP", evaluationWindowSec: 300 } },
        visibilityConfig: { cloudWatchMetricsEnabled: true, sampledRequestsEnabled: true, metricName: `${METRIC_NAME}-rate-limit` },
      },
    ],
  });
