# Junebug site hosting (site/infra)

AWS CDK v2 (TypeScript) stack that serves `site/dist/` from a private S3 bucket through CloudFront with Origin Access Control, on the CloudFront flat-rate **Free** plan ($0).
Drop this folder in as `site/infra/`. `deploy.sh` reads the build from `../dist`.

## What it creates

| Resource | Settings |
| --- | --- |
| Site bucket | Block all public access, SSE-S3, ACLs disabled (`BucketOwnerEnforced`), TLS only and TLS 1.2+, versioned (noncurrent versions expire after 30 days), `RETAIN` |
| Origin Access Control | SigV4 on every origin request. The bucket policy allows `s3:GetObject` only for this distribution (`AWS:SourceArn`). |
| Distribution | `index.html` root, HTTPS redirect, HTTP/2 and HTTP/3, IPv6, `PriceClass_100` |
| Default behavior (`index.html`, `favicon.ico`) | Managed `CachingDisabled` |
| `/assets/*` | Managed `CachingOptimized` (max TTL 1 year), so `Cache-Control: public, max-age=31536000, immutable` from S3 holds |
| Security headers | A viewer-response CloudFront Function on every behavior sets the CSP below, HSTS (`max-age=63072000; includeSubDomains; preload`), `nosniff`, `X-Frame-Options: DENY`, `strict-origin-when-cross-origin`, Permissions-Policy, COOP and CORP `same-origin` |
| `/docs` and `/docs/` | A viewer-request CloudFront Function on the default behavior only rewrites those two URIs to `/index.html`. The query string stays on the request. `/assets/*` and `/api/docs/*` have no viewer-request function. |
| Web ACL | One `CLOUDFRONT`-scope WAFv2 web ACL with one rule: block an IP above 2,000 requests per 5 minutes. The Free plan allows 5 rules. Skipped when `webAclArn` is supplied. |
| Flat-rate plan | `AWS::PricingPlanManager::Subscription`, family `CloudFront`, tier `FREE`, covering the distribution and the web ACL |

The stack is pinned to `us-east-1`. CloudFront only accepts ACM certificates from there, and `CLOUDFRONT`-scope web ACLs live there.

## CloudFront flat-rate Free plan

The plan is declared in the stack, so `cdk deploy` subscribes the distribution. There is no console step.

| Allowance per month | Free plan |
| --- | --- |
| Requests | 1 M |
| Data transfer | 100 GB |
| WAF rules | 5 (this stack uses 1) |
| S3 Standard storage credit | 5 GB |
| Overage charges | none |

Free-plan limits that shaped the design:

- **No custom response headers policy** (Business tier and up). Security headers come from a CloudFront Function instead. Functions are included in the Free plan.
- **No custom cache policy** (Business tier and up). The stack uses the two managed policies.
- **No standard access logs** (Pro tier and up). The log bucket, S3 server access logs and CloudFront logging v2 are gone. CloudWatch metrics from the web ACL and the CloudFront console usage view remain.
- **A web ACL is required** and cannot be shared with another distribution. A supplied `webAclArn` must be unused elsewhere.
- **One apex domain per plan.**
- **Accounts on the AWS Free Tier are not eligible**, and an account may hold 3 Free plans. Check this before the first live deploy.
- The plan cannot be changed through a stack update. To change tier, follow the PricingPlanManager guide, then update the template to match. Cancelling a Free plan takes effect at once, and a subscribed distribution cannot be deleted until the plan is cancelled (CloudFormation deletes the subscription first).

Inputs to have before the first live deploy: the AWS account and CLI profile, and, if the site gets a domain, the domain name and its ACM certificate ARN in `us-east-1`. Without a domain the site uses the `*.cloudfront.net` name and certificate.

Sources: https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/flat-rate-pricing-plan.html and the `AWS::PricingPlanManager::Subscription` CloudFormation reference.

## Content Security Policy

```
default-src 'none'; script-src 'self' 'wasm-unsafe-eval' 'sha256-n4iIYoi/nHkJgQ/VhldJyTtwkuYZY6856o8yYO9pgKo='; style-src 'self'; font-src 'self' data:; img-src 'self'; connect-src 'self'; manifest-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; object-src 'none'; upgrade-insecure-requests
```

