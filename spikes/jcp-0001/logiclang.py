"""Prototype of the logic phrase grammar (JCP-0002).

The approved grammar in grammar/*.ebnf is not modified. A screen's logic half is a
closed phrase list. It lowers to ordinary junebug, which is what the checker,
the purity rule, and the no-shadowing rule already understand. Lark LALR: a
conflict means the grammar is ambiguous.
"""
from lark import Lark, Token, Transformer
from lark.exceptions import UnexpectedInput
from lark.lexer import Lexer

KEYWORDS = {
    "a": "A", "an": "AN", "the": "THE", "is": "IS", "of": "OF", "one": "ONE",
    "with": "WITH", "or": "OR", "and": "AND", "not": "NOT", "when": "WHEN",
    "otherwise": "OTHERWISE", "whose": "WHOSE", "contains": "CONTAINS",
    "ignoring": "IGNORING", "case": "CASE", "by": "BY", "are": "ARE",
    "was": "WAS", "nothing": "NOTHING", "blank": "BLANK", "on": "ON",
    "off": "OFF", "starts": "STARTS", "from": "FROM", "keeps": "KEEPS",
    "it": "IT", "that": "THAT", "as": "AS", "else": "ELSE", "for": "FOR",
    "some": "SOME", "at": "AT", "text": "TEXT", "yes": "YES", "no": "NO",
    "ok": "OK", "again": "AGAIN", "selects": "SELECTS", "accepted": "ACCEPTED",
    "show": "SHOW", "keep": "KEEP", "arrives": "ARRIVES", "fails": "FAILS", "has": "HAS",
    "anything": "ANYTHING", "fills": "FILLS", "in": "IN", "order": "ORDER",
}

GRAMMAR = r"""
program: stmt+
?stmt: a_stmt | an_stmt | the_stmt | opening | submitting | updating

a_stmt: A WORD a_tail
a_tail: IS NEWLINE INDENT slot+ DEDENT -> record
      | IS ONE OF NEWLINE INDENT variant+ DEDENT -> enum
      | STARTS AS NEWLINE INDENT slot+ DEDENT -> startplain
      | STARTS FROM A name AS NEWLINE INDENT slot+ DEDENT -> startfrom
      | WORD FROM A WORD KEEPS THE name AND FILLS THE name COMMA THE name COMMA AND THE name FROM THE WORD COMMA IN THAT ORDER COMMA AND THE WORD IS WORD NEWLINE -> loadedline
      | HAS fields NEWLINE -> hasrecord
      | FOR SOME WORD IS ONE OF NEWLINE INDENT rarm+ DEDENT -> receipt
fields: named (AND named)*
named: article name
an_stmt: AN WORD an_tail
an_tail: IS NEWLINE INDENT slot+ DEDENT -> record
       | IS ONE OF NEWLINE INDENT variant+ DEDENT -> enum
       | IS OK WHEN IT CONTAINS STRING AND IT CONTAINS STRING NEWLINE -> predicate
       | FOR SOME WORD IS ONE OF NEWLINE INDENT earm+ DEDENT -> effect
       | HAS fields NEWLINE -> hasrecord
variant: WORD variant_tail
variant_tail: A WORD NEWLINE -> rhearing
            | COMMA WITH article name NEWLINE -> rpayload
            | WORD NEWLINE -> rtwo
            | NEWLINE -> rbare
slot: article name COMMA value NEWLINE
value: TEXT -> vtext
     | A YES OR NO -> vbool
     | A WORD -> vnamed
     | STRING -> vstring
     | NUMBER -> vnumber
     | OFF -> voff
     | NO -> vno
     | YES -> vyes
     | ON -> von
     | THAT name -> vthat
     | THE WORD OF THE WORD AT NUMBER -> vpiece
     | THE name -> vcopy
     | WORD -> vword
article: A | AN | THE

the_stmt: THE WORD the_after
the_after: IS the_is -> after_is
         | WORD the_rest -> after_word
         | OF the_of -> after_of
the_is: STRING NEWLINE -> cover
      | ACCEPTED WHEN cond NEWLINE -> acceptance
      | NEWLINE INDENT inner DEDENT -> oneblock
the_rest: COMMA IGNORING CASE COMMA ARE THE WORD WORD WHOSE WORD OR WORD CONTAINS THE WORD COMMA OR WORD WORD WHEN THE WORD IS BLANK NEWLINE -> foundinline
        | IS the_is_block -> after_is_block
the_is_block: NEWLINE INDENT inner DEDENT -> twoblock
            | STRING WHEN cond NEWLINE -> whenline
the_of: AN WORD IS THE WORD OF THE WORD WORD WHOSE WORD IS THAT WORD COMMA OR ELSE THE WORD NEWLINE -> lookup
      | A WORD AT AN WORD IS THE WORD WORD ON STRING COMMA AT THAT WORD COMMA OR ELSE STRING NEWLINE -> piece
inner: arm+ -> arms
     | row+ -> rows
arm: WHEN cond COLON result NEWLINE -> whenarm
   | OTHERWISE COLON result NEWLINE -> elsearm
row: WORD COMMA STRING COMMA BY WORD NEWLINE
cond: atom
    | cond AND atom -> both
atom: IT WAS WORD -> submitted
    | THE WORD IS NOT BLANK -> notblank
    | THE WORD IS BLANK -> blank
    | THE WORD IS NOT OK -> notok
    | THE WORD IS OK -> isok
    | THE WORD IS ON -> ison
    | NO WORD WAS WORD -> nonefound
    | NOTHING IS WORD -> nothingselected
    | THE WORD IS WORD -> iscase
result: STRING COMMA OR STRING FOR ONE -> counted
      | WORD STRING -> callresult
      | STRING -> textresult

opening: WORD A WORD SELECTS IT NEWLINE
submitting: WORD WORD IT NEWLINE
updating: WORD IS NEWLINE INDENT uarm+ DEDENT
uarm: WORD STARTS AGAIN FROM STRING NEWLINE -> uretry
    | WHEN THE WORD ARRIVES COMMA SHOW IT NEWLINE -> uarrive
    | WHEN WORD FAILS COMMA SHOW THE WORD NEWLINE -> ufail
    | ANYTHING ELSE KEEPS IT NEWLINE -> uelse
earm: WORD A WORD AND A WORD FOR THAT WORD NEWLINE -> esave
    | WORD SOME WORD FOR THAT WORD NEWLINE -> ewait
    | WORD A WORD FOR THAT WORD NEWLINE -> eone
rarm: OK WITH THAT WORD AND A WORD NEWLINE -> rok
    | WORD WITH THAT WORD AND A WORD NEWLINE -> rfail

name: WORD+
%declare A AN THE IS OF ONE WITH OR AND NOT WHEN OTHERWISE WHOSE CONTAINS IGNORING CASE BY ARE WAS NOTHING BLANK ON OFF STARTS FROM KEEPS IT THAT AS ELSE FOR SOME AT TEXT YES NO OK AGAIN SELECTS ACCEPTED SHOW KEEP ARRIVES FAILS HAS ANYTHING FILLS IN ORDER WORD STRING NUMBER NEWLINE INDENT DEDENT COMMA COLON
"""


