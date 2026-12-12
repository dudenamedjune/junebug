#!/usr/bin/env bash
# Prove the local release archive: checksums, tamper rejection, install, and
# jb-pkg ML-DSA-65 verification of the manifest. Nothing is published.

set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
BUNDLE="$ROOT/scripts/release/bundle.sh"
INSTALL="$ROOT/scripts/release/install-local.sh"

die() {
  echo "test-release: $*" >&2
  exit 1
}

tmp=$(mktemp -d)
probe="$ROOT/scripts/release/.dirty-probe"
cleanup() {
  rm -rf "$tmp"
  rm -f "$probe"
}
trap cleanup EXIT

echo "test-release: repo $(git -C "$ROOT" rev-parse HEAD)"
echo "test-release: cargo +stable build --release --manifest-path tools/Cargo.toml"

python3 - "$ROOT/scripts/release" <<'PY'
import re
import sys
from pathlib import Path

root = Path(sys.argv[1])
pattern = re.compile(
    r"\b(cargo publish|npm publish|gh release|vsce publish|brew (tap|install))\b"
)
bad = False
for path in (root / "bundle.sh", root / "install-local.sh"):
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        code = line.split("#", 1)[0]
        if pattern.search(code):
            print(f"{path}:{number}: {line}")
            bad = True
if bad:
    raise SystemExit("a release script invokes a publisher")
print("publish-commands: none")
PY

echo "probe" > "$probe"
set +e
bash "$BUNDLE" --dist "$tmp/refuse" >"$tmp/refuse.out" 2>"$tmp/refuse.err"
refuse=$?
set -e
rm -f "$probe"
[[ "$refuse" -ne 0 ]] || die "a dirty worktree was packaged"
grep -q "dirty" "$tmp/refuse.err" || die "dirty worktree was not named in the error"
echo "dirty-worktree: rejected"

bash "$BUNDLE" --allow-dirty --dist "$tmp/dist" | tee "$tmp/bundle.out"

sha=$(git -C "$ROOT" rev-parse HEAD)
grep -qx "commit: $sha" "$tmp/bundle.out" || die "bundle did not report the current commit"
if [[ -z "$(git -C "$ROOT" status --porcelain)" ]]; then
  grep -qx "dirty: false" "$tmp/bundle.out" || die "clean worktree was marked dirty"
else
  grep -qx "dirty: true" "$tmp/bundle.out" || die "dirty worktree was marked clean"
fi
for name in jb-fmt jb-lsp jb-pkg jb-codegen; do
  grep -qx "tool: $name" "$tmp/bundle.out" || die "missing tool $name"
done
target_root=${CARGO_TARGET_DIR:-$ROOT/tools/target}
if [[ -x "$target_root/release/jb" ]]; then
  grep -qx "tool: jb" "$tmp/bundle.out" || die "jb was built but not packaged"
else
  if grep -qx "tool: jb" "$tmp/bundle.out"; then
    die "jb was packaged but not built"
  fi
  echo "tool-absent: jb"
fi

