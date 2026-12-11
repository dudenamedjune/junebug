"""Prototype of the view phrase grammar (JCP-0001 revision).

The approved grammar in grammar/*.ebnf is not modified. This module parses only the
screen phrase block, with a closed vocabulary, and lowers it to the twelve node kinds.
Lark LALR: a conflict means the grammar is ambiguous and the tests fail.
"""
from lark import Lark, Token, Transformer
from lark.exceptions import UnexpectedInput
from lark.lexer import Lexer

# Words that are tokens, not name parts, except title and line, which also occur inside names.
KEYWORDS = {
    "the": "THE", "a": "A", "an": "AN", "screen": "SCREEN", "shows": "SHOWS",
    "field": "FIELD", "for": "FOR", "hinting": "HINTING", "typing": "TYPING",
    "sets": "SETS", "in": "IN", "small": "SMALL", "print": "PRINT", "as": "AS",
    "error": "ERROR", "label": "LABEL", "body": "BODY", "beside": "BESIDE",
    "each": "EACH", "row": "ROW", "its": "ITS", "then": "THEN", "tapping": "TAPPING",
    "opens": "OPENS", "it": "IT", "button": "BUTTON", "pressing": "PRESSING",
    "submits": "SUBMITS", "retries": "RETRIES", "goes": "GOES", "back": "BACK",
    "switch": "SWITCH", "waiting": "WAITING", "on": "ON", "picture": "PICTURE",
    "of": "OF", "described": "DESCRIBED", "gap": "GAP", "between": "BETWEEN",
    "link": "LINK", "when": "WHEN", "otherwise": "OTHERWISE", "scrolling": "SCROLLING",
    "is": "IS", "rule": "RULE",
}
# title and line are tokens so phrases can see them, and names may contain them.
NAME_TOKENS = {"title": "TITLE", "line": "LINE"}

GRAMMAR = r"""
screen: THE name SCREEN SHOWS NEWLINE INDENT body DEDENT
body: item+
?item: branch | otherwise | scrolling | each | field_line | switch_line | button_line | link_line | plain
branch: WHEN cond NEWLINE INDENT body DEDENT
otherwise: OTHERWISE NEWLINE INDENT body DEDENT
cond: THE name IS name -> matchcond
    | name -> boolcond
scrolling: SCROLLING NEWLINE INDENT body DEDENT
each: EACH WORD WORD AS A ROW ":" ITS nametok "," THEN ITS nametok NEWLINE INDENT TAPPING OPENS IT NEWLINE DEDENT
field_line: field_head NEWLINE INDENT TYPING SETS THE name NEWLINE DEDENT
field_head: A FIELD FOR THE name COMMA HINTING STRING
switch_line: switch_head NEWLINE INDENT SWITCHING SETS THE name NEWLINE DEDENT
switch_head: A SWITCH FOR THE name COMMA STRING
button_line: button_head NEWLINE INDENT press NEWLINE DEDENT
button_head: A BUTTON STRING
link_line: link_head NEWLINE INDENT press NEWLINE DEDENT
link_head: A LINK STRING
press: PRESSING SUBMITS -> submit
     | PRESSING RETRIES -> retry
     | PRESSING GOES BACK -> goback
plain: widget NEWLINE
?widget: title | text | label | picture | gap | rule | waiting
title: THE TITLE STRING
text: THE name tail
tail: COMMA IN SMALL PRINT beside_tail -> caption
    | COMMA AS THE TITLE beside_tail -> roletitle
    | COMMA AS A LABEL beside_tail -> rolelabel
    | COMMA AS AN ERROR beside_tail -> roleerror
    | COMMA AS BODY beside_tail -> rolebody
    | COMMA BESIDE widget -> onlybeside
    | -> plainrole
beside_tail: COMMA BESIDE widget -> hasbeside
           | -> nobeside
label: A LABEL STRING
picture: A PICTURE OF THE name "," DESCRIBED AS THE name
gap: A GAP
rule: A RULE
waiting: WAITING ON STRING
name: nametok+
nametok: WORD | TITLE | LINE | ERROR
%declare THE A AN SCREEN SHOWS FIELD FOR HINTING TYPING SETS IN SMALL PRINT AS ERROR LABEL BODY BESIDE EACH ROW ITS THEN TAPPING OPENS IT BUTTON PRESSING SUBMITS RETRIES GOES BACK SWITCH SWITCHING WAITING ON PICTURE OF DESCRIBED GAP BETWEEN LINK WHEN OTHERWISE SCROLLING IS RULE TITLE LINE WORD STRING NEWLINE INDENT DEDENT
"""

