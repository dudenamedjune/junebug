"""Parse every example with the Earley parser generated from the EBNF, and report any ambiguity
(more than one parse tree)."""
import glob, pathlib, sys
sys.path.insert(0, str(pathlib.Path(__file__).parent))
import parser as P
from lark import Tree

root = pathlib.Path(__file__).resolve().parent.parent

def ambig(t):
    if isinstance(t, Tree):
        if t.data == "_ambig":
            return 1 + sum(ambig(c) for c in t.children)
        return sum(ambig(c) for c in t.children)
    return 0

ok = True
for f in sorted(glob.glob(str(root / "examples/**/*.jb"), recursive=True)):
    rel = pathlib.Path(f).relative_to(root)
    src = open(f).read()
    try:
        t = P.parse(src, ambiguity="explicit")
    except P.ParseError as e:
        if "reassign" in f:
            print(f"  expected failure {rel}: {e.code} line {e.line} col {e.col}: {e}"); continue
        print(f"FAIL {rel}: {e.code} {e} at {e.line}:{e.col}"); ok = False; continue
    a = ambig(t)
    print(f"{'ok  ' if not a else 'AMBG'} {rel}" + (f"  ({a} ambiguous nodes)" if a else ""))
    ok &= not a
print("PARSE CHECK:", "PASS" if ok else "FAIL")
sys.exit(0 if ok else 1)
