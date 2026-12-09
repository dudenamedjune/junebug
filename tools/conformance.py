"""junebug v0.1 conformance runner (prototype). Runs every machine check in the repo.
Each case cites the SPEC section it tests. Exit 0 only if all pass."""
import glob, json, pathlib, shutil, subprocess, sys, tempfile
sys.path.insert(0, str(pathlib.Path(__file__).parent))
import parser as P, tree as T, printer as PR, check as C, compose

ROOT = pathlib.Path(__file__).resolve().parent.parent
PY = sys.executable
results = []


def case(sec, name, ok, detail=""):
    results.append((sec, name, ok, detail))
    print(f"{'PASS' if ok else 'FAIL'}  §{sec:<7} {name}" + (f"  -- {detail}" if detail and not ok else ""))


# SPEC.md is generated from its sources, and every code block in it parses (§5.2)
r = subprocess.run([PY, str(ROOT / "tools/build_spec.py"), "--check"], capture_output=True, text=True)
case("16", "SPEC.md is up to date with grammar, examples and results", r.returncode == 0, r.stdout)
import re as _re
spec = (ROOT / "SPEC.md").read_text()
blocks = _re.findall(r"```junebug\n(.*?)```", spec, _re.S)
bad = []
for b in blocks:
    try:
        P.parse(b)
    except P.ParseError as e:
        bad.append(f"{e.code} line {e.line}: {b.splitlines()[0][:40]}")
want_fail = [b for b in blocks if b.startswith(("-- core error", "-- reassign", "-- expect:"))]
case("5.2", f"all {len(blocks)} `junebug` blocks in SPEC.md parse ({len(want_fail)} negative examples expected to fail)",
     len(bad) == len(want_fail), "; ".join(bad))

# §5 grammar well-formedness
r = subprocess.run([PY, str(ROOT / "tools/check_ebnf.py")], capture_output=True, text=True)
case("5.2", "EBNF: no undefined/unused nonterminals, SPEC embeds grammar verbatim", r.returncode == 0, r.stdout.strip().splitlines()[-1] if r.stdout else r.stderr)

# §5 parse + no ambiguity
r = subprocess.run([PY, str(ROOT / "tools/parse_examples.py")], capture_output=True, text=True)
case("5.2", "every example parses unambiguously", r.returncode == 0, r.stdout[-300:])

# §7.2 formatter contract
r = subprocess.run([PY, str(ROOT / "tools/fmt_check.py")], capture_output=True, text=True)
case("7.2", "formatter: examples are canonical, formatting is idempotent, keeps comments, never changes the tree", r.returncode == 0, r.stdout[-300:])

# §4, §11.4 negative lexical/parse cases
for f in sorted(glob.glob(str(ROOT / "conformance/negative/*.jb"))):
    src = open(f).read()
    want = src.splitlines()[0].split("expect:")[1].strip()
    try:
        P.parse(src); got = "parsed"
    except P.ParseError as e:
        got = e.code
    case("4/11.5", f"negative {pathlib.Path(f).name} fails with {want}", got == want, f"got {got}")

# §13 profile rules: each must-rule has a program that fails to build, and its fix builds
rules = C.load_rules(ROOT / "june.junebug-profile")
must_ids = {r["id"] for r in rules if r["severity"] == "must"}
violations = {"june.no-nested-if": "nested-if.jb", "june.derive-dont-store": "two-truths.jb"}
case("13.8", "every must-rule in june.junebug-profile has a failing program", set(violations) == must_ids, f"{must_ids ^ set(violations)}")
for rid, fname in violations.items():
    path = ROOT / "examples/violations" / fname
    src = path.read_text()
    ds = C.check(src, rules, str(path.relative_to(ROOT)))
    hit = [d for d in ds if d["rule"] == rid and d["severity"] == "must"]
    case("13.5", f"{fname} fails the build with {rid}", bool(hit))
    for d in ds:
        d.pop("_from", None)
    (path.with_suffix(".diagnostics.jsonl")).write_text("".join(json.dumps(d, ensure_ascii=False) + "\n" for d in ds))
    if hit and "fix" in hit[0]:
        lines = src.split("\n")
        for e in sorted(hit[0]["fix"]["edits"], key=lambda e: -e["line"]):
            lines[e["line"] - 1:e["end_line"]] = e["text"].split("\n")
        fixed = "\n".join(lines)
        (path.with_suffix(".fixed.jb")).write_text(fixed)
        try:
            after = C.check(fixed, rules)
            ok = not any(d["severity"] == "must" for d in after)
            case("13.7", f"applying the suggested fix to {fname} builds clean", ok, json.dumps(after)[:200])
            t = T.build(fixed)
            case("7.2", f"fixed {fname} is formatter output", PR.render(t) == fixed)
        except P.ParseError as e:
            case("13.7", f"applying the suggested fix to {fname} builds clean", False, str(e))
