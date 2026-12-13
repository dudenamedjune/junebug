#!/usr/bin/env bash
# Deploys a built site/dist to the JunebugSite stack: hashed assets first, index.html last, then invalidate.
# Env: STACK_NAME (JunebugSite), DIST_DIR (../dist), AWS_REGION (us-east-1),
#      BUCKET / DISTRIBUTION_ID (override stack outputs), PRUNE_ASSETS=1 (delete assets not in this build),
#      DRY_RUN=1 (print aws commands instead of running them).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
STACK_NAME="${STACK_NAME:-JunebugSite}"
DIST_DIR="${DIST_DIR:-$SCRIPT_DIR/../dist}"
REGION="${AWS_REGION:-us-east-1}"
IMMUTABLE="public, max-age=31536000, immutable"
NO_CACHE="no-cache, no-store, must-revalidate"

die() { printf 'deploy: %s\n' "$*" >&2; exit 1; }
is_dry_run() { [[ "${DRY_RUN:-0}" == "1" ]]; }
run() { is_dry_run && { printf '+ %s\n' "$*"; return 0; }; "$@"; }

stack_output() {
  aws cloudformation describe-stacks --region "$REGION" --stack-name "$STACK_NAME" \
    --query "Stacks[0].Outputs[?OutputKey=='$1'].OutputValue" --output text
}

[[ -f "$DIST_DIR/index.html" ]] || die "missing $DIST_DIR/index.html. Run 'npm run build' in site/ first."
[[ -d "$DIST_DIR/assets" ]] || die "missing $DIST_DIR/assets."

node "$SCRIPT_DIR/scripts/inline-script-hashes.mjs" check "$DIST_DIR/index.html" \
  || die "index.html inline script changed. Update config/inline-script-hashes.json and run 'npx cdk deploy' first."

BUCKET="${BUCKET:-$(stack_output BucketName)}"
DISTRIBUTION_ID="${DISTRIBUTION_ID:-$(stack_output DistributionId)}"
[[ -n "$BUCKET" && "$BUCKET" != "None" ]] || die "no BucketName output on stack $STACK_NAME."
[[ -n "$DISTRIBUTION_ID" && "$DISTRIBUTION_ID" != "None" ]] || die "no DistributionId output on stack $STACK_NAME."

PRUNE_FLAG=()
[[ "${PRUNE_ASSETS:-0}" == "1" ]] && PRUNE_FLAG=(--delete)

# 1. Content-hashed assets. Old hashes stay unless PRUNE_ASSETS=1, so open tabs keep loading.
run aws s3 sync "$DIST_DIR/assets" "s3://$BUCKET/assets" --region "$REGION" \
  --exclude "*.wasm" --cache-control "$IMMUTABLE" ${PRUNE_FLAG[@]+"${PRUNE_FLAG[@]}"}
run aws s3 sync "$DIST_DIR/assets" "s3://$BUCKET/assets" --region "$REGION" \
  --exclude "*" --include "*.wasm" --content-type "application/wasm" --cache-control "$IMMUTABLE"

# Prove the wasm MIME type before index.html is published, so a wrong Content-Type aborts first.
mapfile -t WASM_FILES < <(cd "$DIST_DIR" && find assets -name '*.wasm' -print | LC_ALL=C sort)
for WASM_KEY in "${WASM_FILES[@]}"; do
  if is_dry_run; then
    printf '+ aws s3api head-object --region %s --bucket %s --key %s --query ContentType --output text\n' \
      "$REGION" "$BUCKET" "$WASM_KEY"
    continue
  fi
  WASM_TYPE="$(aws s3api head-object --region "$REGION" --bucket "$BUCKET" --key "$WASM_KEY" --query ContentType --output text)"
  [[ "$WASM_TYPE" == "application/wasm" ]] || die "$WASM_KEY has Content-Type $WASM_TYPE"
done

# 2. Root files other than index.html (favicon.ico and friends). Source maps and dotfiles stay local.
run aws s3 sync "$DIST_DIR" "s3://$BUCKET" --region "$REGION" \
  --exclude "assets/*" --exclude "index.html" --exclude "*.map" --exclude ".*" --cache-control "$NO_CACHE"

# 3. index.html last, so it never points at assets that are not uploaded yet.
run aws s3 cp "$DIST_DIR/index.html" "s3://$BUCKET/index.html" --region "$REGION" \
  --content-type "text/html; charset=utf-8" --cache-control "$NO_CACHE"

# 4. Invalidate the entry points.
run aws cloudfront create-invalidation --distribution-id "$DISTRIBUTION_ID" --paths "/index.html" "/"

[[ "${#WASM_FILES[@]}" -eq 0 ]] && { echo "deploy: no .wasm in this build"; exit 0; }
echo "deploy: done. ${#WASM_FILES[@]} wasm module(s) verified as application/wasm."
