#!/bin/sh
# Full production-hardening suite: fuzz soak, ASan/LSan/UBSan, ABI v1 host stress.
set -eu
ROOT=$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)
cd "$ROOT"
echo "junebug stress root=$ROOT"
sh "$ROOT/tools/fuzz/run-soak.sh"
sh "$ROOT/hosts/stress/asan.sh"
sh "$ROOT/hosts/stress/wasm-stress.sh"
echo "junebug stress: all stages passed"
