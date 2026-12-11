"""Golden tests for the logic phrase grammar. The lowered junebug matches the JCP-0001 logic."""
import pathlib
import sys

from lark import Lark

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import logiclang
import printer
import tree
import viewlang

SCREENS = pathlib.Path(__file__).resolve().parent / "screens"
TOKENS = pathlib.Path(__file__).resolve().parent / "tokens"
CANDIDATES = pathlib.Path(__file__).resolve().parent / "candidates"

LEDGER = r"""
start: book search action catalog rows books found status srows title selected open begin
book: "book" PIPE "id" "text" PIPE "title" "text" PIPE "author" "text"
search: "search" PIPE "query" "text" PIPE "selected" "text"
action: "action" PIPE "open" "id"
catalog: "catalog"
rows: row row row row
row: WORD PIPE STRING PIPE WORD
books: "books" "=" "catalog" "where" "title" TILDE "query" "or" "author" TILDE "query"
found: "found" "=" "books"
status: "status"
srows: srow srow srow
srow: ATOM PIPE STRING
title: "title" "id" "=" "title" "where" "id" "else" "id"
selected: "selected" "blank" PIPE "else" PIPE "selected" LBRACE "title" RBRACE
open: "open" "id" ARROW "selected" "=" "id"
begin: "start" PIPE "query" ESC PIPE "selected" ESC
PIPE: "|"
TILDE: "~"
ARROW: "->"
LBRACE: "{"
RBRACE: "}"
ATOM: /[a-z0-9]+/
WORD: /[a-z]+/
STRING: /"[^"]*"/
ESC: /""/
%ignore /[ \t\n]+/
"""

QUESTIONS = r"""
start: book memory happen shelf match found status title selected opening fresh
book: "what" "is" "a" "book" Q "an" "id" "," "a" "title" "," "and" "an" "author" DOT
memory: "what" "does" "a" "search" "remember" Q "the" "query" "and" "the" "selected" "id" DOT
happen: "what" "can" "happen" Q "opening" "a" "book" DOT
shelf: "what" "is" "on" "the" "shelf" Q item item item item
item: STRING "by" WORD "," "id" WORD DOT
match: "which" "books" "match" "a" "query" Q "the" "shelf" "books" "whose" "title" "or" "author" "contains" "the" "query" "," "ignoring" "case" DOT
found: "which" "books" "are" "found" Q "the" "books" "that" "match" "the" "query" DOT
status: "what" "does" "the" "status" "line" "say" Q none one many
none: "when" "none" "match" "," "no" "books" "match" DOT
one: "when" "one" "matches" "," "1" "book" DOT
many: "when" "many" "match" "," "the" "count" "and" "then" "books" DOT
title: "what" "is" "the" "title" "of" "an" "id" Q "the" "title" "of" "the" "book" "with" "that" "id" "," "or" "else" "the" "id" DOT
selected: "what" "does" "the" "selected" "line" "say" Q "when" "nothing" "is" "selected" "," "nothing" DOT "otherwise" "selected" "," "then" "the" "title" DOT
opening: "what" "does" "opening" "a" "book" "do" Q "it" "selects" "that" "book" DOT
fresh: "what" "is" "a" "new" "search" Q "an" "empty" "query" "and" "nothing" "selected" DOT
Q: "?"
DOT: "."
STRING: /"[^"]*"/
WORD: /[a-z]+/
%ignore /[ \t\n]+/
"""


def semantic(src):
    built = tree.build(src)
    built["items"] = [item for item in built["items"] if item.get("k") not in ("comment", "blank")]
    return printer.render(built)


def logic_of(src):
    if " screen shows" in src:
        return viewlang.split_screen(src)[0]
    return src


def as_previous(name, src):
    """Fold glossary names back to the JCP-0001 spellings. The tree must still match."""
    src = (
        src.replace("to piece(", "to part(")
        .replace("piece(body", "part(body")
        .replace("wait(millis", "delay(millis")
        .replace("opening(id", "open(id")
        .replace("goingBack", "back")
        .replace("hearing(", "host(")
        .replace("submitting", "submit")
        .replace("retrying", "retry")
    )
    if name == "effects.jb":
        src = (
            src.replace("Effect of Reply", "Effect of R")
            .replace("Receipt of Reply", "Receipt of R")
            .replace("reply: Reply", "reply: R")
        )
    return src


def main():
    for name in ("search.jb", "join.jb", "detail.jb", "effects.jb"):
        new = logiclang.lower_logic(logic_of((SCREENS / name).read_text()))
        old = logic_of((TOKENS / f"phrase-{name}").read_text())
        if semantic(as_previous(name, new)) != semantic(old):
            raise SystemExit(f"{name} does not lower to the previous logic\n{new}")
    try:
        logiclang.lower_logic('the books eating a query, ignoring case, are the catalog books whose title or author contains the query, or every book when the query is blank\n')
    except logiclang.LogicError:
        pass
    else:
        raise SystemExit("an unlisted collection verb was accepted")
    try:
        logiclang.lower_logic('print "no"\n')
    except logiclang.LogicError:
        pass
    else:
        raise SystemExit("print is not a logic phrase")
    items = logiclang.resolve_records(logiclang.parse_logic(
        "a counter has the count\n"
        "a counter starts as\n"
        "  the count, 4\n"
    ))
    record = next(item for item in items if item["k"] == "record")
    if record["slots"] != [{"name": "count", "value": ("type", "Int")}]:
        raise SystemExit(f"a number did not infer Int: {record}")
    for label, src in (
        ("two enums", "a color is one of\n  red\na paint is one of\n  red\na sample has the chosen\na sample starts as\n  the chosen, red\n"),
        ("unknown word", "a note has the label\na note starts as\n  the label, hello\n"),
        ("keep line", "updating is\n  going back keeps it\n"),
        ("nothing arm", "the request is\n  when the status is failed: nothing\n"),
    ):
        try:
            logiclang.lower_logic(src)
        except logiclang.LogicError:
            pass
        else:
            raise SystemExit(f"{label} was accepted")
    Lark(LEDGER, parser="lalr").parse((CANDIDATES / "logic-ledger.jb").read_text())
    Lark(QUESTIONS, parser="lalr").parse((CANDIDATES / "logic-questions.jb").read_text())
    expanded = viewlang.expand_text((SCREENS / "search.jb").read_text())
    if "typing(query: Text) => state with (query: query)" not in expanded:
        raise SystemExit(expanded)
    print("logic phrases: 4 modules lower to the previous junebug, two other candidates parse")


if __name__ == "__main__":
    main()
