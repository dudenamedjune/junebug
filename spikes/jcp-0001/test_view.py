"""Golden tests for the view phrase grammar. Lark LALR: construction fails if a grammar conflicts."""
import json
import pathlib
import sys

from lark import Lark

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import viewlang

ROOT = pathlib.Path(__file__).resolve().parent
SCREENS = ROOT / "screens"
GOLDEN = ROOT / "golden" / "lowered.json"
CANDIDATES = ROOT / "candidates"
PRIMITIVES = {"text", "stack", "list", "button", "field", "picture", "gap", "scrolling", "waiting", "switch", "link", "rule"}

SENTENCES = r"""
start: sentence+
sentence: title | field | status | rows
title: "the" WORD "screen" "shows" "the" "title" STRING "."
field: "under" "that" "," "a" "field" "for" "the" WORD "hints" STRING "," "and" "typing" "sets" "the" WORD "."
status: "under" "that" "," "the" words "appears" "in" "small" "print" "," "beside" "the" words "."
rows: "under" "that" "," "each" WORD WORD "appears" "as" "a" "row" "of" "its" WORD "," "then" "its" WORD "," "and" "tapping" "it" "opens" "it" "."
words: WORD+
WORD: /[a-z]+/
STRING: /"[^"]*"/
%ignore /[ \t\n]+/
"""

STAGE = r"""
start: line+
line: scene | title | field | hint | typing | status | rows | tap
scene: "scene" "the" WORD "screen" "."
title: "the" "title" "is" STRING "."
field: "a" "field" "for" "the" WORD "."
hint: "the" "hint" "is" STRING "."
typing: "typing" "sets" "the" WORD "."
status: "the" words "," "in" "small" "print" "." "beside" "it" "," "the" words "."
rows: "each" WORD WORD "enters" "as" "a" "row" "." "its" WORD "," "then" "its" WORD "."
tap: "tapping" "the" WORD "opens" "it" "."
words: WORD+
WORD: /[a-z]+/
STRING: /"[^"]*"/
%ignore /[ \t\n]+/
"""


def load(name):
    return (SCREENS / name).read_text()


def main():
    lowered = {name: viewlang.lower_screen(load(name)) for name in ("join.jb", "search.jb", "detail.jb")}
    kinds = set()
    for tree in lowered.values():
        kinds |= viewlang.kinds_of(tree["tree"])
    missing = PRIMITIVES - kinds
    if missing:
        raise SystemExit(f"lowered screens miss primitives {sorted(missing)}")
    text = json.dumps(lowered, indent=2) + "\n"
    if not GOLDEN.exists():
        GOLDEN.write_text(text)
    elif GOLDEN.read_text() != text:
        raise SystemExit("lowered.json does not match the screens")
    search = load("search.jb")
    if "edit(" in search.split("the search screen shows")[0]:
        raise SystemExit("the handwritten search update still contains the derived edit arm")
    bad = 'the search screen shows\n  print "no"\n'
    try:
        viewlang.parse_view(bad)
    except viewlang.ViewError:
        pass
    else:
        raise SystemExit("an effect word in a view was accepted")
    sentences = Lark(SENTENCES, parser="lalr")
    sentences.parse((CANDIDATES / "search-sentences.jb").read_text())
    stage = Lark(STAGE, parser="lalr")
    stage.parse((CANDIDATES / "search-stage.jb").read_text())
    expanded = viewlang.expand_text(search)
    if "typing(query: Text) => state with (query: query)" not in expanded:
        raise SystemExit(expanded)
    if "opening(id) => state with (selected: id)" not in expanded:
        raise SystemExit(expanded)
    join = viewlang.expand_text(load("join.jb"))
    for arm in ("typing(name: Text)", "typing(email: Text)", "switching(news: Bool)"):
        if arm not in join:
            raise SystemExit(join)
    detail = viewlang.expand_text(load("detail.jb"))
    if not detail.split("update arms", 1)[0].rstrip().endswith("(none)"):
        raise SystemExit("detail has no derived arm")
    for arm in (
        'retrying => start("river")',
        "goingBack => state",
        "hearing(receipt) =>",
        "ok(reply, value) => loaded(state, value)",
        "failed(reply, detail) => state with (status: Status.failed(detail: detail))",
    ):
        if arm not in detail:
            raise SystemExit(detail)
    print("view phrases: 3 screens lower, golden matches, effect word rejected, two other candidates parse")


if __name__ == "__main__":
    main()