# every rule's good/bad examples behave as documented (§13.2)
for r in rules:
    if r["severity"] == "allow":
        continue
    try:
        bad = C.check(r["bad"], rules); good = C.check(r["good"], rules)
    except P.ParseError as e:
        case("13.2", f"{r['id']} examples parse", False, str(e)); continue
    case("13.2", f"{r['id']}: bad example triggers it", any(d["rule"] == r["id"] for d in bad))
    case("13.2", f"{r['id']}: good example passes every must-rule", not any(d["severity"] == "must" for d in good), json.dumps(good)[:200])
# §9.7 JB2011: effects in pure positions are a core error
for f in sorted(glob.glob(str(ROOT / "conformance/core/*.jb"))):
    src = open(f).read()
    want = src.splitlines()[0].split("expect:")[1].strip()
    got = sorted({d["code"] for d in C.core_check(src, f)}) or ["clean"]
    case("9.7", f"core {pathlib.Path(f).name} reports {want}", got == [want], f"got {got}")
ev = ROOT / "examples/violations/effect-in-lambda.jb"
ds = C.core_check(ev.read_text(), str(ev.relative_to(ROOT)))
case("9.7", "effect-in-lambda.jb fails the build with JB2011", len(ds) == 1 and ds[0]["code"] == "JB2011")
ev.with_suffix(".diagnostics.jsonl").write_text("".join(json.dumps(d, ensure_ascii=False) + "\n" for d in ds))
every = [f for f in sorted(glob.glob(str(ROOT / "examples/[0-9]*/*.jb")))]
case("9.7", "no worked program has an effect in a pure position", not any(C.core_check(open(f).read(), f) for f in every))
case("9.7", "the effect fact is in the closed list and is not a profile rule", "effectful" in C.KNOWN_FACTS and "pure-lambdas" not in open(ROOT / "june.junebug-profile").read())
# clean programs: no must diagnostics
for f in sorted(glob.glob(str(ROOT / "examples/[0-9]*/*.jb"))):
    ds = C.check(open(f).read(), rules, f)
    case("13.5", f"{pathlib.Path(f).relative_to(ROOT / 'examples')} has no must violations", not any(d["severity"] == "must" for d in ds))
# fact list is closed
try:
    C.parse_query("let:made-up-fact"); case("13.4", "unknown facts are rejected (JB3103)", False)
except ValueError as e:
    case("13.4", "unknown facts are rejected (JB3103)", "JB3103" in str(e))
# §11.4 machine-actionable diagnostics: fixed field set, and a mechanical fix where the correction is mechanical
FIELDS = ["code", "rule", "severity", "file", "line", "end_line", "col", "message", "because", "fix"]
REQUIRED = {"code", "severity", "file", "line", "end_line", "message"}
diags = []
for f in sorted(glob.glob(str(ROOT / "examples/violations/*.diagnostics.jsonl"))):
    diags += [json.loads(l) for l in open(f)]
for f in sorted(glob.glob(str(ROOT / "conformance/negative/*.jb"))):
    try:
        P.parse(open(f).read())
    except P.ParseError as e:
        diags.append(e.diagnostic(f))