# SWITCHING is used but I forgot it in KEYWORDS. Add it.
KEYWORDS["switching"] = "SWITCHING"


class _Lexer(Lexer):
    def __init__(self, conf):
        pass

    def lex(self, data):
        for tok in data:
            yield tok


class ViewError(Exception):
    def __init__(self, message, line=1):
        super().__init__(message)
        self.line = line


def lex_view(src):
    lines = src.split("\n")
    if lines and lines[-1] == "":
        lines.pop()
    stack = [0]
    out = []
    for index, raw in enumerate(lines):
        line_no = index + 1
        if "\t" in raw:
            raise ViewError("tabs are not allowed", line_no)
        stripped = raw.strip()
        if stripped == "" or stripped.startswith("--"):
            continue
        indent = len(raw) - len(raw.lstrip(" "))
        if indent % 2:
            raise ViewError("indentation must be a multiple of 2 spaces", line_no)
        if indent > stack[-1]:
            if indent != stack[-1] + 2:
                raise ViewError("indent by exactly one level", line_no)
            stack.append(indent)
            out.append(Token("INDENT", "", line_no, 1))
        while indent < stack[-1]:
            stack.pop()
            out.append(Token("DEDENT", "", line_no, 1))
        if indent != stack[-1]:
            raise ViewError("dedent does not match an outer level", line_no)
        column = indent
        i = indent
        while i < len(raw):
            ch = raw[i]
            if ch == " ":
                i += 1
                column = i
                continue
            if raw.startswith("--", i):
                break
            if ch == '"':
                end = raw.find('"', i + 1)
                if end < 0:
                    raise ViewError("unterminated text", line_no)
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
            if ch.isalpha() and ch.islower():
                j = i + 1
                while j < len(raw) and (raw[j].islower() or raw[j].isdigit()):
                    j += 1
                word = raw[i:j]
                kind = KEYWORDS.get(word) or NAME_TOKENS.get(word) or "WORD"
                out.append(Token(kind, word, line_no, i + 1))
                i = j
                continue
            raise ViewError(f"unexpected {ch!r}", line_no)
        out.append(Token("NEWLINE", "\n", line_no, len(raw) + 1))
    while len(stack) > 1:
        stack.pop()
        out.append(Token("DEDENT", "", len(lines) + 1, 1))
    return out


# The grammar above uses "," and ":" as literals. The custom lexer yields COMMA and COLON.
# Rewrite those literals to declared terminals so the external lexer owns them.
GRAMMAR = GRAMMAR.replace('","', "COMMA").replace('":"', "COLON")
GRAMMAR = GRAMMAR.replace(
    "%declare THE",
    "%declare COMMA COLON THE",
)


def _parser():
    return Lark(GRAMMAR, start="screen", parser="lalr", lexer=_Lexer, maybe_placeholders=False)


PARSER = _parser()


def camel(parts):
    parts = list(parts)
    return parts[0] + "".join(part.capitalize() for part in parts[1:])


