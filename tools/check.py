"""Profile and purity checks. The checker is jb-check. This module is the call point
the screen tests and the agent harness already use."""
import json, os, pathlib, subprocess, sys, tempfile, tomllib
sys.path.insert(0, str(pathlib.Path(__file__).parent))
import parser as P

ROOT = pathlib.Path(__file__).resolve().parent.parent
KNOWN_FACTS = {"shadows-outer", "constructs-struct", "derived-from-sibling", "else-only-fails", "short-name", "untyped", "effectful", "gives-node"}


def bin():
    for name in ("debug", "release"):
        path = ROOT / "tools/target" / name / "jb-check"
        if path.exists():
            return str(path)
    raise SystemExit("jb-check is not built (cargo build --manifest-path tools/Cargo.toml)")


def load_rules(profile_path):
    return tomllib.load(open(profile_path, "rb"))["rule"]


def parse_query(q):
    import re
    step = re.compile(r"^([a-z_]+|\*)((?::[a-z-]+)*)$")
    toks = q.split()
    steps, axes = [], []
    for i, t in enumerate(toks):
        if i % 2:
            if t not in (">", ">>"):
                raise ValueError(f"bad axis {t!r}")
            axes.append(t)
        else:
            m = step.match(t)
            if not m:
                raise ValueError(f"bad step {t!r}")
            fs = [f for f in m.group(2).split(":") if f]
            unknown = set(fs) - KNOWN_FACTS
            if unknown:
                raise ValueError(f"JB3103 unknown fact(s) {sorted(unknown)}; facts are a closed list (SPEC §13.4)")
            steps.append((m.group(1), fs))
    return steps, axes


def _run(cmd, src, file):
    fd, name = tempfile.mkstemp(suffix=".jb")
    os.write(fd, src.encode())
    os.close(fd)
    try:
        proc = subprocess.run([bin(), cmd, name], capture_output=True, text=True)
    finally:
        os.unlink(name)
    data = json.loads(proc.stdout) if proc.stdout.strip() else []
    if proc.returncode != 0:
        d = data if isinstance(data, dict) else data[0]
        edit = (d.get("fix") or {}).get("edits", [None])[0]
        raise P.ParseError(d["message"], d["line"], d.get("col", 1), code=d["code"], hint=d.get("because"), edit=edit)
    if isinstance(data, dict):
        data = [data]
    for d in data:
        d["file"] = file
    return data


def check(src, rules, file="<src>"):
    return _run("check", src, file)


def core_check(src, file="<src>"):
    return _run("core", src, file)


if __name__ == "__main__":
    rules = load_rules(sys.argv[1])
    failed = False
    for f in sys.argv[2:]:
        try:
            ds = check(open(f).read(), rules, f)
        except P.ParseError as e:
            ds = [e.diagnostic(f)]
        for d in ds:
            print(json.dumps(d, ensure_ascii=False))
            failed |= d["severity"] in ("must", "error")
    sys.exit(1 if failed else 0)