- The hash is the inline theme script in `site/index.html` at `77696f5a`. It lives in `config/inline-script-hashes.json`.
- `'wasm-unsafe-eval'` allows `WebAssembly.compile`. Nothing allows inline or eval script.
- Fonts are self-hosted by `@fontsource-variable`. `data:` in `font-src` covers subsets under Vite's 4 KiB inline limit (JetBrains Mono cyrillic-ext is 2,028 B).
- The `site/` SSG emits zero inline `style=` attributes in `dist/index.html`, and the live DOM has zero `[style]` attributes, so strict `style-src 'self'` holds end-to-end without `'unsafe-inline'`.
- `clipboard-write=(self)` keeps the copy buttons working.

### When `site/index.html` changes its inline script

1. `cd site && npm run build`
2. `cd infra && npm run csp:print` and paste the output into `config/inline-script-hashes.json`.
3. Update `test/fixtures/` with the new `index.html` and run `npm test`. The fixture test pins the hash.
4. `npx cdk deploy` before `./deploy.sh`. `deploy.sh` refuses to upload an `index.html` whose hash is not in the config.

## Prerequisites

- Node 20 or later, AWS CLI v2, credentials for the target account (`aws sts get-caller-identity` works).
- One-time: `npx cdk bootstrap aws://<ACCOUNT_ID>/us-east-1`

## Runbook

```bash
cd site/infra
npm ci --ignore-scripts
npm test                      # template, headers function, CSP, deploy.sh, and the docs API
npx cdk synth --quiet         # writes cdk.out/JunebugSite.template.json
npx cdk diff                  # review before every deploy
npx cdk deploy                # creates or updates the stack and subscribes the Free plan

cd .. && npm ci --ignore-scripts && npm run build && cd infra
./deploy.sh                   # assets first, index.html last, then invalidates "/index.html" and "/"
DRY_RUN=1 BUCKET=x DISTRIBUTION_ID=y ./deploy.sh   # print the aws commands only
```

Optional inputs, passed as CDK context:

```bash
npx cdk deploy -c domainName=junebug.example -c certificateArn=arn:aws:acm:us-east-1:<ACCOUNT_ID>:certificate/<ID>
npx cdk deploy -c webAclArn=arn:aws:wafv2:us-east-1:<ACCOUNT_ID>:global/webacl/<NAME>/<ID>
npx cdk deploy -c retainBucket=false   # dev only: bucket is deleted with the stack, no termination protection
```

With a custom domain, point an ALIAS record (Route 53) at the `DistributionDomainName` output. ALIAS queries to CloudFront do not count against the plan's DNS allowance, and a CNAME does.

## Rollback

Old hashed assets stay in the bucket (`deploy.sh` never deletes them unless `PRUNE_ASSETS=1`), so a rollback only swaps `index.html`.

Fast path, restore the previous `index.html` version:

```bash
BUCKET=$(aws cloudformation describe-stacks --stack-name JunebugSite --query "Stacks[0].Outputs[?OutputKey=='BucketName'].OutputValue" --output text)
DIST=$(aws cloudformation describe-stacks --stack-name JunebugSite --query "Stacks[0].Outputs[?OutputKey=='DistributionId'].OutputValue" --output text)
aws s3api list-object-versions --bucket "$BUCKET" --prefix index.html --query "Versions[].[VersionId,LastModified]" --output table
aws s3api copy-object --bucket "$BUCKET" --key index.html --copy-source "$BUCKET/index.html?versionId=<PREVIOUS_ID>" \
  --metadata-directive COPY
aws cloudfront create-invalidation --distribution-id "$DIST" --paths "/index.html" "/"
```

Full path: check out the previous good commit, rebuild `site/`, run `./deploy.sh`.

Infrastructure rollback: revert the commit and `npx cdk deploy`. The bucket is `RETAIN`, so a bad stack change never deletes site data.

## Compliance waivers (cfn-guard `aws-security` rule set)

`validate_cloudformation_template` (cfn-lint, us-east-1) is clean: 0 errors, 0 warnings. The compliance check reports 5 violations, all on the one S3 bucket, all waived:

| Rule | Why it is waived |
| --- | --- |
| `S3_BUCKET_SSL_REQUESTS_ONLY` | False positive. `enforceSSL` emits `"aws:SecureTransport": "false"` (string). The rule only accepts a boolean. Same IAM meaning. |
| `S3_BUCKET_NO_PUBLIC_RW_ACL` | False positive. ACLs are disabled by `BucketOwnerEnforced`. Setting `AccessControl: Private` clears it but cfn-lint then warns W3045 (legacy property). |
| `S3_BUCKET_LOGGING_ENABLED` | Server access logs were dropped with the log bucket. The Free plan has no access logs, the bucket holds a public build, and S3 data events are available in CloudTrail if ever needed. |
| `S3_BUCKET_DEFAULT_LOCK_ENABLED` | Object Lock would block noncurrent-version cleanup and rollbacks by overwrite. Git is the source of truth. |
| `S3_BUCKET_REPLICATION_ENABLED` | The bucket holds a rebuildable build artifact. A rebuild from git replaces cross-region replication. |

