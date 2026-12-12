#!/bin/sh
# Build hello and words with `jb build --emit-host kt`, then compile and run
# the Kotlin/JVM host. ABI major 2 is rejected before jb_entry. Stdout must
# match the example's expected.txt.
set -eu
ROOT=$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)
cd "$ROOT"

if ! command -v kotlinc >/dev/null 2>&1; then
  if [ -x /opt/kotlinc/bin/kotlinc ]; then
    PATH="/opt/kotlinc/bin:$PATH"
    export PATH
  else
    echo "kotlinc is not installed. A Kotlin/JVM compiler is required." >&2
    exit 1
  fi
fi
if ! command -v java >/dev/null 2>&1; then
  echo "java is not installed. OpenJDK is required." >&2
  exit 1
fi

KOTLIN_HOME=$(CDPATH= cd -- "$(dirname "$(command -v kotlinc)")/.." && pwd)
STDLIB=$KOTLIN_HOME/lib/kotlin-stdlib.jar
if [ ! -f "$STDLIB" ]; then
  echo "kotlin stdlib not found next to kotlinc ($STDLIB)" >&2
  exit 1
fi

if [ -z "${JAVA_HOME:-}" ]; then
  if [ -d /usr/lib/jvm/java-21-openjdk-amd64 ]; then
    JAVA_HOME=/usr/lib/jvm/java-21-openjdk-amd64
  else
    JAVA_HOME=$(dirname "$(dirname "$(readlink -f "$(command -v java)")")")
  fi
  export JAVA_HOME
fi
if [ ! -f "$JAVA_HOME/include/jni.h" ]; then
  echo "jni.h not found under JAVA_HOME=$JAVA_HOME" >&2
  exit 1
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

WORK=$(mktemp -d "${TMPDIR:-/tmp}/jb-host-kotlin.XXXXXX")
fail() {
  echo "$1" >&2
  echo "kotlin work left at $WORK" >&2
  exit 1
}

echo "kotlinc: $(kotlinc -version 2>&1)"
echo "java: $(java -version 2>&1 | head -n 1)"
cc -c -O2 -std=c99 -fPIC -o "$WORK/rt.o" "$ROOT/tools/codegen/rt/rt.c"
cc -c -O2 -std=c99 -fPIC -I"$JAVA_HOME/include" -I"$JAVA_HOME/include/linux" -o "$WORK/jni.o" "$ROOT/hosts/kotlin/jni.c"

run_one() {
  name=$1
  src=$2
  expected=$3
  "$JB" build "$src" --target native -o "$WORK/$name.exe" --emit-host kt --host-out "$WORK/$name-JunebugHost.kt"
  if ! "$WORK/$name.exe" > "$WORK/$name.exe.out"; then
    fail "kotlin $name: jb build executable exited $?"
  fi
  if ! cmp -s "$WORK/$name.exe.out" "$expected"; then
    diff -u "$expected" "$WORK/$name.exe.out" >&2 || true
    fail "kotlin $name: jb build executable stdout mismatch"
  fi

  "$CODEGEN" --target native --opt 2 --debug --emit-ll "$WORK/$name.ll" -o "$WORK/$name.codegen.exe" "$src"
  cc -c -O2 -fno-fast-math -fPIC -o "$WORK/$name.o" "$WORK/$name.ll"
  cc -shared -fPIC -o "$WORK/lib$name.so" "$WORK/$name.o" "$WORK/rt.o" "$WORK/jni.o" -lm

  if ! kotlinc "$WORK/$name-JunebugHost.kt" "$ROOT/hosts/kotlin/Main.kt" -d "$WORK/$name-classes"; then
    fail "kotlin $name: kotlinc failed"
  fi
  cp="$WORK/$name-classes:$STDLIB"
  if ! java -cp "$cp" MainKt --reject-only > "$WORK/$name.reject.out"; then
    fail "kotlin $name: ABI rejection probe failed"
  fi
  if [ -s "$WORK/$name.reject.out" ]; then
    fail "kotlin $name: ABI rejection probe wrote stdout before jb_entry"
  fi
  if ! java -cp "$cp" MainKt "$WORK/lib$name.so" > "$WORK/$name.host.out"; then
    fail "kotlin $name: host exited $?"
  fi
  if ! cmp -s "$WORK/$name.host.out" "$expected"; then
    diff -u "$expected" "$WORK/$name.host.out" >&2 || true
    fail "kotlin $name: host stdout mismatch"
  fi
  echo "kotlin $name: $(wc -c < "$WORK/$name.host.out" | tr -d ' ') bytes match ${expected#"$ROOT/"}"
}

run_one hello "$ROOT/examples/01-hello/main.jb" "$ROOT/examples/01-hello/expected.txt"
run_one words "$ROOT/examples/06-words/main.jb" "$ROOT/examples/06-words/expected.txt"
rm -rf "$WORK"
echo "kotlin: ok"
