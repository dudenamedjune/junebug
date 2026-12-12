#!/bin/sh
# Build browser-ABI wasm modules and run the multi-module Node stress harness.
set -eu
ROOT=$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)
cd "$ROOT"
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-stable}"
BUILD="$ROOT/hosts/stress/build"
mkdir -p "$BUILD"

if [ -x /usr/bin/wasm-ld-18 ]; then
  export JB_WASM_LD=/usr/bin/wasm-ld-18
elif [ -x /usr/lib/llvm-18/bin/wasm-ld ]; then
  export JB_WASM_LD=/usr/lib/llvm-18/bin/wasm-ld
fi

cargo build --release -p jb-codegen --manifest-path "$ROOT/tools/Cargo.toml"
CODEGEN="$ROOT/tools/target/release/jb-codegen"

build_wasm() {
  name=$1
  src=$2
  echo "wasm: $name"
  "$CODEGEN" --target wasm32-unknown-unknown --opt 2 -o "$BUILD/$name.wasm" "$src"
}

build_wasm 01-hello "$ROOT/examples/01-hello/main.jb"
build_wasm 06-words "$ROOT/examples/06-words/main.jb"
build_wasm divzero "$ROOT/hosts/stress/programs/divzero.jb"
build_wasm overflow "$ROOT/hosts/stress/programs/overflow.jb"

if [ -f "$ROOT/tools/codegen/proof/pq.jb" ]; then
  echo "wasm: pq (optional)"
  if ! rustup target list --installed 2>/dev/null | grep -q '^wasm32-unknown-unknown$'; then
    if command -v timeout >/dev/null 2>&1; then
      timeout 180 rustup target add wasm32-unknown-unknown || true
    else
      rustup target add wasm32-unknown-unknown || true
    fi
  fi
  set +e
  if command -v timeout >/dev/null 2>&1; then
    timeout 240 "$CODEGEN" --target wasm32-unknown-unknown --opt 2 -o "$BUILD/pq.wasm" "$ROOT/tools/codegen/proof/pq.jb" >"$BUILD/pq.log" 2>&1
  else
    "$CODEGEN" --target wasm32-unknown-unknown --opt 2 -o "$BUILD/pq.wasm" "$ROOT/tools/codegen/proof/pq.jb" >"$BUILD/pq.log" 2>&1
  fi
  pq_st=$?
  set -e
  if [ "$pq_st" -ne 0 ]; then
    echo "wasm: pq skipped (build status $pq_st)"
    rm -f "$BUILD/pq.wasm"
  else
    echo "wasm: pq built"
  fi
fi

node --expose-gc "$ROOT/hosts/stress/abi-stress.mjs" "$BUILD"