class LogicError(Exception):
    def __init__(self, message, line=1):
        super().__init__(message)
        self.line = line


def lex_logic(src):
    lines = src.split("\n")
    if lines and lines[-1] == "":
        lines.pop()
    stack = [0]
    out = []
    for index, raw in enumerate(lines):
        line_no = index + 1
        if "\t" in raw:
            raise LogicError("tabs are not allowed", line_no)
        stripped = raw.strip()
        if stripped == "" or stripped.startswith("--"):
            continue
        indent = len(raw) - len(raw.lstrip(" "))
        if indent % 2:
            raise LogicError("indentation must be a multiple of 2 spaces", line_no)
        if indent > stack[-1]:
            if indent != stack[-1] + 2:
                raise LogicError("indent by exactly one level", line_no)
            stack.append(indent)
            out.append(Token("INDENT", "", line_no, 1))
        while indent < stack[-1]:
            stack.pop()
            out.append(Token("DEDENT", "", line_no, 1))
        if indent != stack[-1]:
            raise LogicError("dedent does not match an outer level", line_no)
        i = indent
        while i < len(raw):
            ch = raw[i]
            if ch == " ":
                i += 1
                continue
            if raw.startswith("--", i):
                break
            if ch == '"':
                end = raw.find('"', i + 1)
                if end < 0:
                    raise LogicError("unterminated text", line_no)
                out.append(Token("STRING", raw[i + 1:end], line_no, i + 1))
                i = end + 1
                continue
            if ch == ",":
                out.append(Token("COMMA", ",", line_no, i + 1))
                i += 1
                continue
            if ch == ":":
                out.append(Token("COLON", ":", line_no, i + 1))
                i += 1
                continue
            if ch.isdigit():
                j = i + 1
                while j < len(raw) and raw[j].isdigit():
                    j += 1
                out.append(Token("NUMBER", raw[i:j], line_no, i + 1))
                i = j
                continue
            if ch.isalpha() and ch.islower():
                j = i + 1
                while j < len(raw) and (raw[j].islower() or raw[j].isdigit()):
                    j += 1
                word = raw[i:j]
                out.append(Token(KEYWORDS.get(word, "WORD"), word, line_no, i + 1))
                i = j
                continue
            raise LogicError(f"unexpected {ch!r}", line_no)
        out.append(Token("NEWLINE", "\n", line_no, len(raw) + 1))
    while len(stack) > 1:
        stack.pop()
        out.append(Token("DEDENT", "", len(lines) + 1, 1))
    return out