class Build(Transformer):
    def _call_userfunc(self, tree, new_children=None):
        children = list(new_children if new_children is not None else tree.children)
        if tree.data != "nametok":
            children = [child for child in children if not isinstance(child, Token)]
        return super()._call_userfunc(tree, children)

    def name(self, parts):
        return [str(part) for part in parts]

    def STRING(self, tok):
        return str(tok)

    def WORD(self, tok):
        return str(tok)

    def nametok(self, items):
        return str(items[0])

    def screen(self, items):
        name, body = items
        return {"screen": camel(name), "body": body}

    def body(self, items):
        return list(items)

    def matchcond(self, items):
        field, case = items
        return {"match": camel(field), "case": camel(case)}

    def boolcond(self, items):
        return {"bool": camel(items[0])}

    def branch(self, items):
        cond, body = items
        kind = "otherwise" if cond is None else "when"
        if cond is None:
            return {"kind": "otherwise", "body": body}
        return {"kind": "when", **cond, "body": body}

    def scrolling(self, items):
        return {"kind": "scrolling", "body": items[0]}

    def each(self, items):
        list_name, item, title, subtitle = items
        return {"kind": "each", "list": str(list_name), "item": str(item), "title": str(title), "subtitle": str(subtitle)}

    def field_line(self, items):
        (field, hint), sets = items
        return {"kind": "field", "field": camel(field), "hint": hint, "sets": camel(sets)}

    def field_head(self, items):
        return items[0], items[1]

    def switch_line(self, items):
        (field, label), sets = items
        return {"kind": "switch", "field": camel(field), "label": label, "sets": camel(sets)}

    def switch_head(self, items):
        return items[0], items[1]

    def button_line(self, items):
        label, action = items
        return {"kind": "button", "label": label, "action": action}

    def button_head(self, items):
        return items[0]

    def link_line(self, items):
        label, action = items
        return {"kind": "link", "label": label, "action": action}

    def link_head(self, items):
        return items[0]

    def submit(self, _):
        return "submitting"

    def retry(self, _):
        return "retrying"

    def goback(self, _):
        return "goingBack"

    def plain(self, items):
        return items[0]

    def title(self, items):
        return {"kind": "title", "text": items[-1]}

    def text(self, items):
        name, (role, beside) = items
        node = {"kind": "text", "name": camel(name), "role": role}
        if beside is not None:
            return {"kind": "beside", "left": node, "right": beside}
        return node

    def caption(self, items):
        return ("smallPrint", items[0])

    def roletitle(self, items):
        return ("title", items[0])

    def rolelabel(self, items):
        return ("label", items[0])

    def roleerror(self, items):
        return ("error", items[0])

    def rolebody(self, items):
        return ("body", items[0])

    def onlybeside(self, items):
        return ("body", items[0])

    def plainrole(self, _):
        return ("body", None)

    def hasbeside(self, items):
        return items[0]

    def nobeside(self, _):
        return None

    def otherwise(self, items):
        return {"kind": "otherwise", "body": items[0]}

    def label(self, items):
        return {"kind": "label", "text": items[0]}

    def picture(self, items):
        source, description = items
        return {"kind": "picture", "source": camel(source), "description": camel(description)}

    def gap(self, _):
        return {"kind": "gap"}

    def rule(self, _):
        return {"kind": "rule"}

    def waiting(self, items):
        return {"kind": "waiting", "text": items[0]}


def parse_view(src):
    try:
        tokens = lex_view(src)
    except ViewError:
        raise
    try:
        tree = PARSER.parse(tokens)
    except UnexpectedInput as exc:
        tok = getattr(exc, "token", None)
        line = getattr(tok, "line", 1) or 1
        value = getattr(tok, "value", "end")
        raise ViewError(f"unexpected {value!r}", line) from exc
    return Build().transform(tree)


def node_text(value, role):
    return {"kind": "text", "value": value, "role": role}


def node_ref(name):
    return {"ref": name}


