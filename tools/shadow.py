"""JB2012. The checker is jb-check. This module is the call point the other tests use."""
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


def check(src, file="<src>"):
    fd, name = tempfile.mkstemp(suffix=".jb")
    os.write(fd, src.encode())
    os.close(fd)
    try:
        proc = subprocess.run([_bin(), "shadow", name], capture_output=True, text=True)
    finally:
        os.unlink(name)
    data = json.loads(proc.stdout) if proc.stdout.strip() else []
    if proc.returncode != 0:
        d = data if isinstance(data, dict) else data[0]
        raise P.ParseError(d["message"], d["line"], d.get("col", 1), code=d["code"], hint=d.get("because"))
    if isinstance(data, dict):
        data = [data]
    for d in data:
        d["file"] = file
    return data