def _parser():
    return Lark(GRAMMAR, start="program", parser="lalr", lexer=_Lexer, maybe_placeholders=False)


class _Lexer(Lexer):
    def __init__(self, conf):
        pass

    def lex(self, data):
        for tok in data:
            yield tok


PARSER = _parser()


def camel(parts):
    parts = [str(part) for part in parts]
    return parts[0] + "".join(part.capitalize() for part in parts[1:])


def type_name(word):
    word = str(word)
    return word[0].upper() + word[1:]


HOLES = {
    "{the book id}": "{state.bookId}",
    "{the title of the selected}": "{titleOf(state.selected)}",
}

# Phrase variants that are not the junebug constructor spelled the same way.
VARIANTS = {
    ("opening", "id"): "opening(id: Text)",
    ("failed", "detail"): "failed(detail: Text)",
    ("submitting",): "submitting",
    ("retrying",): "retrying",
    ("going", "back"): "goingBack",
    ("hearing", "receipt"): "hearing(receipt: Receipt of Reply)",
    ("loading",): "loading",
    ("ready",): "ready",
    ("book",): "book",
}

BLOCKS = {
    ("catalog",): "catalog",
    ("status", "line"): "statusLine",
    ("selected", "line"): "selectedLine",
    ("name", "error"): "nameError",
    ("email", "error"): "emailError",
    ("news", "line"): "newsLine",
    ("request",): "request",
}

SCREENS = {"search": "Search", "join": "Join", "detail": "Detail"}


