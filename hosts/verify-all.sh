#!/bin/sh
# Run the web, C, and Python host harnesses. Exit 0 only if every one does.
set -u
ROOT=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT"
status=0

echo "== hosts/web =="
if ! node "$ROOT/hosts/web/verify.mjs"; then
  status=1
fi

echo "== hosts/c =="
if ! sh "$ROOT/hosts/c/verify.sh"; then
  status=1
fi

echo "== hosts/python =="
if ! python3 "$ROOT/hosts/python/verify.py"; then
  status=1
fi

if [ "$status" -eq 0 ]; then
  echo "hosts/verify-all: ok"
fi
exit "$status"
