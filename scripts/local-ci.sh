#!/bin/sh
# Local CI gate while GitHub Actions is unavailable.
# Run from anywhere; uses the repo's .venv when present so nested `python3`
# calls in the conformance runner see the same packages.
set -u

ROOT=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT"

if [ -x "$ROOT/.venv/bin/python" ]; then
  PY="$ROOT/.venv/bin/python"
  PATH="$ROOT/.venv/bin:$PATH"
  export PATH
else
  PY=python3
fi

status=0

run() {
  echo "== $*"
  "$@"
  code=$?
  if [ "$code" -ne 0 ]; then
    status=1
  fi
}

skip() {
  echo "== skip: $*"
}

run cargo build --manifest-path tools/Cargo.toml
run "$PY" tools/conformance.py
run "$PY" tools/build_spec.py --check

case "$(uname -s)-$(uname -m)" in
  Linux-x86_64)
    run cargo test --manifest-path tools/Cargo.toml --no-fail-fast
    run sh hosts/verify-all.sh
    ;;
  *)
    host="$(uname -s) $(uname -m)"
    skip "cargo test codegen targets: need x86_64 Linux clang and wasm-objdump (host: $host)"
    skip "hosts/verify-all.sh: the c and python reference hosts need x86_64-pc-linux-gnu (host: $host)"
    ;;
esac

if [ "$status" -eq 0 ]; then
  echo "local-ci: available checks passed"
else
  echo "local-ci: failed"
fi
exit "$status"