shape_ok = all(REQUIRED <= set(d) and set(d) <= set(FIELDS) and "view" not in d and "path" not in d for d in diags)
case("11.4", f"all {len(diags)} diagnostics have the fixed field set, and no removed field (view, path, key)", shape_ok,
     str([sorted(set(d) ^ REQUIRED) for d in diags if not (REQUIRED <= set(d) and set(d) <= set(FIELDS))][:2]))
for name in ("foreign-eq", "foreign-and"):
    src = (ROOT / f"conformance/negative/{name}.jb").read_text()
    try:
        P.parse(src); case("11.4", f"{name}.jb: mechanical fix applies and parses", False, "parsed")
    except P.ParseError as e:
        ed = e.diagnostic()["fix"]["edits"][0]
        lines = src.split("\n")
        lines[ed["line"] - 1] = lines[ed["line"] - 1][:ed["col"] - 1] + ed["text"] + lines[ed["line"] - 1][ed["end_col"] - 1:]
        try:
            P.parse("\n".join(lines)); ok = True
        except P.ParseError:
            ok = False
        case("11.4", f"{name}.jb: applying the suggested span edit gives a program that parses", ok)

# §13.6 composition
import shutil, tempfile
tmp = pathlib.Path(tempfile.mkdtemp())
for f in ("june.junebug-profile", "sam.junebug-profile"):
    shutil.copy(ROOT / "examples/team" / f, tmp / f)
man = (ROOT / "examples/team/junebug.toml").read_text()
(tmp / "junebug.toml").write_text(man.split("[[profiles.resolve]]")[0])
_, errs = compose.compose(tmp / "junebug.toml")
case("13.6", "conflicting severities without a resolve entry fail with JB3101", any(e["code"] == "JB3101" for e in errs))
lock, errs = compose.compose(ROOT / "examples/team/junebug.toml")
nested = [e for e in lock if e["pattern"] == "if >> if"]
case("13.6", "a resolve entry settles the conflict and is recorded in the lock", not errs and nested and nested[0]["severity"] == "must" and nested[0]["resolved_by"] == "june")

# §15 expected outputs via the TS twins (no junebug interpreter exists yet)
node = shutil.which("node")
for d in sorted(glob.glob(str(ROOT / "examples/[0-9]*"))):
    exp = pathlib.Path(d) / "expected.txt"
    if "07-tests" in d:
        continue  # test-runner output format is junebug's own; TS twin checked below
    r = subprocess.run([node, "--no-warnings", str(pathlib.Path(d) / "main.ts")], capture_output=True, text=True)
    case("15", f"{pathlib.Path(d).name}: TS twin prints expected.txt", r.stdout == exp.read_text(), r.stdout + r.stderr)
r = subprocess.run([node, "--no-warnings", "--test", "--test-reporter=tap", str(ROOT / "examples/07-tests/stats.ts")], capture_output=True, text=True)
case("15", "07-tests: TS twin's 3 tests pass", r.returncode == 0 and "# pass 3" in r.stdout)

# readability-study materials are valid programs with verified answer keys
r = subprocess.run([PY, str(ROOT / "study/build_materials.py")], capture_output=True, text=True)
case("15", "study items parse, are canonical, and their ts twins print the answer keys", r.returncode == 0, r.stdout[-300:])

# one syntax, no views: nothing of the cut design survives, and every section reference resolves
defs = set(_re.findall(r"^(?:#+ |- )?§(\d+(?:\.\d+)*) ", spec, _re.M))
for doc in ["SPEC.md", "june.junebug-profile", "README.md", "READABILITY-STUDY.md"]:
    refs = set(_re.findall(r"§(\d+(?:\.\d+)*)", (ROOT / doc).read_text()))
    case("16", f"every § reference in {doc} names a section of SPEC.md", refs <= defs, f"{sorted(refs - defs)}")
dead = ["agent view", "projection", "views", ".jba", "jbt.json", "round trip"]
leaks = []
for doc in ["SPEC.md", "june.junebug-profile", "README.md", "READABILITY-STUDY.md", "CONFORMANCE.md"] + [str(f.relative_to(ROOT)) for f in (ROOT / "tools").glob("*.py") if f.name != "conformance.py"]:
    text = (ROOT / doc).read_text().lower()
    leaks += [f"{doc}: {w}" for w in dead if w in text and not (doc == "SPEC.md" and w in ("projection", "views"))]
