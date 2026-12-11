"""Prove the exported grammars on the golden files.

A golden phrase file must parse with the Lark file and with the GBNF file, and
its GBNF tree must satisfy the JSON Schema. A known-bad sample must fail all
three. The same bar is applied to the core grammar and the worked examples.
"""
import json
import sys
from pathlib import Path

from lark import Lark, Token, Tree
from lark.exceptions import UnexpectedInput
from lark.lexer import Lexer

from earley import Earley, parse_gbnf
import grammar_export

ROOT = Path(__file__).resolve().parents[2]
SPIKE = Path(__file__).resolve().parent
OUT = SPIKE / "grammar"
sys.path.insert(0, str(ROOT / "spikes" / "jcp-0001"))
sys.path.insert(0, str(ROOT / "tools"))

import logiclang  # noqa: E402
import viewlang  # noqa: E402
import parser as core_parser  # noqa: E402


class _Lexer(Lexer):
    def __init__(self, conf):
        pass

    def lex(self, data):
        for tok in data:
            yield tok


PHRASE_FILES = [
    ROOT / "spikes/jcp-0001/screens/join.jb",
    ROOT / "spikes/jcp-0001/screens/search.jb",
    ROOT / "spikes/jcp-0001/screens/detail.jb",
    ROOT / "spikes/jcp-0001/screens/effects.jb",
]

BAD_PHRASE = 'print "no"\n'
BAD_CORE = "var count be 1\n"


def schema_accepts(schema, node):
    defs = schema["$defs"]

    def eval_schema(value, sch, depth):
        if depth > 400:
            return False
        if "$ref" in sch:
            return eval_schema(value, defs[sch["$ref"].rsplit("/", 1)[-1]], depth + 1)
        if "oneOf" in sch:
            return any(eval_schema(value, branch, depth + 1) for branch in sch["oneOf"])
        if "const" in sch:
            return value == sch["const"]
        if sch.get("type") == "object":
            if not isinstance(value, dict) or value.get("r") != sch["properties"]["r"]["const"]:
                return False
            return eval_schema(value.get("c"), sch["properties"]["c"], depth + 1)
        if sch.get("type") == "array":
            if not isinstance(value, list):
                return False
            prefix = sch.get("prefixItems", [])
            if len(prefix) != len(value):
                return False
            return all(eval_schema(child, item, depth + 1) for child, item in zip(value, prefix))
        return False

    return eval_schema(node, schema, 0)


def load_gbnf(path):
    start, rules = parse_gbnf(path.read_text())
    return Earley(start, rules)


def lark_from(path, start):
    return Lark(path.read_text(), start=start, parser="lalr", lexer=_Lexer, maybe_placeholders=False)


def core_lark():
    return Lark(
        (OUT / "core.lark").read_text(),
        start="module",
        parser="earley",
        lexer=_Lexer,
        ambiguity="resolve",
        maybe_placeholders=False,
    )


def token_types(tokens):
    return [tok.type for tok in tokens]


def phrase_parts(src):
    if " screen shows" in src:
        logic, view = viewlang.split_screen(src)
        return [("phrase-logic", "program", logiclang.lex_logic(logic)),
                ("phrase-view", "screen", viewlang.lex_view(view))]
    return [("phrase-logic", "program", logiclang.lex_logic(src))]


def check_one(label, tokens, lark_parser, earley, schema):
    types = token_types(tokens)
    try:
        lark_parser.parse(tokens)
        lark_ok = True
        lark_err = None
    except (UnexpectedInput, Exception) as exc:
        lark_ok = False
        lark_err = str(exc).splitlines()[0]
    tree = earley.parse(types)
    gbnf_ok = tree is not None
    schema_ok = schema_accepts(schema, tree) if tree is not None else False
    return {
        "label": label,
        "tokens": len(types),
        "lark": lark_ok,
        "gbnf": gbnf_ok,
        "schema": schema_ok,
        "lark_error": lark_err,
    }


def core_tokens(src):
    return core_parser.tokens_for(src)


def golden_core_files():
    files = sorted((ROOT / "examples").glob("[0-9]*/*.jb"))
    ui = ROOT / "spikes/jcp-0001/screens/ui.jb"
    return files + [ui]


def prove():
    grammar_export.export_all()
    logic_lark = lark_from(OUT / "phrase-logic.lark", "program")
    view_lark = lark_from(OUT / "phrase-view.lark", "screen")
    core = core_lark()
    parsers = {"phrase-logic": logic_lark, "phrase-view": view_lark, "core": core}
    earleys = {name: load_gbnf(OUT / f"{name}.gbnf") for name in parsers}
    schemas = {name: json.loads((OUT / f"{name}.schema.json").read_text()) for name in parsers}
    # the exported core names must be the names the lexer maps onto
    exported_names = json.loads((OUT / "core.tokens.json").read_text())
    fresh, _ = core_parser.to_lark()
    if (OUT / "core.lark").read_text() != fresh:
        raise SystemExit("core.lark drifted from grammar/syntax.ebnf")
    _, live_names = core_parser.parser()
    if exported_names != live_names:
        raise SystemExit("core.tokens.json drifted from the core grammar")

    rows = []
    failures = []

    def expect(row, ok):
        rows.append(row)
        good = row["lark"] and row["gbnf"] and row["schema"]
        if good != ok:
            failures.append(row)

    for path in PHRASE_FILES:
        src = path.read_text()
        for name, _start, tokens in phrase_parts(src):
            row = check_one(f"{path.relative_to(ROOT)} [{name}]", tokens, parsers[name], earleys[name], schemas[name])
            expect(row, True)

    bad_logic = logiclang.lex_logic(BAD_PHRASE)
    row = check_one("bad-phrase", bad_logic, logic_lark, earleys["phrase-logic"], schemas["phrase-logic"])
    expect(row, False)

    for path in golden_core_files():
        tokens = core_tokens(path.read_text())
        row = check_one(str(path.relative_to(ROOT)), tokens, core, earleys["core"], schemas["core"])
        expect(row, True)

    try:
        bad_tokens = core_tokens(BAD_CORE)
        row = check_one("bad-core", bad_tokens, core, earleys["core"], schemas["core"])
    except Exception as exc:
        row = {"label": "bad-core", "tokens": 0, "lark": False, "gbnf": False, "schema": False, "lark_error": str(exc)}
    expect(row, False)

    # a tree the schema has no production for
    if schema_accepts(schemas["phrase-logic"], {"r": "root", "c": ["NOT_A_WORD"]}):
        failures.append({"label": "schema-bad-tree", "lark": False, "gbnf": False, "schema": True})

    report = {"rows": rows, "failures": failures, "golden_phrase": [str(p.relative_to(ROOT)) for p in PHRASE_FILES],
              "golden_core": [str(p.relative_to(ROOT)) for p in golden_core_files()],
              "bad_phrase": BAD_PHRASE.strip(), "bad_core": BAD_CORE.strip()}
    ev = SPIKE / "evidence"
    ev.mkdir(exist_ok=True)
    (ev / "grammar.json").write_text(json.dumps(report, indent=2) + "\n")
    if failures:
        for row in failures:
            print("FAIL", json.dumps(row))
        raise SystemExit(1)
    print(f"grammar proof: {len(rows)} checks, 0 failures")
    return report


if __name__ == "__main__":
    prove()
