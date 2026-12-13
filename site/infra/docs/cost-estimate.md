# Monthly cost estimate (CloudFront flat-rate Free plan)

Usage: 10 GB out, 100k HTTPS requests, <100 MB stored, 30 deploys of ~20 objects, 2 invalidation paths per deploy.

Sources, read 2026-12-12:
- Plan price, allowances and coverage: https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/flat-rate-pricing-plan.html and https://aws.amazon.com/cloudfront/pricing/
- S3 unit prices: AWS Price List bulk API, AmazonS3 us-east-1 (published 2026-12-10). The pricing MCP had no AWS credentials.

| Line item | Unit price | Usage | Cost |
| --- | --- | --- | --- |
| CloudFront Free plan (CDN, data out, requests, WAF web ACL and request fees, TLS, Functions) | $0/month | 10 GB of 100 GB, 100k of 1M requests | $0.00 |
| CloudFront invalidations | included | 60 paths | $0.00 |
| S3 Standard storage | $0.023/GB-mo, 5 GB plan credit | 0.1 GB | $0.00 |
| S3 GET (index.html uncached, worst case all requests reach S3) | $0.004/10k | 100k | $0.04 |
| S3 PUT/LIST (deploys) | $0.005/1k | ~900 | $0.0045 |
| CloudFront standard logging v2 | removed | | $0.00 |
| S3 to CloudFront transfer | free | | $0.00 |
| Docs API Lambda | 512 MB, reserved concurrency 10, duration pricing | not invoked until docs context is deployed and the kill switch is `true` | $0.00 until enabled |
| Docs API DynamoDB | on-demand writes of expiring counters | none until enabled | $0.00 until enabled |
| Docs API logs | CloudWatch ingestion, 14-day retention | none until enabled | $0.00 until enabled |
| Secrets Manager | no secret, no parameter of secret type | | $0.00 |
| Bedrock | priced by `docsInputUsdPerMTok` and `docsOutputUsdPerMTok` | capped by `docsMonthlyCeilingUsd` | $0.00 until enabled, then at most the ceiling |
| **Total** | | | **about $0.04** until the docs API is enabled |

Last revision, pay-as-you-go with logging v2: about $0.06 with CloudFront's Always Free tier, about $1.01 without it.

Not included: Route 53 hosted zone ($0.50/mo, or $0 when attached to the plan), a custom domain registration, taxes.
A supplied `webAclArn` stays inside the plan only if it is unused by other distributions.
Overage: none. Past the allowance traffic delivery may be adjusted, and the plan sends notices at 50%, 80% and 100%.