class Build(Transformer):
    def _call_userfunc(self, tree, new_children=None):
        children = list(new_children if new_children is not None else tree.children)
        children = [child for child in children if not isinstance(child, Token) and child is not None]
        return super()._call_userfunc(tree, children)

    def WORD(self, tok):
        return str(tok)

    def STRING(self, tok):
        return str(tok)

    def NUMBER(self, tok):
        return str(tok)

    def name(self, parts):
        return [str(part) for part in parts]

    def article(self, _):
        return None

    def program(self, items):
        return list(items)

    def record(self, items):
        return {"k": "record", "slots": list(items)}

    def enum(self, items):
        return {"k": "enum", "variants": list(items)}

    def a_stmt(self, items):
        return self._named(items)

    def an_stmt(self, items):
        return self._named(items)

    def _named(self, items):
        word, tail = items
        tail = dict(tail)
        if tail["k"] == "predicate":
            tail["noun"] = word
        elif tail["k"] == "loadedline":
            tail["words"] = [word, *tail.pop("rest")]
        elif tail["k"] == "has":
            tail["name"] = word
        elif tail["k"] in ("effect", "receipt"):
            tail["words"] = [word, tail.pop("param")]
        else:
            tail["name"] = word
        return tail

    def variant(self, items):
        word, tail = items
        kind = tail[0]
        if kind == "hear":
            return [word, tail[1]]
        if kind == "pay":
            return [[word], tail[1]]
        if kind == "two":
            return [[word, tail[1]]]
        return [[word]]

    def rhearing(self, items):
        return ("hear", items[0])

    def rpayload(self, items):
        return ("pay", items[0])

    def rtwo(self, items):
        return ("two", items[0])

    def rbare(self, _):
        return ("bare",)

    def the_stmt(self, items):
        first, after = items
        kind = after[0]
        if kind == "is":
            tail = dict(after[1])
            tail["name"] = (first,) if tail["k"] == "block" else first
            return tail
        if kind == "word":
            second, tail = after[1], dict(after[2])
            if tail["k"] in ("block", "whenline"):
                tail["name"] = (first, second)
            else:
                tail["words"] = [first, second, *tail.get("words", [])]
            return tail
        tail = dict(after[1])
        tail["words"] = [first, *tail["words"]]
        return tail

    def after_is(self, items):
        return ("is", items[0])

    def after_word(self, items):
        return ("word", items[0], items[1])

    def after_of(self, items):
        return ("of", items[0])

    def oneblock(self, items):
        return {"k": "block", "body": items[0]}

    def twoblock(self, items):
        return {"k": "block", "body": items[0]}

    def after_is_block(self, items):
        return items[0]

    def whenline(self, items):
        return {"k": "whenline", "text": items[0], "cond": items[1]}

    def hasrecord(self, items):
        return {"k": "has", "fields": items[0]}

    def fields(self, items):
        return list(items)

    def named(self, items):
        return items[0]

    def slot(self, items):
        return {"name": camel(items[0]), "value": items[1]}

    def vtext(self, _):
        return ("type", "Text")

    def vbool(self, _):
        return ("type", "Bool")

    def vnamed(self, items):
        return ("type", type_name(items[0]))

    def vstring(self, items):
        return ("string", fill_holes(items[0]))

    def vnumber(self, items):
        return ("number", items[0])

    def voff(self, _):
        return ("bool", "false", "off")

    def vno(self, _):
        return ("bool", "false", "no")

    def vyes(self, _):
        return ("bool", "true", "yes")

    def von(self, _):
        return ("bool", "true", "on")

    def vthat(self, items):
        return ("param", camel(items[0]))

    def vpiece(self, items):
        # the piece of the body at N. words are piece, body; the number follows.
        return ("piece", items[-1])

    def vcopy(self, items):
        return ("copy", camel(items[0]))

    def vword(self, items):
        return ("word", items[0])

    def arms(self, items):
        return ("arms", list(items))

    def rows(self, items):
        return ("rows", list(items))

    def cond(self, items):
        return items[0]

    def whenarm(self, items):
        return ("when", items[0], items[1])

    def elsearm(self, items):
        return ("else", None, items[0])

    def row(self, items):
        ident, title, author = items
        return (ident, title, author)

    def both(self, items):
        return ("and", items[0], items[1])

    def atom(self, items):
        return items[0]

    def submitted(self, items):
        if items[0] != "submitted":
            raise LogicError("it was submitted")
        return ("submitted",)

    def notblank(self, items):
        return ("notblank", items[0])

    def blank(self, items):
        return ("blank", items[0])

    def notok(self, items):
        return ("notok", items[0])

    def isok(self, items):
        return ("ok", items[0])

    def ison(self, items):
        return ("on", items[0])

    def nonefound(self, items):
        return ("none", items[0], items[1])

    def nothingselected(self, items):
        return ("nothing", items[0])

    def iscase(self, items):
        return ("case", items[0], items[1])

    def counted(self, items):
        return ("counted", items[0], items[1])

    def callresult(self, items):
        return ("call", items[0], items[1])

    def textresult(self, items):
        return ("text", items[0])

    def predicate(self, items):
        return {"k": "predicate", "left": items[0], "right": items[1]}

    def acceptance(self, items):
        return {"k": "acceptance", "cond": items[0]}

    def foundinline(self, items):
        return {"k": "foundinline", "words": list(items)}

    def lookup(self, items):
        return {"k": "lookup", "words": list(items)}

    def piece(self, items):
        return {"k": "piece", "words": list(items)}

    def cover(self, items):
        return {"k": "cover", "text": items[0]}

    def opening(self, items):
        return {"k": "opening", "words": items}

    def submitting(self, items):
        return {"k": "submitting", "words": items}

    def updating(self, items):
        return {"k": "updating", "name": items[0], "arms": items[1:]}

    def uretry(self, items):
        return ("retry", items[0], items[1])

    def uarrive(self, items):
        return ("arrive", items[0])

    def ufail(self, items):
        return ("fail", items[0], items[1])

    def uelse(self, _):
        return ("else",)

    def loadedline(self, items):
        return {"k": "loadedline", "rest": list(items[:2]), "parts": list(items[2:])}

    def startplain(self, items):
        return {"k": "start", "param": None, "slots": list(items)}

    def startfrom(self, items):
        return {"k": "start", "param": camel(items[0]), "slots": list(items[1:])}

    def effect(self, items):
        return {"k": "effect", "param": items[0], "arms": list(items[1:])}

    def esave(self, items):
        return ("save", items)

    def ewait(self, items):
        return ("wait", items)

    def eone(self, items):
        return ("one", items)

    def receipt(self, items):
        return {"k": "receipt", "param": items[0], "arms": list(items[1:])}

    def rok(self, items):
        return ("ok", items)

    def rfail(self, items):
        return ("fail", items)


def fill_holes(text):
    out = text
    for hole, core in HOLES.items():
        out = out.replace(hole, core)
    if "{" in out and "{state." not in out and "{titleOf" not in out and "{found." not in out:
        # a brace that is not one of the listed holes, and not one we just wrote
        raise LogicError(f"unknown hole in {text!r}")
    return out


def need(words, expected, phrase):
    got = tuple(str(word) for word in words)
    if got != tuple(expected):
        raise LogicError(f"{phrase} is not a phrase: {' '.join(got)}")
    return got