def lower_widget(node, ctx):
    kind = node["kind"]
    if kind == "title":
        return node_text({"lit": node["text"]}, "title")
    if kind == "label":
        return node_text({"lit": node["text"]}, "label")
    if kind == "text":
        return node_text(resolve_ref(node["name"], ctx), node["role"])
    if kind == "beside":
        return {"kind": "stack", "axis": "beside", "children": [lower_widget(node["left"], ctx), lower_widget(node["right"], ctx)]}
    if kind == "picture":
        return {"kind": "picture", "source": resolve_ref(node["source"], ctx), "description": resolve_ref(node["description"], ctx)}
    if kind == "gap":
        return {"kind": "gap", "size": 8}
    if kind == "rule":
        return {"kind": "rule"}
    if kind == "waiting":
        return {"kind": "stack", "axis": "down", "children": [
            {"kind": "waiting", "text": "loading"},
            node_text({"lit": node["text"]}, "smallPrint"),
        ]}
    if kind == "field":
        return {"kind": "field", "field": node["field"], "value": {"state": node["field"]}, "hint": node["hint"]}
    if kind == "switch":
        return {"kind": "switch", "field": node["field"], "value": {"state": node["field"]}, "label": node["label"]}
    if kind == "button":
        return {"kind": "button", "label": node["label"], "enabled": True, "action": {"action": node["action"]}}
    if kind == "link":
        return {"kind": "link", "label": node["label"], "action": {"action": node["action"]}}
    if kind == "scrolling":
        return {"kind": "scrolling", "child": lower_body(node["body"], ctx)}
    if kind == "each":
        return {"kind": "list", "list": node["list"], "item": node["item"], "key": "id",
                "title": node["title"], "subtitle": node["subtitle"], "action": {"action": "opening", "id": "id"}}
    raise ViewError(f"cannot lower {kind}")


def resolve_ref(name, ctx):
    if name in ctx["fields"]:
        return {"state": name}
    if name in ctx["functions"]:
        return {"call": name}
    if name in ctx["payloads"]:
        return {"payload": name}
    raise ViewError(f"{name} is not a field, a function, or a case payload")


def lower_body(items, ctx):
    children = []
    index = 0
    while index < len(items):
        item = items[index]
        if item["kind"] == "when":
            group = [item]
            index += 1
            while index < len(items) and items[index]["kind"] in ("when", "otherwise"):
                group.append(items[index])
                index += 1
            children.append(lower_branches(group, ctx))
            continue
        children.append(lower_widget(item, ctx))
        index += 1
    if len(children) == 1:
        return children[0]
    return {"kind": "stack", "axis": "down", "children": children}


def lower_branches(group, ctx):
    if any(item["kind"] == "otherwise" for item in group):
        if len(group) != 2 or group[0]["kind"] != "when" or "bool" not in group[0] or group[1]["kind"] != "otherwise":
            raise ViewError("when/otherwise is one test and one otherwise")
        test = group[0]
        return {"kind": "if", "test": test["bool"], "then": lower_body(test["body"], ctx), "else": lower_body(group[1]["body"], ctx)}
    arms = []
    for item in group:
        if item["kind"] != "when" or "match" not in item:
            raise ViewError("a match arm is `when the field is case`")
        payload = ["detail"] if item["case"] == "failed" else []
        arm_ctx = {**ctx, "payloads": set(payload)}
        arms.append({"field": item["match"], "case": item["case"], "body": lower_body(item["body"], arm_ctx)})
    return {"kind": "match", "arms": arms}


def derived_actions(tree):
    """Field writes the phrases declare. The handwritten update does not repeat them."""
    found = []

    def walk(items):
        for item in items:
            kind = item["kind"]
            if kind == "field":
                if item["sets"] != item["field"]:
                    raise ViewError(f"typing sets {item['sets']} but the field is {item['field']}")
                found.append({"action": "typing", "field": item["field"], "type": "Text"})
            elif kind == "switch":
                if item["sets"] != item["field"]:
                    raise ViewError(f"switching sets {item['sets']} but the switch is {item['field']}")
                found.append({"action": "switching", "field": item["field"], "type": "Bool"})
            elif kind in ("scrolling",):
                walk(item["body"])
            elif kind == "when":
                walk(item["body"])
            elif kind == "otherwise":
                walk(item["body"])
    walk(tree["body"])
    return found


