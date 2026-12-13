#!/usr/bin/env bash
# Compile browser demos with jb and record raw and gzip sizes.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
site="$root/site"
generated="$site/src/generated"
wasm_dir="$site/src/wasm"
host_dts="$generated/junebug-host.d.ts"
metrics="$generated/wasm-metrics.json"

read_demos() {
  cat <<'EOF'
01-hello examples/01-hello/main.jb
06-words examples/06-words/main.jb
05-counter site/demos/counter-store.jb
pq-browser site/demos/pq-browser.jb
EOF
}

require_clang() {
  if ! command -v clang >/dev/null 2>&1; then
    echo "blocker: clang is not on PATH. Install the clang package." >&2
    exit 1
  fi
  local machine
  machine=$(clang -dumpmachine)
  if [[ "$machine" != "x86_64-pc-linux-gnu" ]]; then
    echo "blocker: clang -dumpmachine printed ${machine}. The browser link needs x86_64-pc-linux-gnu." >&2
    exit 1
  fi
  echo "clang $(clang --version | head -n 1) (${machine})"
}

find_wasm_ld() {
  if [[ -n "${JB_WASM_LD:-}" && -x "${JB_WASM_LD}" ]]; then
    printf '%s\n' "$JB_WASM_LD"
    return
  fi
  local candidate
  for candidate in \
    /usr/bin/wasm-ld \
    /usr/bin/wasm-ld-18 \
    /usr/lib/llvm-18/bin/wasm-ld \
    /usr/lib/llvm-18/bin/ld.lld
  do
    if [[ -x "$candidate" ]]; then
      printf '%s\n' "$candidate"
      return
    fi
  done
  printf '\n'
}

ensure_wasm_ld() {
  local found
  found=$(find_wasm_ld)
  if [[ -n "$found" ]]; then
    printf '%s\n' "$found"
    return
  fi
  if ! command -v sudo >/dev/null 2>&1 || ! command -v apt-get >/dev/null 2>&1; then
    echo "blocker: wasm-ld was not found. Install lld-18 or set JB_WASM_LD to wasm-ld." >&2
    exit 1
  fi
  sudo apt-get update
  sudo apt-get install -y lld-18
  found=$(find_wasm_ld)
  if [[ -z "$found" ]]; then
    echo "blocker: lld-18 installed but wasm-ld is still missing. Looked for /usr/bin/wasm-ld, /usr/bin/wasm-ld-18, and /usr/lib/llvm-18/bin/wasm-ld." >&2
    exit 1
  fi
  printf '%s\n' "$found"
}

ensure_wasm_target() {
  if ! command -v rustup >/dev/null 2>&1; then
    echo "blocker: rustup is not on PATH, so the wasm32-unknown-unknown crypto archive cannot be built." >&2
    exit 1
  fi
  if (cd "$root/tools" && rustup target list --installed | grep -qx 'wasm32-unknown-unknown'); then
    return
  fi
  (cd "$root/tools" && rustup target add wasm32-unknown-unknown)
}

build_jb() {
  if ! command -v cargo >/dev/null 2>&1; then
    echo "blocker: cargo is not on PATH." >&2
    exit 1
  fi
  (cd "$root/tools" && cargo build --release -p jb)
  local bin="$root/tools/target/release/jb"
  if [[ ! -x "$bin" ]]; then
    echo "blocker: cargo did not write ${bin}." >&2
    exit 1
  fi
  printf '%s\n' "$bin"
}

compile_demos() {
  local jb="$1"
  local id source out
  while read -r id source; do
    if [[ -z "$id" ]]; then
      continue
    fi
    out="$wasm_dir/${id}.wasm"
    echo "jb build ${source} --target browser --emit-host ts -o ${out}"
    "$jb" build "$root/$source" --target browser --emit-host ts --host-out "$host_dts" -o "$out"
    if [[ ! -s "$out" ]]; then
      echo "blocker: ${out} was not written." >&2
      exit 1
    fi
  done < <(read_demos)
}

check_abi() {
  if ! grep -q 'export const JB_HOST_ABI_MAJOR: 2;' "$host_dts"; then
    echo "blocker: ${host_dts} does not declare JB_HOST_ABI_MAJOR as 2." >&2
    exit 1
  fi
  if ! grep -q 'export const JB_HOST_ABI_MINOR: 0;' "$host_dts"; then
    echo "blocker: ${host_dts} does not declare JB_HOST_ABI_MINOR as 0." >&2
    exit 1
  fi
  echo "verified JB_HOST_ABI_MAJOR 2 and JB_HOST_ABI_MINOR 0"
}

stamp_abi() {
  node --experimental-strip-types --input-type=module - "$site" "$wasm_dir" <<'EOF'
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const site = process.argv[2];
const wasmDir = process.argv[3];
const abiMod = await import(pathToFileURL(join(site, "src/host/abi.ts")).href);
const { readModuleAbi, withAbiSection } = abiMod;
const names = readdirSync(wasmDir).filter((name) => name.endsWith(".wasm"));
for (const name of names) {
  const path = join(wasmDir, name);
  const stamped = withAbiSection(new Uint8Array(readFileSync(path)), 2, 0);
  writeFileSync(path, stamped);
  const abi = readModuleAbi(stamped);
  if (abi?.major !== 2 || abi?.minor !== 0) {
    throw new Error(`${name} stamped as ${abi?.major}.${abi?.minor}`);
  }
  process.stdout.write(`stamped ${name} ABI 2.0\n`);
}
EOF
}

write_metrics() {
  mapfile -t demo_lines < <(read_demos)
  node --input-type=module - "$metrics" "$wasm_dir" "${demo_lines[@]}" <<'EOF'
import { readFileSync, writeFileSync } from "node:fs";
import { gzipSync } from "node:zlib";

const metricsPath = process.argv[2];
const wasmDir = process.argv[3];
const lines = process.argv.slice(4).filter((line) => line.length > 0);
const demos = lines.map((line) => {
  const [id, source] = line.split(" ");
  const bytes = readFileSync(`${wasmDir}/${id}.wasm`);
  return {
    id,
    source,
    wasmPath: `src/wasm/${id}.wasm`,
    rawBytes: bytes.byteLength,
    gzipBytes: gzipSync(bytes).byteLength,
  };
});
const body = { abi: { major: 2, minor: 0 }, demos };
writeFileSync(metricsPath, `${JSON.stringify(body, null, 2)}\n`);
for (const demo of demos) {
  process.stdout.write(`${demo.id} raw ${demo.rawBytes} gzip ${demo.gzipBytes}\n`);
}
EOF
}

require_clang
wasm_ld=$(ensure_wasm_ld)
echo "wasm-ld ${wasm_ld}"
export JB_WASM_LD="$wasm_ld"
ensure_wasm_target
jb=$(build_jb)
echo "jb ${jb}"
mkdir -p "$generated" "$wasm_dir"
compile_demos "$jb"
check_abi
stamp_abi
write_metrics
echo "wrote ${metrics}"