def variant_source(parts):
    # parts is a list: either [word, word] for "hearing a receipt" (a was dropped),
    # or [name_list, payload_list] for a payload, or [name_list] for a bare name.
    if len(parts) == 2 and isinstance(parts[0], str):
        key = (parts[0], parts[1])
    elif len(parts) == 2:
        key = (tuple(parts[0]) + tuple(parts[1]))
        key = tuple(parts[0]) + tuple(parts[1])
    else:
        key = tuple(parts[0])
    if key not in VARIANTS:
        shown = " ".join(key)
        raise LogicError(f"{shown} is not an enum phrase")
    return VARIANTS[key]


def lower_cond(node):
    if node[0] == "and":
        return f"{lower_cond(node[1])} and {lower_cond(node[2])}"
    kind = node[0]
    if kind == "submitted":
        return "state.submitted"
    if kind == "blank" and node[1] == "name":
        return "state.name.trimmed.isEmpty"
    if kind == "notblank" and node[1] == "name":
        return "state.name.trimmed.isEmpty is false"
    if kind == "notok" and node[1] == "email":
        return "not emailOk(state.email)"
    if kind == "ok" and node[1] == "email":
        return "emailOk(state.email)"
    if kind == "on" and node[1] == "news":
        return "state.news"
    if kind == "none" and node[1:] == ("book", "found"):
        return "found.isEmpty"
    if kind == "nothing" and node[1] == "selected":
        return "state.selected.isEmpty"
    if kind == "case":
        return node[1] + " " + node[2]
    raise LogicError(f"{kind} is not a condition phrase")


def lower_result(node, style):
    if node[0] == "text":
        return '"' + fill_holes(node[1]) + '"'
    if node[0] == "call" and node[1] == "get" and style == "match":
        return f'[Effect.get(url: "{fill_holes(node[2])}", reply: Reply.book)]'
    raise LogicError("that result is not a phrase for this definition")


def emit_if(fn, state, ret, arms, prelude=""):
    lines = [f"to {fn}(state: {state}) gives {ret}"]
    if prelude:
        lines.append(f"  {prelude}")
    seen_if = False
    for kind, cond, result in arms:
        if kind == "when":
            word = "if" if not seen_if else "else if"
            seen_if = True
            lines.append(f"  {word} {cond}")
        elif kind == "counted":
            plural, singular = result[1], result[2]
            if (plural, singular) != ("{the count} books", "1 book"):
                raise LogicError('the counted phrase is "{the count} books", or "1 book" for one')
            word = "if" if not seen_if else "else if"
            seen_if = True
            lines.append(f"  {word} found.count is 1")
            lines.append(f'    "{singular}"')
            lines.append("  else")
            lines.append('    "{found.count} books"')
            continue
        else:
            lines.append("  else")
        lines.append(f"    {result}")
    return "\n".join(lines)


def emit_slots(type_word, slots, param):
    args = []
    for slot in slots:
        args.append(f"{slot['name']}: {slot_expr(slot['value'])}")
    head = ", ".join(args)
    return f"{type_name(type_word)}({head})"


def slot_expr(value):
    kind = value[0]
    if kind == "string":
        return '"' + value[1] + '"'
    if kind == "bool":
        return value[1]
    if kind == "number":
        return value[1]
    if kind == "word":
        word = value[1]
        if word in ("loading", "ready"):
            return f"Status.{word}"
        raise LogicError(f"{word} is not a value")
    if kind == "param":
        return value[1]
    if kind == "copy":
        return f"state.{value[1]}"
    if kind == "piece":
        return f"piece(body, {value[1]})"
    raise LogicError(f"{kind} is not a slot value here")


def case_word(variant):
    if len(variant) == 2 and isinstance(variant[0], str):
        return variant[0]
    return variant[0][0]


def infer_type(value, enums):
    """A start value has one type, or the field has to say the type itself."""
    kind = value[0]
    if kind == "string":
        return "Text"
    if kind == "number":
        return "Int"
    if kind == "param":
        return "Text"
    if kind == "bool":
        word = value[2]
        owners = [name for name, variants in enums.items() if any(case_word(variant) == word for variant in variants)]
        if owners:
            raise LogicError(f"{word} needs a type")
        return "Bool"
    if kind == "word":
        word = value[1]
        owners = [name for name, variants in enums.items() if any(case_word(variant) == word for variant in variants)]
        if len(owners) != 1:
            raise LogicError(f"{word} needs a type")
        return type_name(owners[0])
    raise LogicError(f"cannot infer a type from {kind}")


