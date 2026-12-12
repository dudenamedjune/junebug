#!/bin/sh
# Lexer, parser, and type-checker soak.
# cargo-fuzz / libFuzzer are not required. This host is stable Rust, so the
# runner is tools/fuzz/src/soak.rs (deterministic xorshift plus a second seed).
set -eu
ROOT=$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)
cd "$ROOT"
# tools/rust-toolchain.toml selects stable. Cargo only sees it from a
# directory under tools/, so pin the toolchain for a repo-root invocation.
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-stable}"

cargo build --release --manifest-path "$ROOT/tools/fuzz/Cargo.toml" --bin jb-fuzz-soak
BIN="$ROOT/tools/fuzz/target/release/jb-fuzz-soak"

echo "fuzz phase=deterministic"
"$BIN" --inputs 100000 --seed 0x5eed0001 --label deterministic

RAND=$(od -An -N8 -tx8 /dev/urandom | tr -d ' \n')
if [ -z "$RAND" ]; then
  RAND=a11ce5
fi
echo "fuzz phase=randomized seed=0x$RAND"
"$BIN" --inputs 25000 --seed "0x$RAND" --label randomized
