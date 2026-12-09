"""Check: (1) SPEC.md ebnf blocks match grammar/*.ebnf byte for byte, (2) no undefined
nonterminals, (3) no unused (unreachable) nonterminals, (4) no duplicate rules."""
import pathlib, re, sys
sys.path.insert(0, str(pathlib.Path(__file__).parent))
import ebnf

root = pathlib.Path(__file__).resolve().parent.parent
files = {"syntax": root / "grammar/syntax.ebnf", "lexical": root / "grammar/lexical.ebnf"}
spec = (root / "SPEC.md").read_text() if (root / "SPEC.md").exists() else ""
blocks = re.findall(r"```ebnf\n(.*?)```", spec, re.S)
ok = True
for name, f in files.items():
    if f.read_text() not in blocks:
        print(f"FAIL: grammar/{f.name} is not embedded verbatim in SPEC.md"); ok = False

syn = ebnf.parse(files["syntax"].read_text())
lex = ebnf.parse(files["lexical"].read_text())
both = {**syn, **lex}
dups = set(syn) & set(lex)
if dups:
    print("FAIL: rules defined in both grammars:", dups); ok = False
undefined = sorted({r for body in both.values() for r in ebnf.refs(body)} - set(both))
if undefined:
    print("FAIL: undefined nonterminals:", undefined); ok = False

def reach(roots, rules):
    seen, todo = set(), list(roots)
    while todo:
        n = todo.pop()
        if n in seen or n not in rules:
            continue
        seen.add(n); todo.extend(ebnf.refs(rules[n]))
    return seen

# roots: the syntactic start symbol, and the lexical `token` rule
used = reach(["module"], both) | reach(["token"], both)
unused = sorted(set(both) - used)
if unused:
    print("FAIL: unused nonterminals:", unused); ok = False
# every token named in the syntactic grammar must be a lexical token
tok_refs = {r for b in syn.values() for r in ebnf.refs(b) if r.isupper()}
lex_tokens = ebnf.refs(lex["token"])
if tok_refs - lex_tokens:
    print("FAIL: syntactic grammar uses tokens not listed in lexical `token`:", tok_refs - lex_tokens); ok = False
# every keyword/punct/phrase literal used in the syntax must be declared lexically
declared = set(ebnf.terminals(lex["keyword"])) | set(ebnf.terminals(lex["phrase"])) | set(ebnf.terminals(lex["punct"]))
used_lits = {t for b in syn.values() for t in ebnf.terminals(b)}
if used_lits - declared:
    print("FAIL: literals used in syntax but not declared in lexical grammar:", sorted(used_lits - declared)); ok = False
if declared - used_lits:
    print("FAIL: declared lexical literals never used by the syntax:", sorted(declared - used_lits)); ok = False
print(f"syntactic rules: {len(syn)}, lexical rules: {len(lex)}, literals: {len(used_lits)}")
print("EBNF CHECK:", "PASS" if ok else "FAIL")
sys.exit(0 if ok else 1)
