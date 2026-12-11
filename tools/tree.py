"""Syntax trees. jb-check parses the source and returns the SPEC §6 dict."""
import json, os, pathlib, subprocess, sys, tempfile
sys.path.insert(0, str(pathlib.Path(__file__).parent))
import parser as P

ROOT = pathlib.Path(__file__).resolve().parent.parent


def _bin():
    for name in ("debug", "release"):
        path = ROOT / "tools/target" / name / "jb-check"
        if path.exists():
            return str(path)
    raise SystemExit("jb-check is not built (cargo build --manifest-path tools/Cargo.toml)")


def build(src):
    fd, name = tempfile.mkstemp(suffix=".jb")
    os.write(fd, src.encode())
    os.close(fd)
    try:
        proc = subprocess.run([_bin(), "parse", name], capture_output=True, text=True)
    finally:
        os.unlink(name)
    data = json.loads(proc.stdout)
    if proc.returncode != 0:
        edit = (data.get("fix") or {}).get("edits", [None])[0]
        raise P.ParseError(data["message"], data["line"], data.get("col", 1), code=data["code"], hint=data.get("because"), edit=edit)
    return data
