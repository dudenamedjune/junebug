"""Build SPEC.md from spec/SPEC.src.md plus the files it embeds verbatim: grammar/*.ebnf,
examples/, experiments/RESULTS.md and the checker's diagnostics. `--check` exits 1 if SPEC.md is stale."""
import json, pathlib, re, sys
sys.path.insert(0, str(pathlib.Path(__file__).parent))
import parser as P

ROOT = pathlib.Path(__file__).resolve().parent.parent
EX = ROOT / "examples"
rd = lambda p: (ROOT / p).read_text()


def fence(lang, body):
    return f"```{lang}\n{body if body.endswith(chr(10)) else body + chr(10)}```\n"


def table(block):
    return "\n".join(l for l in block.splitlines() if l.startswith("|")) + "\n"


def results_sections():
    md = rd("experiments/RESULTS.md")
    head = md.split("## 1.")[1].split("### per program")[0]
    v010 = md.split("### the 0.1.0 corpus only")[1].split("## 2.")[0]
    rows = ["| dimension | variant | mean tokens | delta vs chosen |", "|---|---|---|---|"]
    sec2 = md.split("## 2.")[1].split("## 3.")[0]
    for block in sec2.split("### ")[1:]:
        title = block.splitlines()[0].strip()
        for l in block.splitlines():
            if l.startswith("| ") and not l.startswith("| variant"):
                cols = [c.strip() for c in l.strip("|").split(" | ")]
                rows.append(f"| {title} | {cols[0]} | {cols[-2]} | {cols[-1]} |")
    note = ("\nllama-3 counts equal cl100k_base on this corpus. its tokenizer extends cl100k's merges, so the two "
            "are not independent. that leaves five independent tokenizers.\n")
    return table(head), table(v010), "\n".join(rows) + "\n" + note


PROGRAMS = [
    ("01-hello", "hello, world", ["main"]),
    ("02-config", "config parsing with results", ["main"]),
    ("03-shapes", "protocols, structs, derived values", ["main"]),
    ("04-eval", "a recursive enum evaluator", ["main"]),
    ("05-counter", "the elm architecture", ["main"]),
    ("06-words", "word counts with a pipeline", ["main"]),
    ("07-tests", "tests next to code", ["stats"]),
    ("08-modules", "two modules", ["geometry", "main"]),
    ("09-store", "a store with actions, derived state and time travel", ["store", "main"]),
    ("10-narrowing", "narrowing a maybe", ["main"]),
]


