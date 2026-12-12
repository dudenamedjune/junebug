#!/bin/sh
# Build hello and words with `jb build --emit-host swift`, then compile and
# run the Swift host. ABI major 2 is rejected before jb_entry. Stdout must
# match the example's expected.txt.
set -eu
ROOT=$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)
cd "$ROOT"

if ! command -v swiftc >/dev/null 2>&1; then
  if [ -x /opt/swift/usr/bin/swiftc ]; then
    PATH="/opt/swift/usr/bin:$PATH"
    export PATH
  else
    echo "swiftc is not installed. Official Swift for Linux is required." >&2
    exit 1
  fi
fi

if [ -n "${JB:-}" ]; then
  :
elif [ -x "$ROOT/tools/target/release/jb" ]; then
  JB=$ROOT/tools/target/release/jb
else
  if command -v rustup >/dev/null 2>&1; then
    cargo +stable build --release -p jb -p jb-codegen --manifest-path "$ROOT/tools/Cargo.toml"
  else
    cargo build --release -p jb -p jb-codegen --manifest-path "$ROOT/tools/Cargo.toml"
  fi
  JB=$ROOT/tools/target/release/jb
fi

if [ -n "${JB_CODEGEN:-}" ]; then
  CODEGEN=$JB_CODEGEN
elif [ -x "$ROOT/tools/target/release/jb-codegen" ]; then
  CODEGEN=$ROOT/tools/target/release/jb-codegen
else
  if command -v rustup >/dev/null 2>&1; then
    cargo +stable build --release -p jb-codegen --manifest-path "$ROOT/tools/Cargo.toml"
  else
    cargo build --release -p jb-codegen --manifest-path "$ROOT/tools/Cargo.toml"
  fi
  CODEGEN=$ROOT/tools/target/release/jb-codegen
fi

WORK=$(mktemp -d "${TMPDIR:-/tmp}/jb-host-swift.XXXXXX")
fail() {
  echo "$1" >&2
  echo "swift work left at $WORK" >&2
  exit 1
}

echo "swiftc: $(swiftc --version | head -n 1)"
cc -c -O2 -std=c99 -fPIC -o "$WORK/rt.o" "$ROOT/tools/codegen/rt/rt.c"
cc -c -O2 -std=c99 -fPIC -o "$WORK/event_stub.o" "$ROOT/hosts/swift/event_stub.c"

run_one() {
  name=$1
  src=$2
  expected=$3
  "$JB" build "$src" --target native -o "$WORK/$name.exe" --emit-host swift --host-out "$WORK/$name-JunebugHost.swift"
  if ! "$WORK/$name.exe" > "$WORK/$name.exe.out"; then
    fail "swift $name: jb build executable exited $?"
  fi
  if ! cmp -s "$WORK/$name.exe.out" "$expected"; then
    diff -u "$expected" "$WORK/$name.exe.out" >&2 || true
    fail "swift $name: jb build executable stdout mismatch"
  fi

  "$CODEGEN" --target native --opt 2 --debug --emit-ll "$WORK/$name.ll" -o "$WORK/$name.codegen.exe" "$src"
  cc -c -O2 -fno-fast-math -fPIC -o "$WORK/$name.o" "$WORK/$name.ll"
  if ! swiftc -o "$WORK/$name.host" \
    "$WORK/$name-JunebugHost.swift" \
    "$ROOT/hosts/swift/main.swift" \
    "$WORK/$name.o" \
    "$WORK/rt.o" \
    "$WORK/event_stub.o" \
    -Xlinker -lm
  then
    fail "swift $name: swiftc failed"
  fi

  if ! "$WORK/$name.host" --reject-only > "$WORK/$name.reject.out"; then
    fail "swift $name: ABI rejection probe failed"
  fi
  if [ -s "$WORK/$name.reject.out" ]; then
    fail "swift $name: ABI rejection probe wrote stdout before jb_entry"
  fi
  if ! "$WORK/$name.host" > "$WORK/$name.host.out"; then
    fail "swift $name: host exited $?"
  fi
  if ! cmp -s "$WORK/$name.host.out" "$expected"; then
    diff -u "$expected" "$WORK/$name.host.out" >&2 || true
    fail "swift $name: host stdout mismatch"
  fi
  echo "swift $name: $(wc -c < "$WORK/$name.host.out" | tr -d ' ') bytes match ${expected#"$ROOT/"}"
}

run_one hello "$ROOT/examples/01-hello/main.jb" "$ROOT/examples/01-hello/expected.txt"
run_one words "$ROOT/examples/06-words/main.jb" "$ROOT/examples/06-words/expected.txt"
rm -rf "$WORK"
echo "swift: ok"
