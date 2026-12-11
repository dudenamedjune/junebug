"""Formatter contract (SPEC §7.2), on jb-check's parser and formatter."""
import json, os, pathlib, subprocess, sys, tempfile

root = pathlib.Path(__file__).resolve().parent.parent


def bin():
    for name in ("debug", "release"):
        path = root / "tools/target" / name / "jb-check"
        if path.exists():
            return str(path)
    raise SystemExit("jb-check is not built")


def run(cmd, src):
    fd, name = tempfile.mkstemp(suffix=".jb")
    os.write(fd, src.encode())
    os.close(fd)
    try:
        proc = subprocess.run([bin(), cmd, name], capture_output=True, text=True)
    finally:
        os.unlink(name)
    return proc


def fmt(src):
    proc = run("fmt", src)
    if proc.returncode != 0:
        raise RuntimeError(proc.stdout.strip() or proc.stderr)
    return proc.stdout


def tree(src):
    proc = run("parse", src)
    if proc.returncode != 0:
        data = json.loads(proc.stdout)
        raise RuntimeError(f"{data['code']} {data['message']}")
    return json.loads(proc.stdout)


def messy(src):
    out = []
    for line in src.split("\n"):
        if not line.strip():
            out += ["", "", line]
        elif "--" in line:
            out.append(line)
        else:
            out.append(line + "   ")
    return "\n".join(out)


ok, n = True, 0
for f in sorted(root.joinpath("examples").rglob("*.jb")):
    src = f.read_text()
    rel = f.relative_to(root)
    try:
        t = tree(src)
    except RuntimeError as e:
        if "reassign" in str(f):
            print(f"expected-fail {rel}: {e}"); continue
        print(f"FAIL parse {rel}: {e}"); ok = False; continue
    n += 1
    out = fmt(src)
    if out != src:
        ok = False
        print(f"FAIL not canonical {rel}")
    m = messy(src)
    try:
        tm = tree(m)
    except RuntimeError as e:
        print(f"FAIL messy variant of {rel} does not parse: {e}"); ok = False; continue
    fm = fmt(m)
    if fm != src:
        ok = False; print(f"FAIL messy input does not format to the canonical text: {rel}")
    if fmt(fm) != fm:
        ok = False; print(f"FAIL not idempotent: {rel}")
    if tm != t:
        ok = False; print(f"FAIL formatting changed the tree: {rel}")
    comments = lambda s: [l.strip() for l in s.splitlines() if l.strip().startswith("--")]
    if comments(src) != comments(fm):
        ok = False; print(f"FAIL comments changed: {rel}")
print(f"formatter contract: {n} files {'PASS' if ok else 'FAIL'}")
sys.exit(0 if ok else 1)
