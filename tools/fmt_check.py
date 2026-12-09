"""The formatter contract (SPEC §7.2), checked on every example:
  1. canonical: every example is already formatter output (fmt(src) == src).
  2. idempotent: fmt(fmt(x)) == fmt(x), also for deliberately messy input.
  3. comments and blank-line structure survive formatting.
  4. the formatter never changes meaning: the syntax tree of fmt(x) equals the tree of x."""
import glob, pathlib, sys
sys.path.insert(0, str(pathlib.Path(__file__).parent))
import tree as T, printer, parser as P

root = pathlib.Path(__file__).resolve().parent.parent
fmt = lambda src: printer.render(T.build(src))


def messy(src):
    """same program, non-canonical layout: trailing spaces on code lines, and blank-line runs of three."""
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
for f in sorted(glob.glob(str(root / "examples/**/*.jb"), recursive=True)):
    src = open(f).read()
    rel = pathlib.Path(f).relative_to(root)
    try:
        t = T.build(src)
    except P.ParseError as e:
        if "reassign" in f:
            print(f"expected-fail {rel}: {e.code} {e}"); continue
        print(f"FAIL parse {rel}: {e.code} {e} at {e.line}:{e.col}"); ok = False; continue
    n += 1
    out = printer.render(t)
    if out != src:
        ok = False
        print(f"FAIL not canonical {rel}")
        for a, b in zip(src.splitlines(), out.splitlines()):
            if a != b:
                print("   src:", a); print("   out:", b); break
    m = messy(src)
    try:
        tm = T.build(m)
    except P.ParseError as e:
        print(f"FAIL messy variant of {rel} does not parse: {e}"); ok = False; continue
    fm = printer.render(tm)
    if fm != src:
        ok = False; print(f"FAIL messy input does not format to the canonical text: {rel}")
    if fmt(fm) != fm:
        ok = False; print(f"FAIL not idempotent: {rel}")
    if tm != t:  # blank-line runs collapse to one in both, so the trees are equal
        ok = False; print(f"FAIL formatting changed the tree: {rel}")
    comments = lambda s: [l.strip() for l in s.splitlines() if l.strip().startswith("--")]
    if comments(src) != comments(fm):
        ok = False; print(f"FAIL comments changed: {rel}")
print(f"formatter contract: {n} files {'PASS' if ok else 'FAIL'}")
sys.exit(0 if ok else 1)
