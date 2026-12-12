#!/usr/bin/env bash
# Build a local Junebug release archive.
#
# Writes dist/junebug-<version>-<target>.tar.gz and dist/SHA256SUMS.
# The archive contains the release binaries, editors/cursor/junebug-<version>.vsix,
# and manifest.json (version, target triple, commit SHA, file list).
#
# --sign signs those manifest bytes with jb-pkg (ML-DSA-65 package signature,
# SLH-DSA-SHAKE-256s release cert) and verifies them. Signature bytes are
# randomized by jb-pkg, so they stay beside the archive and are not part of
# the reproducible tarball or SHA256SUMS.
#
# Local files only. This script does not upload to Homebrew, npm, crates.io,
# GitHub Releases, or any extension marketplace.

set -euo pipefail

export LC_ALL=C
export TZ=UTC

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)

die() {
  echo "bundle.sh: $*" >&2
  exit 1
}

usage() {
  cat <<'EOF'
usage: bundle.sh [--dist DIR] [--version X.Y.Z] [--target TRIPLE]
                 [--vsix FILE] [--sign] [--allow-dirty]

  --dist DIR       output directory (default: <repo>/dist)
  --version X.Y.Z  release version (default: first version in CHANGELOG.md)
  --target TRIPLE  cargo target triple (default: host triple of +stable)
  --vsix FILE      extension to store as editors/cursor/junebug-<version>.vsix
                   (default: editors/cursor/junebug-<version>.vsix)
  --sign           sign manifest.json with jb-pkg and verify the signature
  --allow-dirty    bundle even when the worktree has uncommitted changes

Required binaries after the release build: jb-fmt, jb-lsp, jb-pkg, jb-codegen.
The jb driver is included when that build produced it.
EOF
}

