#!/bin/sh
# AddressSanitizer, LeakSanitizer, and UndefinedBehaviorSanitizer.
# Covers the C99 ABI host, the C runtime, and native junebug binaries
# on success, failure, and trap paths.
set -eu
ROOT=$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)
cd "$ROOT"
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-stable}"
BUILD="$ROOT/hosts/stress/build"
RT="$ROOT/tools/codegen/rt"
mkdir -p "$BUILD"

export ASAN_OPTIONS="${ASAN_OPTIONS:-detect_leaks=1:halt_on_error=1:abort_on_error=1}"
export UBSAN_OPTIONS="${UBSAN_OPTIONS:-halt_on_error=1:abort_on_error=1:print_stacktrace=1}"
export LSAN_OPTIONS="${LSAN_OPTIONS:-exitcode=23}"
if [ -x /usr/bin/llvm-symbolizer-18 ]; then
  export ASAN_SYMBOLIZER_PATH=/usr/bin/llvm-symbolizer-18
elif [ -x /usr/lib/llvm-18/bin/llvm-symbolizer ]; then
  export ASAN_SYMBOLIZER_PATH=/usr/lib/llvm-18/bin/llvm-symbolizer
fi

SAN_FLAGS="-O1 -g -fno-omit-frame-pointer -fno-fast-math -fsanitize=address,undefined -fno-sanitize-recover=undefined"

echo "asan: build jb-codegen"
cargo build --release -p jb-codegen --manifest-path "$ROOT/tools/Cargo.toml"
CODEGEN="$ROOT/tools/target/release/jb-codegen"

echo "asan: C99 ABI host"
clang -std=c99 -Wall -Wextra -Werror $SAN_FLAGS -o "$BUILD/abi_host" "$ROOT/hosts/stress/c/abi_host.c"
"$BUILD/abi_host"

echo "asan: C runtime smoke"
clang -std=c99 -Wall -Wextra $SAN_FLAGS -o "$BUILD/rt_smoke" "$ROOT/hosts/stress/c/rt_smoke.c" "$RT/rt.c" -lm
"$BUILD/rt_smoke"

compile_jb() {
  src=$1
  name=$2
  entry=$3
  ll="$BUILD/$name.ll"
  "$CODEGEN" --target native --opt 2 --emit-ll "$ll" -o "$BUILD/$name.raw" "$src"
  defs=""
  if grep -q '@jb_rt_emit_state' "$ll"; then
    defs="$defs -DJB_LINK_STATE"
  fi
  if grep -q '@jb_rt_event\|@jb_store_dispatch' "$ll"; then
    defs="$defs -DJB_LINK_EVENT"
  fi
  if grep -q '@jb_store_dispatch' "$ll"; then
    defs="$defs -DJB_HAS_STORE"
  fi
  # shellcheck is not required; defs is a controlled flag list.
  clang -std=c99 $SAN_FLAGS $defs -o "$BUILD/$name" "$ll" "$RT/rt.c" "$entry" -lm
}

run_expect() {
  want=$1
  bin=$2
  times=$3
  label=$4
  n=0
  while [ "$n" -lt "$times" ]; do
    out="$BUILD/$label.out"
    err="$BUILD/$label.err"
    set +e
    "$bin" >"$out" 2>"$err"
    st=$?
    set -e
    if [ "$st" -ne "$want" ]; then
      echo "asan: $label exit $st want $want" >&2
      cat "$err" >&2
      exit 1
    fi
    if grep -E 'ERROR: AddressSanitizer|ERROR: LeakSanitizer|runtime error:' "$err" >/dev/null; then
      echo "asan: $label sanitizer diagnostic" >&2
      cat "$err" >&2
      exit 1
    fi
    n=$((n + 1))
  done
}

echo "asan: native junebug binaries"
compile_jb "$ROOT/examples/01-hello/main.jb" hello "$RT/entry.c"
compile_jb "$ROOT/examples/06-words/main.jb" words "$RT/entry.c"
compile_jb "$ROOT/hosts/stress/programs/divzero.jb" divzero "$RT/entry.c"
compile_jb "$ROOT/hosts/stress/programs/overflow.jb" overflow "$RT/entry.c"
compile_jb "$ROOT/hosts/stress/programs/fail.jb" fail "$RT/entry.c"
compile_jb "$ROOT/hosts/stress/programs/kept.jb" kept "$RT/entry.c"
compile_jb "$ROOT/examples/01-hello/main.jb" hello_repeat "$ROOT/hosts/stress/c/repeat_entry.c"
compile_jb "$ROOT/examples/06-words/main.jb" words_repeat "$ROOT/hosts/stress/c/repeat_entry.c"

run_expect 0 "$BUILD/hello" 20 hello
run_expect 0 "$BUILD/words" 20 words
run_expect 70 "$BUILD/divzero" 20 divzero
run_expect 70 "$BUILD/overflow" 20 overflow
run_expect 1 "$BUILD/fail" 20 fail
run_expect 70 "$BUILD/kept" 20 kept
run_expect 0 "$BUILD/hello_repeat" 1 hello_repeat
run_expect 0 "$BUILD/words_repeat" 1 words_repeat

printf 'hello, world\n' >"$BUILD/hello.exp"
cmp -s "$BUILD/hello.exp" "$BUILD/hello.out" || {
  echo "asan: hello stdout mismatch" >&2
  exit 1
}
printf '5 distinct words\nthe x3, and x2\n' >"$BUILD/words.exp"
cmp -s "$BUILD/words.exp" "$BUILD/words.out" || {
  echo "asan: words stdout mismatch" >&2
  exit 1
}
printf 'nope' >"$BUILD/fail.exp"
cmp -s "$BUILD/fail.exp" "$BUILD/fail.err" || {
  echo "asan: fail stderr mismatch" >&2
  cat "$BUILD/fail.err" >&2
  exit 1
}
printf 'ok\n' >"$BUILD/kept.exp"
cmp -s "$BUILD/kept.exp" "$BUILD/kept.out" || {
  echo "asan: kept stdout mismatch" >&2
  exit 1
}
if ! grep -q 'JB5003' "$BUILD/divzero.err"; then
  echo "asan: divzero missing JB5003" >&2
  exit 1
fi
if ! grep -q 'JB5001' "$BUILD/overflow.err"; then
  echo "asan: overflow missing JB5001" >&2
  exit 1
fi
if ! grep -q 'JB5003' "$BUILD/kept.err"; then
  echo "asan: kept missing JB5003" >&2
  exit 1
fi
hello_lines=$(wc -l <"$BUILD/hello_repeat.out")
words_lines=$(wc -l <"$BUILD/words_repeat.out")
if [ "$hello_lines" -ne 100 ]; then
  echo "asan: hello repeat lines $hello_lines" >&2
  exit 1
fi
if [ "$words_lines" -ne 200 ]; then
  echo "asan: words repeat lines $words_lines" >&2
  exit 1
fi

echo "asan abi_host=pass rt_smoke=pass hello_runs=20 words_runs=20 divzero_runs=20 overflow_runs=20 fail_runs=20 kept_runs=20 hello_repeat=100 words_repeat=100 leaks=0 ubsan=0"