def logic_names(logic, screen):
    """Fields of the state struct and function names, read from the junebug half."""
    import pathlib
    import sys
    root = pathlib.Path(__file__).resolve().parents[2]
    sys.path.insert(0, str(root / "tools"))
    import tree
    module = tree.build(logic)
    fields = set()
    functions = set()
    for item in module["items"]:
        if not isinstance(item, dict):
            continue
        if item.get("k") == "struct" and item["name"].lower() == screen.lower():
            fields = {member["name"] for member in item["members"] if member.get("k") == "field"}
        if item.get("k") == "fn":
            functions.add(item["name"])
    return {"fields": fields, "functions": functions, "payloads": set(), "state": screen}


def expand_text(src):
    """Print the update arms a phrase declares and the source does not write."""
    lowered = lower_screen(src)
    lines = [f"derived for {lowered['screen']}"]
    if not lowered["derived"]:
        lines.append("  (none)")
    for arm in lowered["derived"]:
        field = arm["field"]
        if arm["action"] == "typing":
            lines.append(f"  typing({field}: Text) => state with ({field}: {field})")
        elif arm["action"] == "switching":
            lines.append(f"  switching({field}: Bool) => state with ({field}: {field})")
        else:
            raise ViewError(f"cannot expand {arm['action']}")
    logic, _view = split_screen(src)
    if "type " not in logic and not logic.lstrip().startswith("to "):
        import logiclang
        core = logiclang.lower_logic(logic)
    else:
        core = logic
    marker = "to update("
    start = core.find(marker)
    if start >= 0:
        rest = core[start:].split("\n", 1)[1]
        lines.append("update arms")
        for line in rest.split("\n"):
            if line.startswith("to "):
                break
            if line.strip():
                lines.append(line)
    return "\n".join(lines) + "\n"


def lower_screen(src):
    logic, view = split_screen(src)
    tree = parse_view(view)
    if "type " not in logic and not logic.lstrip().startswith("to "):
        import logiclang
        logic = logiclang.lower_logic(logic)
    ctx = logic_names(logic, tree["screen"])
    return {"screen": tree["screen"], "tree": lower_body(tree["body"], ctx), "derived": derived_actions(tree)}


def split_screen(src):
    lines = src.splitlines(keepends=True)
    for index, line in enumerate(lines):
        if line.startswith("the ") and line.rstrip().endswith(" screen shows"):
            return "".join(lines[:index]), "".join(lines[index:])
    raise ViewError("a screen file needs `the <name> screen shows`")


def kinds_of(node, found=None):
    found = found if found is not None else set()
    if isinstance(node, dict):
        kind = node.get("kind")
        if kind in ("text", "stack", "list", "button", "field", "picture", "gap", "scrolling", "waiting", "switch", "link", "rule"):
            found.add(kind)
        for value in node.values():
            kinds_of(value, found)
    elif isinstance(node, list):
        for item in node:
            kinds_of(item, found)
    return found


VOCABULARY = [
    "the <name> screen shows",
    "the title \"...\"",
    "the <name>",
    "the <name>, in small print",
    "the <name>, as the title",
    "the <name>, as a label",
    "the <name>, as an error",
    "the <name>, as body",
    "<widget>, beside <widget>",
    "a label \"...\"",
    "a field for the <name>, hinting \"...\"",
    "typing sets the <name>",
    "a switch for the <name>, \"...\"",
    "switching sets the <name>",
    "a button \"...\"",
    "a link \"...\"",
    "pressing submits",
    "pressing retries",
    "pressing goes back",
    "each <list> <item> as a row: its <field>, then its <field>",
    "tapping opens it",
    "scrolling",
    "a picture of the <name>, described as the <name>",
    "waiting on \"...\"",
    "a gap",
    "a rule",
    "when <name>",
    "when the <field> is <case>",
    "otherwise",
]


if __name__ == "__main__":
    import sys
    if len(sys.argv) == 3 and sys.argv[1] == "--expand":
        sys.stdout.write(expand_text(open(sys.argv[2], encoding="utf-8").read()))
    else:
        raise SystemExit("usage: viewlang.py --expand FILE")