def resolve_records(items):
    enums = {item["name"]: item["variants"] for item in items if item["k"] == "enum"}
    starts = {item["name"]: item for item in items if item["k"] == "start"}
    for item in items:
        if item["k"] != "has":
            continue
        start = starts.get(item["name"])
        if start is None:
            raise LogicError(f"a {item['name']} has fields but does not start")
        wanted = [camel(field) for field in item["fields"]]
        got = [slot["name"] for slot in start["slots"]]
        if wanted != got:
            raise LogicError(f"a {item['name']} names {' '.join(wanted)} and starts as {' '.join(got)}")
        item["k"] = "record"
        item["slots"] = [
            {"name": camel(field), "value": ("type", infer_type(slot["value"], enums))}
            for field, slot in zip(item["fields"], start["slots"])
        ]
        del item["fields"]
    return items


def lower_items(items):
    items = resolve_records(items)
    state = None
    status_cases = None
    out = []
    for item in items:
        kind = item["k"]
        if kind == "record":
            if item["name"] in SCREENS:
                state = SCREENS[item["name"]]
            lines = [f"type {type_name(item['name'])} has"]
            for slot in item["slots"]:
                if slot["value"][0] != "type":
                    raise LogicError(f"{slot['name']} needs a type")
                lines.append(f"  {slot['name']}: {slot['value'][1]}")
            out.append("\n".join(lines))
        elif kind == "enum":
            if item["name"] == "status":
                status_cases = item["variants"]
            lines = [f"type {type_name(item['name'])} is one of"]
            for variant in item["variants"]:
                lines.append(f"  {variant_source(variant)}")
            out.append("\n".join(lines))
        elif kind == "block":
            out.append(lower_block(item, status_cases))
        elif kind == "whenline":
            out.append(lower_whenline(item))
        elif kind == "predicate":
            need([item["noun"]], ["email"], "an email is ok")
            out.append(
                "to emailOk(email: Text) gives Bool\n"
                f'  email.contains("{item["left"]}") and email.contains("{item["right"]}")'
            )
        elif kind == "acceptance":
            need([item["name"]], ["join"], "the join is accepted")
            out.append(
                "to accepted(state: Join) gives Bool\n"
                f"  {lower_cond(item['cond'])}"
            )
        elif kind == "foundinline":
            need(
                item["words"],
                ["found", "books", "catalog", "books", "title", "author", "query", "every", "book", "query"],
                "found books",
            )
            out.append(
                "to matches(query: Text) gives List of Book\n"
                "  let needle be query.trimmed.lower\n"
                "  catalog.filter(book => needle.isEmpty or book.title.lower.contains(needle) or book.author.lower.contains(needle))"
            )
            out.append("to found(state: Search) gives List of Book\n  matches(state.query)")
        elif kind == "lookup":
            need(item["words"], ["title", "id", "title", "catalog", "book", "id", "id", "id"], "title of an id")
            out.append(
                "to titleOf(id: Text) gives Text\n"
                "  catalog.filter(book => book.id is id).first.map(book => book.title) or else id"
            )
        elif kind == "piece":
            words = item["words"]
            if [words[0], words[1], words[2], words[3], words[4], words[6]] != ["piece", "body", "index", "body", "split", "index"]:
                raise LogicError("the piece of a body at an index")
            sep, fallback = words[5], words[7]
            out.append(
                "to piece(body: Text, index: Int) gives Text\n"
                f'  body.split("{sep}").at(index) or else "{fallback}"'
            )
        elif kind == "cover":
            need([item["name"]], ["cover"], "the cover")
            out.append(f'to cover(state: Detail) gives Text\n  "{fill_holes(item["text"])}"')
        elif kind == "opening":
            need(item["words"], ["opening", "book"], "opening a book selects it")
            if state != "Search":
                raise LogicError("opening a book belongs to the search")
            out.append(
                "to update(state: Search, action: Action) gives Search\n"
                "  match action\n"
                "    opening(id) => state with (selected: id)"
            )
        elif kind == "submitting":
            need(item["words"], ["submitting", "records"], "submitting records it")
            out.append(
                "to update(state: Join, action: Action) gives Join\n"
                "  match action\n"
                "    submitting => state with (submitted: true)"
            )
        elif kind == "updating":
            need([item["name"]], ["updating"], "updating")
            out.append(lower_updating(item["arms"]))
        elif kind == "loadedline":
            need(item["words"], ["loaded", "book", "body"], "a loaded book")
            parts = item["parts"]
            names = [camel(part) if isinstance(part, list) else part for part in parts]
            if names != ["bookId", "title", "author", "summary", "body", "status", "ready"]:
                raise LogicError("a loaded book keeps the book id and fills the title, the author, and the summary")
            out.append(
                "to loaded(state: Detail, body: Text) gives Detail\n"
                "  Detail(bookId: state.bookId, title: piece(body, 0), author: piece(body, 1), summary: piece(body, 2), status: Status.ready)"
            )
        elif kind == "start":
            out.append(lower_start(item))
        elif kind == "effect":
            out.append(lower_effect(item))
        elif kind == "receipt":
            out.append(lower_receipt(item))
        else:
            raise LogicError(f"cannot lower {kind}")
    return "\n".join(out) + "\n"


