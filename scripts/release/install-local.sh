#!/usr/bin/env bash
# Install a local Junebug release after SHA256SUMS checks out.
#
# Binaries land in ${PREFIX:-$HOME/.local/bin}. The Cursor extension is copied
# next to that prefix, and the exact install command is printed on stdout.
# cursor itself is not run. Nothing is published.

set -euo pipefail

die() {
  echo "install-local.sh: $*" >&2
  exit 1
}

usage() {
  cat <<'EOF'
usage: install-local.sh TARBALL SHA256SUMS

Verify TARBALL with sha256sum -c against SHA256SUMS, copy release binaries
into ${PREFIX:-$HOME/.local/bin}, and print:

  cursor --install-extension <path-to-junebug.vsix>

TARBALL and SHA256SUMS must be in the same directory. SHA256SUMS lists
basenames, in the format sha256sum writes. This script does not run cursor
and does not upload the extension.
EOF
}

if [[ "${1:-}" == "-h" || "${1:-}" == "--help" ]]; then
  usage
  exit 0
fi
if [[ $# -ne 2 ]]; then
  usage >&2
  exit 2
fi

tarball=$(readlink -f "$1")
sums=$(readlink -f "$2")
[[ -f "$tarball" ]] || die "missing tarball $1"
[[ -f "$sums" ]] || die "missing SHA256SUMS $2"
dir=$(dirname "$tarball")
[[ "$dir" == "$(dirname "$sums")" ]] || die "tarball and SHA256SUMS must be in the same directory"
base=$(basename "$tarball")

if ! awk -v base="$base" '
  $1 ~ /^[0-9a-f]{64}$/ && $2 == base { found = 1 }
  END { exit found ? 0 : 1 }
' "$sums"; then
  die "SHA256SUMS has no entry for $base"
fi

echo "install-local: sha256sum -c $(basename "$sums")" >&2
(cd "$dir" && sha256sum -c "$(basename "$sums")" >&2)

while IFS= read -r member; do
  [[ -n "$member" ]] || continue
  case "$member" in
    /*|../*|*/../*|*/..|..)
      die "refusing archive path $member"
      ;;
  esac
done < <(tar -tzf "$tarball")

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
tar -xzf "$tarball" -C "$work"

mapfile -t tops < <(find "$work" -mindepth 1 -maxdepth 1 -printf '%f\n' | LC_ALL=C sort)
[[ ${#tops[@]} -eq 1 && -d "$work/${tops[0]}" ]] || die "expected one top-level directory in $base"
root="$work/${tops[0]}"
[[ -d "$root/bin" ]] || die "archive has no bin directory"
[[ -f "$root/manifest.json" ]] || die "archive has no manifest.json"

python3 - "$root/manifest.json" "$root" <<'PY'
import json
import sys
from pathlib import Path

manifest_path, root = sys.argv[1:]
manifest = json.loads(Path(manifest_path).read_text(encoding="utf-8"))
root = Path(root)
files = manifest.get("files")
if not isinstance(files, list) or files != sorted(files):
    raise SystemExit("manifest file list is missing or unsorted")
for rel in files:
    if not isinstance(rel, str) or rel.startswith("/") or ".." in rel.split("/"):
        raise SystemExit(f"unsafe manifest path {rel}")
    path = root / rel
    if not path.is_file():
        raise SystemExit(f"manifest lists {rel}, which was not extracted")
version = manifest.get("version")
print(f"install-local: manifest {version} {manifest.get('target')} {manifest.get('commit')}", file=sys.stderr)
PY

prefix=${PREFIX:-${HOME:-}/.local/bin}
[[ -n "$prefix" ]] || die "PREFIX and HOME are unset"
mkdir -p "$prefix"
prefix=$(cd "$prefix" && pwd)

mapfile -t bins < <(find "$root/bin" -mindepth 1 -maxdepth 1 -type f -printf '%f\n' | LC_ALL=C sort)
[[ ${#bins[@]} -gt 0 ]] || die "archive has no binaries"
for name in "${bins[@]}"; do
  install -m 0755 "$root/bin/$name" "$prefix/$name"
  echo "install-local: installed $prefix/$name" >&2
done

mapfile -t vsixes < <(find "$root" -type f -name 'junebug-*.vsix' -printf '%P\n' | LC_ALL=C sort)
[[ ${#vsixes[@]} -eq 1 ]] || die "expected one junebug vsix, found ${#vsixes[@]}"
rel=${vsixes[0]}

if [[ "$(basename "$prefix")" == "bin" ]]; then
  share="$(dirname "$prefix")/share/junebug"
else
  share="$prefix/share/junebug"
fi
dest="$share/$rel"
mkdir -p "$(dirname "$dest")"
install -m 0644 "$root/$rel" "$dest"
dest=$(readlink -f "$dest")

if [[ "$dest" == *"'"* ]]; then
  die "installed vsix path contains a single quote: $dest"
fi
if [[ "$dest" =~ ^[A-Za-z0-9._/+:@-]+$ ]]; then
  printf 'cursor --install-extension %s\n' "$dest"
else
  printf "cursor --install-extension '%s'\n" "$dest"
fi