mapfile -t tarballs < <(find "$tmp/dist" -maxdepth 1 -type f -name 'junebug-*.tar.gz' -printf '%f\n' | LC_ALL=C sort)
[[ ${#tarballs[@]} -eq 1 ]] || die "expected one tarball, found ${#tarballs[@]}"
tarball="$tmp/dist/${tarballs[0]}"
echo "checksum:"
(cd "$tmp/dist" && sha256sum -c SHA256SUMS)
awk '{ print $2 }' "$tmp/dist/SHA256SUMS" | LC_ALL=C sort -c
echo "checksum-order: sorted"

echo "archive:"
tar -tzf "$tarball"
python3 - "$tarball" "$ROOT/editors/cursor" <<'PY'
import json
import sys
import tarfile
from pathlib import Path

tarball, editors = sys.argv[1:]
with tarfile.open(tarball, "r:gz") as archive:
    members = archive.getmembers()
    names = [member.name for member in members if member.isfile()]
    manifest_name = next(name for name in names if name.endswith("/manifest.json"))
    root = manifest_name[: -len("/manifest.json")]
    manifest = json.load(archive.extractfile(manifest_name))
    listed = [f"{root}/{rel}" for rel in manifest["files"]]
    if sorted(names) != sorted(listed):
        raise SystemExit(f"archive members {sorted(names)} != manifest {sorted(listed)}")
    version = manifest["version"]
    vsix_rel = f"editors/cursor/junebug-{version}.vsix"
    if vsix_rel not in manifest["files"]:
        raise SystemExit(f"manifest is missing {vsix_rel}")
    packaged = archive.extractfile(f"{root}/{vsix_rel}").read()
    source = Path(editors, f"junebug-{version}.vsix").read_bytes()
    if packaged != source:
        raise SystemExit("packaged vsix does not match editors/cursor")
    banned = ("jb-check", "jb-docs", "jb-fuzz", "jb-conformance", "parser")
    for name in names:
        base = name.rsplit("/", 1)[-1]
        if base in banned:
            raise SystemExit(f"archive contains {name}")
print(f"manifest-matches-archive: {manifest['version']} {manifest['target']} {manifest['commit']}")
PY

cp -a "$tarball" "$tmp/good.tar.gz"
python3 - "$tarball" <<'PY'
import pathlib
import sys
path = pathlib.Path(sys.argv[1])
data = bytearray(path.read_bytes())
if not data:
    raise SystemExit("tarball is empty")
data[-1] ^= 0xFF
path.write_bytes(data)
PY
echo "tamper:"
set +e
(cd "$tmp/dist" && sha256sum -c SHA256SUMS)
tamper=$?
set -e
[[ "$tamper" -ne 0 ]] || die "a tampered byte still matched SHA256SUMS"
if PREFIX="$tmp/tampered-prefix" bash "$INSTALL" "$tarball" "$tmp/dist/SHA256SUMS" >"$tmp/tamper-install.out" 2>"$tmp/tamper-install.err"; then
  die "install-local.sh accepted a tampered tarball"
fi
[[ ! -e "$tmp/tampered-prefix" ]] || die "a rejected install created PREFIX"
echo "tampered-install: rejected"
cp -a "$tmp/good.tar.gz" "$tarball"

echo "rebundle:"
bash "$BUNDLE" --allow-dirty --dist "$tmp/dist2" | tee "$tmp/bundle2.out"
cmp "$tarball" "$tmp/dist2/${tarballs[0]}"
cmp "$tmp/dist/SHA256SUMS" "$tmp/dist2/SHA256SUMS"
echo "identical: tarball"
echo "identical: SHA256SUMS"

prefix="$tmp/root/bin"
echo "install:"
PREFIX="$prefix" bash "$INSTALL" "$tarball" "$tmp/dist/SHA256SUMS" >"$tmp/install.out" 2>"$tmp/install.err"
cat "$tmp/install.err"
cat "$tmp/install.out"
cmd=$(cat "$tmp/install.out")
[[ "$cmd" == "cursor --install-extension "* ]] || die "missing cursor install command: $cmd"
vsix_path=${cmd#cursor --install-extension }
[[ -f "$vsix_path" ]] || die "cursor command does not point at a file: $vsix_path"
cmp "$ROOT/editors/cursor/$(basename "$vsix_path")" "$vsix_path"
echo "vsix-installed: matches editors/cursor/$(basename "$vsix_path")"

for name in jb-fmt jb-pkg jb-codegen; do
  [[ -x "$prefix/$name" ]] || die "missing installed $name"
  echo "smoke: $name --help"
  "$prefix/$name" --help </dev/null >"$tmp/help-$name.txt"
  head -n 1 "$tmp/help-$name.txt"
  grep -q "$name" "$tmp/help-$name.txt" || die "$name --help did not identify itself"
done
[[ -x "$prefix/jb-lsp" ]] || die "missing installed jb-lsp"
echo "smoke: jb-lsp (closed stdin)"
"$prefix/jb-lsp" </dev/null
echo "smoke: jb-lsp exit 0"

if [[ -x "$prefix/jb" ]]; then
  echo "smoke: jb --help"
  "$prefix/jb" --help </dev/null >"$tmp/help-jb.txt"
  head -n 1 "$tmp/help-jb.txt"
fi

echo "sign:"
bash "$BUNDLE" --allow-dirty --sign --dist "$tmp/dist-sign" | tee "$tmp/sign.out"
cmp "$tarball" "$tmp/dist-sign/${tarballs[0]}"
echo "signed-tarball: matches unsigned bytes"
grep -q "verified 1 packages" "$tmp/sign.out" || die "jb-pkg verify did not succeed"
(cd "$tmp/dist-sign/signature" && sha256sum -c manifest.sha256)
echo "manifest-sha256: OK"
if grep -R -l --binary-files=without-match 'junebug-secret-v1' "$tmp/dist-sign/signature" >/dev/null 2>&1; then
  die "signature directory contains a secret key"
fi
echo "secret-keys: not in dist"

jb_pkg="$target_root/release/jb-pkg"
pkg="$tmp/dist-sign/signature/package"
root_pub="$tmp/dist-sign/signature/root.pub"
cp -a "$pkg/junebug.lock" "$tmp/junebug.lock.good"
python3 - "$pkg/junebug.lock" <<'PY'
import pathlib
import sys
path = pathlib.Path(sys.argv[1])
text = path.read_text(encoding="utf-8")
needle = "\nsignature = \""
start = text.index(needle) + len(needle)
hexdigits = "0123456789abcdef"
current = text[start].lower()
replacement = hexdigits[(hexdigits.index(current) + 1) % 16]
path.write_text(text[:start] + replacement + text[start + 1 :], encoding="utf-8")
PY
set +e
"$jb_pkg" verify --root "$root_pub" "$pkg" >"$tmp/bad-sig.out" 2>"$tmp/bad-sig.err"
bad_sig=$?
set -e
[[ "$bad_sig" -ne 0 ]] || die "a tampered ML-DSA signature still verified"
echo "tampered-signature: rejected"
cp -a "$tmp/junebug.lock.good" "$pkg/junebug.lock"
verify_again=$("$jb_pkg" verify --root "$root_pub" "$pkg")
[[ "$verify_again" == *"verified 1 packages"* ]] || die "restored signature did not verify"
echo "restored-signature: verified 1 packages"

python3 - "$pkg/manifest.json" <<'PY'
import pathlib
import sys
path = pathlib.Path(sys.argv[1])
data = bytearray(path.read_bytes())
data[-2] ^= 0x01
path.write_bytes(data)
PY
set +e
"$jb_pkg" verify --root "$root_pub" "$pkg" >"$tmp/bad-manifest.out" 2>"$tmp/bad-manifest.err"
bad_manifest=$?
set -e
[[ "$bad_manifest" -ne 0 ]] || die "a tampered manifest still verified"
echo "tampered-manifest: rejected"

echo "test-release: ok"