def lower_whenline(item):
    name = BLOCKS.get(item["name"])
    if name not in ("nameError", "emailError"):
        raise LogicError("that sentence is a when list")
    built = [
        ("when", lower_cond(item["cond"]), '"' + item["text"] + '"'),
        ("else", None, '""'),
    ]
    return emit_if(name, "Join", "Text", built, "")


def lower_block(item, status_cases=None):
    name = BLOCKS.get(item["name"])
    if name is None:
        raise LogicError(f"{' '.join(item['name'])} is not a definition")
    body = item["body"]
    if name == "catalog":
        if body[0] != "rows":
            raise LogicError("the catalog is a list of books")
        books = ", ".join(
            f'Book(id: "{ident}", title: "{title}", author: "{author}")'
            for ident, title, author in body[1]
        )
        return f"let catalog be [{books}]"
    if body[0] != "arms":
        raise LogicError(f"the {name} definition is a when list")
    arms = body[1]
    if name == "request":
        if not status_cases:
            raise LogicError("a request needs the status cases")
        written = {}
        for arm in arms:
            if arm[0] != "when":
                raise LogicError("a request arm is a when")
            case = lower_cond(arm[1])
            if not case.startswith("status "):
                raise LogicError("a request arm tests the status")
            word = case.split()[1]
            if word in written:
                raise LogicError(f"the status {word} is already a request")
            written[word] = lower_result(arm[2], "match")
        known = [case_word(variant) for variant in status_cases]
        if any(word not in known for word in written):
            raise LogicError("a request arm is not a status")
        if not written:
            raise LogicError("a request names the status that asks")
        lines = ["to request(state: Detail) gives List of (Effect of Reply)", "  match state.status"]
        for variant in status_cases:
            word = case_word(variant)
            result = written.get(word, "[]")
            if word == "failed":
                lines.append(f"    failed(detail) => {result}")
            else:
                lines.append(f"    {word} => {result}")
        return "\n".join(lines)
    spec = {
        "statusLine": ("Search", "Text", "let found be matches(state.query)"),
        "selectedLine": ("Search", "Text", ""),
        "nameError": ("Join", "Text", ""),
        "emailError": ("Join", "Text", ""),
        "newsLine": ("Join", "Text", ""),
    }[name]
    built = []
    for arm in arms:
        if arm[0] == "when":
            built.append(("when", lower_cond(arm[1]), lower_result(arm[2], "if")))
        elif arm[2][0] == "counted":
            if name != "statusLine":
                raise LogicError("a counted phrase belongs to the status line")
            built.append(("counted", None, arm[2]))
        else:
            built.append(("else", None, lower_result(arm[2], "if")))
    return emit_if(name, spec[0], spec[1], built, spec[2])


def lower_start(item):
    state = SCREENS.get(item["name"])
    if state is None:
        raise LogicError(f"a {item['name']} does not start")
    if item["param"] is None:
        head = f"to start gives {state}"
    else:
        head = f"to start({item['param']}: Text) gives {state}"
    return head + "\n  " + emit_slots(item["name"], item["slots"], item["param"])


def lower_updating(arms):
    if [arm[0] for arm in arms] != ["retry", "arrive", "fail", "else"]:
        raise LogicError("updating is retrying, then the book arriving, then loading failing, then anything else keeps it")
    retry, arrive, fail, _default = arms
    if retry[0] != "retry" or retry[1] != "retrying":
        raise LogicError("retrying starts again from a book")
    if arrive != ("arrive", "book"):
        raise LogicError("when the book arrives, show it")
    if fail != ("fail", "loading", "reason"):
        raise LogicError("when loading fails, show the reason")
    river = retry[2]
    return (
        "to update(state: Detail, action: Action) gives Detail\n"
        "  match action\n"
        f'    retrying => start("{river}")\n'
        "    goingBack => state\n"
        "    hearing(receipt) =>\n"
        "      match state.status\n"
        "        loading =>\n"
        "          match receipt\n"
        "            ok(reply, value) => loaded(state, value)\n"
        "            failed(reply, detail) => state with (status: Status.failed(detail: detail))\n"
        "        failed(detail) => state\n"
        "        ready => state"
    )