case("16", "no trace of the cut views, agent syntax, tree storage or round-trip contract in docs or tools", not leaks, f"{leaks}")
junk = [str(f.relative_to(ROOT)) for pat in ("*.jba", "*.jbt.json") for f in ROOT.glob("**/" + pat) if ".venv" not in f.parts]
case("16", "no .jba or .jbt.json files remain", not junk, f"{junk}")
case("13.6", "the team example's copy of june's profile is the real one",
     (ROOT / "examples/team/june.junebug-profile").read_text() == (ROOT / "june.junebug-profile").read_text())

# §9.2 JB2012: a name is bound once per function. each binding kind has a failing program and a fixed version
import shadow as SH

def apply_span_edits(src, edits):
    lines = src.split("\n")
    for e in sorted(edits, key=lambda e: (e["line"], e["col"]), reverse=True):
        l = lines[e["line"] - 1]
        lines[e["line"] - 1] = l[:e["col"] - 1] + e["text"] + l[e["end_col"] - 1:]
    return "\n".join(lines)

shadow_cases = ["let-in-loop", "let-in-if", "param", "for-var", "lambda-param", "match-binder", "same-block"]
for name in shadow_cases:
    src = (ROOT / f"conformance/shadow/{name}.jb").read_text()
    ds = SH.check(src, f"conformance/shadow/{name}.jb")
    case("9.2", f"shadow/{name}.jb fails with JB2012", [d["code"] for d in ds] == ["JB2012"], f"got {[d['code'] for d in ds]}")
    if ds:
        fixed = apply_span_edits(src, ds[0]["fix"]["edits"])
        try:
            after = SH.check(fixed); parsed = True
            P.parse(fixed)
        except P.ParseError as e:
            after, parsed = [str(e)], False
        case("9.2", f"shadow/{name}.jb: the rename fix applies and leaves no JB2012", parsed and not after, f"{after}")
    fx = ROOT / f"conformance/shadow/{name}.fixed.jb"
    if fx.exists():
        case("9.2", f"shadow/{name}.fixed.jb builds clean", not SH.check(fx.read_text(), str(fx.relative_to(ROOT))))
case("9.2", "shadow/sibling-ok.jb: sibling scopes may reuse a name", not SH.check((ROOT / "conformance/shadow/sibling-ok.jb").read_text()))
sv = ROOT / "examples/violations/shadowing.jb"
ds = SH.check(sv.read_text(), str(sv.relative_to(ROOT)))
case("9.2", "examples/violations/shadowing.jb fails the build with JB2012", len(ds) == 1 and ds[0]["code"] == "JB2012")
sv.with_suffix(".diagnostics.jsonl").write_text("".join(json.dumps(d, ensure_ascii=False) + "\n" for d in ds))
case("9.2", "examples/violations/shadowing.fixed.jb (reduce rewrite) builds clean",
     not SH.check((ROOT / "examples/violations/shadowing.fixed.jb").read_text()))
clean = [f for f in sorted(glob.glob(str(ROOT / "examples/[0-9]*/*.jb")) + glob.glob(str(ROOT / "study/items/*/*.jb"))) if "s3-shadow" not in f]
bad = [f for f in clean if SH.check(open(f).read(), f)]
case("9.2", f"no worked program or study item has a JB2012 finding ({len(clean)} files, s3 excluded)", not bad, f"{bad}")
prof = (ROOT / "june.junebug-profile").read_text()
case("13.8", "june.no-outer-mutation is a [[native]] belief, not a rule", "no-outer-mutation" not in prof.split("[[native]]")[0] and "no-outer-mutation" in prof.split("[[native]]", 1)[1])

n_fail = sum(1 for r in results if not r[2])
print(f"\n{len(results) - n_fail} passed, {n_fail} failed")
sys.exit(1 if n_fail else 0)
