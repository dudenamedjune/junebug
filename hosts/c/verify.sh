#!/bin/sh
# Link hosts/c/main.c against native artifacts and run them.
set -eu
ROOT=$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)
cd "$ROOT"

if [ -n "${JB_CODEGEN:-}" ]; then
  CODEGEN=$JB_CODEGEN
elif [ -x "$ROOT/tools/target/release/jb-codegen" ]; then
  CODEGEN=$ROOT/tools/target/release/jb-codegen
else
  cargo build --release -p jb-codegen --manifest-path "$ROOT/tools/Cargo.toml"
  CODEGEN=$ROOT/tools/target/release/jb-codegen
fi

WORK=$(mktemp -d "${TMPDIR:-/tmp}/jb-host-c.XXXXXX")
fail() {
  echo "$1" >&2
  echo "c work left at $WORK" >&2
  exit 1
}

echo "c compile: cc -std=c99 -Wall -Wextra -Werror -I tools/codegen/proof -c hosts/c/main.c"
cc -std=c99 -Wall -Wextra -Werror -I "$ROOT/tools/codegen/proof" -c -o "$WORK/main.o" "$ROOT/hosts/c/main.c"

"$CODEGEN" --target native --opt 2 --debug --emit-ll "$WORK/hello.ll" -o "$WORK/hello.exe" \
  "$ROOT/examples/01-hello/main.jb"
cc -c -O2 -fno-fast-math -fPIE -o "$WORK/hello.o" "$WORK/hello.ll"
cc -c -O2 -std=c99 -fPIE -o "$WORK/rt.o" "$ROOT/tools/codegen/rt/rt.c"
cc -o "$WORK/host-hello" "$WORK/main.o" "$WORK/hello.o" "$WORK/rt.o" -lm
if ! "$WORK/host-hello" > "$WORK/hello.out"; then
  fail "c hello exited $?"
fi
if ! cmp -s "$WORK/hello.out" "$ROOT/examples/01-hello/expected.txt"; then
  diff -u "$ROOT/examples/01-hello/expected.txt" "$WORK/hello.out" >&2 || true
  fail "c hello stdout mismatch"
fi
echo "c hello: $(wc -c < "$WORK/hello.out" | tr -d ' ') bytes match examples/01-hello/expected.txt"

"$CODEGEN" --target native --opt 2 --debug --emit-ll "$WORK/pq.ll" -o "$WORK/pq.exe" \
  "$ROOT/tools/codegen/proof/pq.jb"
cc -c -O2 -fno-fast-math -fPIE -o "$WORK/pq.o" "$WORK/pq.ll"
cc -c -O2 -std=c99 -fPIE -DJB_LINK_CRYPTO -o "$WORK/rtpq.o" "$ROOT/tools/codegen/rt/rt.c"
ARCHIVE=$(find "$ROOT/tools/rt-crypto/target" -type f -name libjb_rt_crypto.a -path '*x86_64-unknown-linux-gnu*' | head -n 1)
if [ -z "$ARCHIVE" ]; then
  fail "missing libjb_rt_crypto.a after jb-codegen linked pq.jb"
fi
cc -o "$WORK/host-pq" "$WORK/main.o" "$WORK/pq.o" "$WORK/rtpq.o" "$ARCHIVE" -lm -ldl -lpthread
printf 'pq ok\n' > "$WORK/pq.expected"
if ! "$WORK/host-pq" > "$WORK/pq.out"; then
  fail "c pq exited $?"
fi
if ! cmp -s "$WORK/pq.out" "$WORK/pq.expected"; then
  diff -u "$WORK/pq.expected" "$WORK/pq.out" >&2 || true
  fail "c pq stdout mismatch"
fi
echo "c pq: $(wc -c < "$WORK/pq.out" | tr -d ' ') bytes match pq ok"
rm -rf "$WORK"
echo "c: ok"