def lower_effect(item):
    need(item["words"], ["effect", "reply"], "an effect for some reply")
    lines = ["export type Effect of Reply is one of"]
    seen = []
    for arm in item["arms"]:
        if arm[0] == "one":
            verb, noun, reply = arm[1]
            if reply != "reply":
                raise LogicError("an effect is for that reply")
            if (verb, noun) == ("get", "url"):
                lines.append("  get(url: Text, reply: Reply)")
                seen.append("get")
            elif (verb, noun) == ("load", "key"):
                lines.append("  load(key: Text, reply: Reply)")
                seen.append("load")
            else:
                raise LogicError(f"{verb} a {noun} is not an effect")
        elif arm[0] == "wait":
            verb, noun, reply = arm[1]
            if (verb, noun, reply) != ("wait", "millis", "reply"):
                raise LogicError("wait some millis for that reply")
            lines.append("  wait(millis: Int, reply: Reply)")
            seen.append("wait")
        elif arm[0] == "save":
            verb, key, value, reply = arm[1]
            if (verb, key, value, reply) != ("save", "key", "value", "reply"):
                raise LogicError("save a key and a value for that reply")
            lines.append("  save(key: Text, value: Text, reply: Reply)")
            seen.append("save")
    if seen != ["get", "wait", "save", "load"]:
        raise LogicError("the effect phrases are get, wait, save, load, in that order")
    return "\n".join(lines)


def lower_receipt(item):
    need(item["words"], ["receipt", "reply"], "a receipt for some reply")
    lines = ["export type Receipt of Reply is one of"]
    seen = []
    for arm in item["arms"]:
        if arm[0] == "ok":
            reply, last = arm[1]
            if (reply, last) != ("reply", "value"):
                raise LogicError("ok with that reply and a value")
            lines.append("  ok(reply: Reply, value: Text)")
            seen.append("ok")
        else:
            verb, reply, last = arm[1]
            if (verb, reply, last) != ("failed", "reply", "detail"):
                raise LogicError("failed with that reply and a detail")
            lines.append("  failed(reply: Reply, detail: Text)")
            seen.append("failed")
    if seen != ["ok", "failed"]:
        raise LogicError("the receipt phrases are ok, then failed")
    return "\n".join(lines)


def parse_logic(src):
    try:
        tokens = lex_logic(src)
    except LogicError:
        raise
    try:
        tree = PARSER.parse(tokens)
    except UnexpectedInput as exc:
        tok = getattr(exc, "token", None)
        line = getattr(tok, "line", 1) or 1
        value = getattr(tok, "value", "end")
        raise LogicError(f"unexpected {value!r}", line) from exc
    return Build().transform(tree)


def lower_logic(src):
    return lower_items(parse_logic(src))


VOCABULARY = [
    "a <name> is / an <name>, text / a yes or no / a <type>",
    "a <name> is one of / <case> / <case>, with a <field>",
    "opening, with an id",
    "submitting",
    "retrying",
    "going back",
    "hearing a receipt",
    "loading",
    "failed, with a detail",
    "ready",
    "book",
    "the catalog is / <id>, \"<title>\", by <author>",
    "a <name> has the <field> and the <field>",
    "the found books, ignoring case, are the catalog books whose title or author contains the query, or every book when the query is blank",
    "the <name> is / when <condition>: <result> / otherwise: <result>",
    "the <name> error is \"...\" when <condition>",
    "when no book was found",
    "otherwise: \"{the count} books\", or \"1 book\" for one",
    "when nothing is selected",
    "when it was submitted and the name is blank",
    "when it was submitted and the email is not ok",
    "when the news is on",
    "when the status is <case>",
    "get \"...\"",
    "an unlisted status asks for nothing",
    "the title of an id is the title of the catalog book whose id is that id, or else the id",
    "an email is ok when it contains \"...\" and it contains \"...\"",
    "the join is accepted when <condition>",
    "the piece of a body at an index is the body split on \"...\", at that index, or else \"...\"",
    "a loaded book from a body keeps the book id and fills the title, the author, and the summary from the body, in that order, and the status is ready",
    "the cover is \"...\"",
    "opening a book selects it",
    "submitting records it",
    "updating is / retrying starts again from \"...\"",
    "when the book arrives, show it",
    "when loading fails, show the reason",
    "anything else keeps it",
    "a <screen> starts as",
    "a detail starts from a book id as",
    "an effect for some reply is one of",
    "get a url for that reply",
    "wait some millis for that reply",
    "save a key and a value for that reply",
    "load a key for that reply",
    "a receipt for some reply is one of",
    "ok with that reply and a value",
    "failed with that reply and a detail",
    "string holes: {the book id}, {the title of the selected}",
]


if __name__ == "__main__":
    import sys
    sys.stdout.write(lower_logic(open(sys.argv[1], encoding="utf-8").read()))