version_from_changelog() {
  local version
  version=$(awk '
    /^## [0-9]+\.[0-9]+\.[0-9]+/ {
      sub(/^## /, "")
      sub(/[^0-9.].*/, "")
      print
      exit
    }
  ' "$ROOT/CHANGELOG.md")
  [[ -n "$version" ]] || die "could not read a version from CHANGELOG.md"
  printf '%s\n' "$version"
}

host_triple() {
  local triple
  if triple=$(rustc +stable --print host-tuple 2>/dev/null) && [[ -n "$triple" ]]; then
    printf '%s\n' "$triple"
    return
  fi
  rustc +stable -vV | awk '/^host: / { print $2; exit }'
}

dist=""
version=""
explicit_target=""
vsix_src=""
sign=0
allow_dirty=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    -h|--help)
      usage
      exit 0
      ;;
    --dist)
      [[ $# -ge 2 && -n "${2:-}" ]] || die "--dist needs a directory"
      dist=$2
      shift 2
      ;;
    --version)
      [[ $# -ge 2 && -n "${2:-}" ]] || die "--version needs X.Y.Z"
      version=$2
      shift 2
      ;;
    --target)
      [[ $# -ge 2 && -n "${2:-}" ]] || die "--target needs a triple"
      explicit_target=$2
      shift 2
      ;;
    --vsix)
      [[ $# -ge 2 && -n "${2:-}" ]] || die "--vsix needs a file"
      vsix_src=$2
      shift 2
      ;;
    --sign)
      sign=1
      shift
      ;;
    --allow-dirty)
      allow_dirty=1
      shift
      ;;
    *)
      die "unknown argument: $1"
      ;;
  esac
done

if [[ -z "$version" ]]; then
  version=$(version_from_changelog)
fi
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "version must be major.minor.patch, not ${version}"
if [[ -n "$explicit_target" ]]; then
  [[ "$explicit_target" =~ ^[A-Za-z0-9._-]+$ ]] || die "target triple has unexpected characters"
fi

commit=$(git -C "$ROOT" rev-parse HEAD)
[[ "$commit" =~ ^[0-9a-f]{40}$ ]] || die "commit SHA is not 40 hex characters"
if [[ -n "$(git -C "$ROOT" status --porcelain)" ]]; then
  if [[ "$allow_dirty" -eq 0 ]]; then
    die "worktree is dirty; commit the changes or pass --allow-dirty"
  fi
  dirty=true
else
  dirty=false
fi

if [[ -z "$dist" ]]; then
  dist="$ROOT/dist"
fi
mkdir -p "$dist"
dist=$(cd "$dist" && pwd)

tar_version=$(tar --version || true)
[[ "$tar_version" == *"GNU tar"* ]] || die "GNU tar is required to build a reproducible archive"

keydir=""
work=$(mktemp -d)
cleanup() {
  rm -rf "$work"
  if [[ -n "$keydir" ]]; then
    rm -rf "$keydir"
  fi
}
trap cleanup EXIT

echo "cargo: cargo +stable build --release --manifest-path tools/Cargo.toml"
cargo_log="$work/cargo.log"
cargo_cmd=(cargo +stable build --release --manifest-path "$ROOT/tools/Cargo.toml")
if [[ -n "$explicit_target" ]]; then
  cargo_cmd+=(--target "$explicit_target")
fi
if ! (cd "$ROOT" && CARGO_TERM_COLOR=never "${cargo_cmd[@]}") >"$cargo_log" 2>&1; then
  tail -n 80 "$cargo_log" >&2
  die "cargo build failed"
fi

if [[ -n "$explicit_target" ]]; then
  target=$explicit_target
else
  target=$(host_triple)
  [[ -n "$target" ]] || die "could not determine the host triple"
fi
[[ "$target" =~ ^[A-Za-z0-9._-]+$ ]] || die "target triple has unexpected characters"

target_root=${CARGO_TARGET_DIR:-$ROOT/tools/target}
if [[ -n "$explicit_target" ]]; then
  bin_dir="$target_root/$explicit_target/release"
else
  bin_dir="$target_root/release"
fi
[[ -d "$bin_dir" ]] || die "missing build directory $bin_dir"

rustc_version=$(rustc +stable --version)
echo "rustc: $rustc_version"
echo "version: $version"
echo "target: $target"
echo "commit: $commit"
echo "dirty: $dirty"

required=(jb-fmt jb-lsp jb-pkg jb-codegen)
optional=(jb)
staged=()
for name in "${optional[@]}" "${required[@]}"; do
  path="$bin_dir/$name"
  if [[ -f "$path" && -x "$path" ]]; then
    staged+=("$name")
    echo "tool: $name"
  else
    case "$name" in
      jb)
        echo "bundle.sh: optional tool not built: jb" >&2
        ;;
      *)
        die "missing release binary $path"
        ;;
    esac
  fi
