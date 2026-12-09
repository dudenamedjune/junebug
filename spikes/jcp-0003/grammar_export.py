"""Export the closed grammars as Lark, GBNF, and JSON Schema.

Two grammars:

- phrase logic and phrase view, the closed screen language (JCP-0002)
- the core language, generated from grammar/syntax.ebnf the same way tools/parser.py does

GBNF is token-level. INDENT and DEDENT come from the existing lexer; a character
grammar cannot see them. The JSON Schema encodes the same productions as a tree
of token names, which is the form a JSON-schema constrained decoder can check.
"""
import json
import sys
from pathlib import Path

from lark.grammar import NonTerminal, Terminal

ROOT = Path(__file__).resolve().parents[2]
SPIKE = Path(__file__).resolve().parent
OUT = SPIKE / "grammar"
sys.path.insert(0, str(ROOT / "spikes" / "jcp-0001"))
sys.path.insert(0, str(ROOT / "tools"))

import logiclang  # noqa: E402
import viewlang  # noqa: E402
import parser as core_parser  # noqa: E402


def rules_of(parser):
    out = []
    for rule in parser.rules:
        rhs = []
        for sym in rule.expansion:
            if isinstance(sym, (Terminal, NonTerminal)):
                rhs.append(sym.name)
            else:
                rhs.append(str(sym))
        out.append((rule.origin.name, tuple(rhs)))
    return out


def nonterminals(rules):
    return {lhs for lhs, _ in rules}


def to_gbnf(rules, start, comments):
    lines = [
        "# token-level GBNF for llama.cpp. Terminals are lexer token names.",
        "# The indentation lexer is not in this file: it emits INDENT, DEDENT, NEWLINE.",
    ]
    lines.extend(f"# {line}" for line in comments)
    grouped = {}
    order = []
    for lhs, rhs in rules:
        if lhs not in grouped:
            grouped[lhs] = []
            order.append(lhs)
        grouped[lhs].append(rhs)
    # llama.cpp wants the first rule to be the start. Name it root.
    lines.append(f"root ::= {start}")
    for lhs in order:
        alts = []
        for rhs in grouped[lhs]:
            alts.append(" ".join(rhs) if rhs else "")
        lines.append(f"{lhs} ::= " + " | ".join(alts))
    return "\n".join(lines) + "\n"


def _child_schema(alts, non):
    branches = []
    for rhs in alts:
        prefix = []
        for sym in rhs:
            if sym in non:
                prefix.append({"$ref": f"#/$defs/{sym}"})
            else:
                prefix.append({"const": sym})
        branches.append({
            "type": "array",
            "prefixItems": prefix,
            "minItems": len(prefix),
            "maxItems": len(prefix),
        })
    return branches[0] if len(branches) == 1 else {"oneOf": branches}


def _rule_schema(lhs, alts, non):
    return {
        "type": "object",
        "required": ["r", "c"],
        "properties": {
            "r": {"const": lhs},
            "c": _child_schema(alts, non),
        },
    }


def to_schema(rules, start):
    non = nonterminals(rules) | {"root"}
    grouped = {}
    for lhs, rhs in rules:
        grouped.setdefault(lhs, []).append(list(rhs))
    defs = {lhs: _rule_schema(lhs, alts, non) for lhs, alts in grouped.items()}
    # llama.cpp GBNF starts at `root`. The tree the proof builds is that root.
    defs["root"] = _rule_schema("root", [[start]], non)
    return {
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": f"junebug-{start}",
        "title": f"junebug {start} token tree",
        "$ref": "#/$defs/root",
        "$defs": defs,
    }


def to_productions(rules, start, terminals):
    productions = [{"lhs": "root", "rhs": [start]}]
    productions += [{"lhs": lhs, "rhs": list(rhs)} for lhs, rhs in rules]
    return {"start": "root", "language": start, "terminals": sorted(terminals), "productions": productions}


def terminals_of(rules):
    non = nonterminals(rules)
    terms = set()
    for _, rhs in rules:
        for sym in rhs:
            if sym not in non:
                terms.add(sym)
    return terms


def write_grammar(name, source, parser, start, comments):
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / f"{name}.lark").write_text(source)
    rules = rules_of(parser)
    (OUT / f"{name}.gbnf").write_text(to_gbnf(rules, start, comments))
    terms = terminals_of(rules)
    (OUT / f"{name}.grammar.json").write_text(json.dumps(to_productions(rules, start, terms), indent=2) + "\n")
    (OUT / f"{name}.schema.json").write_text(json.dumps(to_schema(rules, start), indent=2) + "\n")
    return rules


def export_all():
    logic_parser = logiclang._parser()
    view_parser = viewlang._parser()
    core, names = core_parser.parser()
    write_grammar(
        "phrase-logic",
        logiclang.GRAMMAR,
        logic_parser,
        "program",
        ["phrase logic, JCP-0002 candidate A"],
    )
    write_grammar(
        "phrase-view",
        viewlang.GRAMMAR,
        view_parser,
        "screen",
        ["inventory view phrases, glossary kinds"],
    )
    lark_src, _ = core_parser.to_lark()
    comments = [f"{token} {surface}" for surface, token in sorted(names.items(), key=lambda kv: kv[1])]
    write_grammar("core", lark_src, core, "module", comments)
    (OUT / "core.tokens.json").write_text(json.dumps(names, indent=2, sort_keys=True) + "\n")
    return {
        "phrase-logic": str(OUT / "phrase-logic.gbnf"),
        "phrase-view": str(OUT / "phrase-view.gbnf"),
        "core": str(OUT / "core.gbnf"),
    }


if __name__ == "__main__":
    for name, path in export_all().items():
        print(f"wrote {name} -> {path}")