## Docs API

The docs grounding API is off unless docs context is set. A synth or deploy without those keys adds the `/docs` rewrite function on the default behavior and no Lambda, table, or API behavior. With the keys set, `JunebugSite` adds one behavior and one `DocsApi` construct.

| Resource | Settings |
| --- | --- |
| Lambda | Node.js 24, arm64, 512 MB, 25 s timeout, reserved concurrency 10, JSON logs, 14-day retention, `OPENUI_TELEMETRY_DISABLED=1` |
| Function URL | `AWS_IAM`, `RESPONSE_STREAM`. CloudFront is the only caller, through an origin access control (SigV4, always) |
| `/api/docs/*` | Managed `CachingDisabled`, managed `AllViewerExceptHostHeader`, GET and HEAD, compress off, read timeout 30 s, same viewer-response security-headers function. A present `Sec-Fetch-Site` other than `same-origin` is 403. A missing header is allowed and stays per-IP limited. |
| DynamoDB | On-demand, partition key `pk`, TTL `expiresAt`, AWS-managed encryption. Point-in-time recovery is off: every item is a counter that expires within 40 days |
| Kill switch | SSM parameter, deployed as `false` |

Context keys. Prices and ceilings are strings on the CLI and numbers after parsing. No docs key means the API is omitted. Any docs key means the model, both prices, and both ceilings are required.

```bash
npx cdk synth \
  -c docsModelId=us.amazon.nova-lite-v1:0 \
  -c docsInputUsdPerMTok=0.06 \
  -c docsOutputUsdPerMTok=0.24 \
  -c docsMonthlyCeilingUsd=50 \
  -c docsDailyCeilingUsd=5
```

Optional: `docsPerIp` (JSON, default `[{"limit":10,"windowSeconds":3600},{"limit":40,"windowSeconds":86400}]`), `docsKillSwitchParameter` (default `/junebug/docs/enabled`), `docsEnabledWidgets` (CSV). The model id and the prices above are placeholders. June picks the real model and the ceilings. There is no API key and no Secrets Manager secret. The Lambda role is the only credential.

### Kill switch

The parameter is created as `false`. Only the exact string `true` serves the model. Anything else, a missing parameter, or an SSM error serves the static fallback. The function caches the value for 30 seconds.

```bash
aws ssm put-parameter --name /junebug/docs/enabled --value true --type String --overwrite
aws ssm put-parameter --name /junebug/docs/enabled --value false --type String --overwrite
```

### Pre-deploy checklist

Do not run these in CI. Confirm them in the account before the first deploy that includes docs context.

1. The account is not on the AWS Free Tier. Flat-rate CloudFront plans exclude it.
2. The Lambda concurrency quota still has 100 unreserved after this function reserves 10 (quota at least 110).
3. Bedrock model access is enabled in us-east-1 for the chosen model, and in the destination regions when the model id is a cross-region profile.
4. A preview request shows `CloudFront-Viewer-Address` on the Lambda event. A missing or invalid address falls back as rate-limited.
5. A preview stream is chunked NDJSON: the first statement arrives before `done`.
6. A direct call to the Function URL without a SigV4 signature returns 403.
7. Flipping the kill switch to `false` stops model calls, and the 11th request from one address in an hour falls back.
8. The Free plan accepts the Lambda Function URL origin. That check is documented by AWS; this repository does not deploy it.
9. CloudFront forwards `Sec-Fetch-Site` to the Lambda Function URL origin. A same-origin browser request to `/api/docs/stream?q=hello` returns 200. `curl -i -H 'Sec-Fetch-Site: cross-site' 'https://<distribution-domain>/api/docs/stream?q=hello'` returns 403 with no Bedrock call.
10. Odd `/docs` URIs normalize as expected. `/docs`, `/docs/`, and `/docs?q=x` return the SPA with its security headers. `/DOCS`, `/docs%2F`, and `//docs` return the S3/OAC 403 or 404, not the SPA.

## Cost

See [docs/cost-estimate.md](docs/cost-estimate.md). CloudFront is $0 on the Free plan. The baseline works out to about $0.04 a month, all S3 requests. The docs API adds nothing until its context is set and the kill switch is `true`. Bedrock spend then stops at `docsMonthlyCeilingUsd`.