done
[[ ${#staged[@]} -gt 0 ]] || die "no release binaries were built"

vsix_name="junebug-${version}.vsix"
if [[ -z "$vsix_src" ]]; then
  vsix_src="$ROOT/editors/cursor/$vsix_name"
fi
[[ -f "$vsix_src" ]] || die "missing Cursor extension $vsix_src"

archive_name="junebug-${version}-${target}"
stage="$work/$archive_name"
mkdir -p "$stage/bin" "$stage/editors/cursor"
for name in "${staged[@]}"; do
  install -m 0755 "$bin_dir/$name" "$stage/bin/$name"
done
install -m 0644 "$vsix_src" "$stage/editors/cursor/$vsix_name"
echo "vsix: editors/cursor/$vsix_name"

mapfile -t files < <(cd "$stage" && find . -type f -printf '%P\n' | LC_ALL=C sort)
files+=("manifest.json")
mapfile -t files < <(printf '%s\n' "${files[@]}" | LC_ALL=C sort)

python3 - "$stage/manifest.json" "$version" "$target" "$commit" "$dirty" "${files[@]}" <<'PY'
import json
import sys
from pathlib import Path

path, version, target, commit, dirty, *files = sys.argv[1:]
files = sorted(files)
doc = {
    "commit": commit,
    "dirty": dirty == "true",
    "files": files,
    "target": target,
    "version": version,
}
text = json.dumps(doc, indent=2, sort_keys=True) + "\n"
manifest = Path(path)
manifest.write_text(text, encoding="utf-8", newline="\n")
root = manifest.parent
on_disk = sorted(
    item.relative_to(root).as_posix()
    for item in root.rglob("*")
    if item.is_file()
)
if on_disk != files:
    raise SystemExit(f"manifest file list {files} does not match {on_disk}")
PY
chmod 0644 "$stage/manifest.json"

find "$stage" -type f -exec touch -d @0 {} +
find "$stage" -type d -exec touch -d @0 {} +
find "$stage/bin" -type f -exec chmod 0755 {} +
chmod 0644 "$stage/manifest.json" "$stage/editors/cursor/$vsix_name"
find "$stage" -type d -exec chmod 0755 {} +

tarball="$dist/${archive_name}.tar.gz"
partial="$dist/.${archive_name}.tar.gz.partial"
rm -f "$partial"
export SOURCE_DATE_EPOCH=0
if ! tar --format=ustar \
  --sort=name \
  --mtime=@0 \
  --owner=0 \
  --group=0 \
  --numeric-owner \
  -C "$work" \
  -cf - \
  "$archive_name" \
  | gzip -n -9 > "$partial"; then
  rm -f "$partial"
  die "could not write the tarball"
fi
mv -f "$partial" "$tarball"

sums_tmp="$work/SHA256SUMS"
find "$dist" -maxdepth 1 -type f -name 'junebug-*.tar.gz' -printf '%f\n' \
  | LC_ALL=C sort \
  | while IFS= read -r name; do
      (cd "$dist" && sha256sum "$name")
    done > "$sums_tmp"
LC_ALL=C sort -k2 "$sums_tmp" > "$dist/SHA256SUMS"
chmod 0644 "$dist/SHA256SUMS" "$tarball"

echo "tarball: $tarball"
(cd "$dist" && sha256sum "$(basename "$tarball")")

if [[ "$sign" -eq 1 ]]; then
  jb="$bin_dir/jb-pkg"
  [[ -x "$jb" ]] || die "--sign needs $jb"
  sig="$dist/signature"
  pkg="$sig/package"
  rm -rf "$sig"
  mkdir -p "$pkg"
  install -m 0644 "$stage/manifest.json" "$pkg/manifest.json"
  run_jb() {
    local log="$work/jb-pkg.log"
    if ! "$jb" "$@" >"$log" 2>&1; then
      cat "$log" >&2
      die "jb-pkg $* failed"
    fi
    cat "$log"
  }
  run_jb init --name release --kind lib "$pkg" >/dev/null
  run_jb resolve "$pkg" >/dev/null
  keydir=$(mktemp -d)
  chmod 0700 "$keydir"
  echo "sign: ML-DSA-65 release key"
  run_jb keygen release --secret "$keydir/release.sec" --public "$sig/release.pub" >/dev/null
  echo "sign: SLH-DSA-SHAKE-256s root cert"
  run_jb keygen root --secret "$keydir/root.sec" --public "$sig/root.pub" >/dev/null
  run_jb sign release-key \
    --root-key "$keydir/root.sec" \
    --public "$sig/release.pub" \
    --out "$sig/release.cert" >/dev/null
  echo "sign: manifest bytes"
  run_jb sign package --key "$keydir/release.sec" --cert "$sig/release.cert" "$pkg" >/dev/null
  rm -rf "$keydir"
  keydir=""
  if grep -R -l --binary-files=without-match 'junebug-secret-v1' "$sig" >/dev/null 2>&1; then
    die "refusing to leave release secret keys in $sig"
  fi
  verify_out=$(run_jb verify --root "$sig/root.pub" "$pkg")
  printf '%s\n' "$verify_out"
  (cd "$sig" && sha256sum "package/manifest.json" > manifest.sha256)
  echo "signature: $sig"
fi