def programs():
    out = []
    for i, (d, title, mods) in enumerate(PROGRAMS, 1):
        out.append(f"### §15.{i} {title} (`examples/{d}/`)\n")
        for m in mods:
            label = f" — module `{m}`" if len(mods) > 1 else ""
            out.append(f"junebug{label}:\n\n" + fence("junebug", rd(f"examples/{d}/{m}.jb")))
        for m in mods:
            out.append(f"typescript baseline{' — ' + m if len(mods) > 1 else ''}:\n\n" + fence("ts", rd(f"examples/{d}/{m}.ts")))
        for m in mods:
            out.append(f"swift baseline{' — ' + m if len(mods) > 1 else ''} (not run, §1.4):\n\n" + fence("swift", rd(f"examples/{d}/{m}.swift")))
        what = "expected output of `jb test`" if d == "07-tests" else "expected output"
        out.append(f"{what}:\n\n" + fence("text", rd(f"examples/{d}/expected.txt")))
    out.append("### §15.11 programs that break june's rules, and core errors\n\nthe first two are run with june's profile (§13.8). each must-rule fails the build, and each fix applies cleanly (checked by `tools/conformance.py`). the rest are core errors, checked without any profile.\n")
    viol = [("nested-if", "june.no-nested-if"), ("two-truths", "june.derive-dont-store")]
    for i, (name, rule) in enumerate(viol, 1):
        out.append(f"#### §15.11.{i} `{rule}` (`examples/violations/{name}.jb`)\n")
        out.append(fence("junebug", rd(f"examples/violations/{name}.jb")))
        out.append("diagnostic:\n\n" + fence("json", rd(f"examples/violations/{name}.diagnostics.jsonl")))
        out.append("after applying the fix:\n\n" + fence("junebug", rd(f"examples/violations/{name}.fixed.jb")))
    out.append("#### §15.11.3 shadowing is a core error, JB2012 (`examples/violations/shadowing.jb`)\n")
    out.append(fence("junebug", rd("examples/violations/shadowing.jb")))
    out.append("diagnostic:\n\n" + fence("json", rd("examples/violations/shadowing.diagnostics.jsonl")))
    out.append("why it is a core error: if this were allowed to build it would print `" + rd("examples/violations/shadowing.expected-if-it-built.txt").strip() + "`, not 12, because the inner `let` only shadows. this was the must-rule `june.no-outer-mutation` until 0.1.2.\n")
    out.append("the same program rewritten with `reduce` (`examples/violations/shadowing.fixed.jb`). the rename fix in the diagnostic above would build, but it would still print 0, because the loop never adds to anything. renaming is the fix for the name, not for the intent:\n\n" + fence("junebug", rd("examples/violations/shadowing.fixed.jb")))
    out.append("#### §15.11.4 reassignment is a core error, not a rule (`examples/violations/reassign.jb`)\n")
    out.append(fence("junebug", rd("examples/violations/reassign.jb")))
    out.append("diagnostic:\n\n" + fence("json", parse_diag("examples/violations/reassign.jb")))
    out.append("#### §15.11.5 an effect in a lambda is a core error, JB2011 (`examples/violations/effect-in-lambda.jb`)\n")
    out.append(fence("junebug", rd("examples/violations/effect-in-lambda.jb")))
    out.append("diagnostic:\n\n" + fence("json", rd("examples/violations/effect-in-lambda.diagnostics.jsonl")))
    out.append("#### §15.11.6 a foreign spelling gets a span fix, JB0002 (`conformance/negative/foreign-eq.jb`)\n")
    out.append(fence("junebug", rd("conformance/negative/foreign-eq.jb")))
    out.append("diagnostic:\n\n" + fence("json", parse_diag("conformance/negative/foreign-eq.jb")))
    return "\n".join(out)


def parse_diag(path):
    try:
        P.parse(rd(path)); raise SystemExit(f"{path} unexpectedly parsed")
    except P.ParseError as e:
        return json.dumps(e.diagnostic(path), ensure_ascii=False) + "\n"


def stdlib_line():
    sec = rd("experiments/RESULTS.md").split("## 3.")[1]
    line = sec.splitlines()[2].replace(" the rest:", "")
    multi = [l.split("`")[1] for l in sec.splitlines() if l.startswith("| `")]
    return f"{line} the others: {', '.join('`' + m + '`' for m in multi)}."


def build():
    src = rd("spec/SPEC.src.md")
    headline, v010, ablations = results_sections()
    nested = rd("examples/violations/nested-if.diagnostics.jsonl").strip()
    pretty = json.dumps(json.loads(nested), indent=1, ensure_ascii=False)
    for k, v in {"@@LEXICAL@@": rd("grammar/lexical.ebnf"), "@@ENGLISH@@": rd("grammar/syntax.ebnf"),
                 "@@TOKENS_HEADLINE@@": headline, "@@TOKENS_V010@@": v010, "@@STORE@@": fence("junebug", rd("examples/09-store/store.jb")), "@@ABLATIONS@@": ablations, "@@DIAG_NESTED@@": pretty,
                 "@@PROGRAMS@@": programs(),
                 "@@STDLIB_LINE@@": stdlib_line()}.items():
        src = src.replace(k, v)
    assert "@@" not in src, re.findall(r"@@\w+@@", src)
    return src


if __name__ == "__main__":
    out = build()
    if "--check" in sys.argv:
        ok = (ROOT / "SPEC.md").exists() and (ROOT / "SPEC.md").read_text() == out
        print("SPEC.md is up to date" if ok else "SPEC.md is stale: run tools/build_spec.py")
        sys.exit(0 if ok else 1)
    (ROOT / "SPEC.md").write_text(out)
    print(f"wrote SPEC.md ({len(out.splitlines())} lines)")
