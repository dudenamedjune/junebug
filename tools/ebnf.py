"""Tiny ISO-style EBNF reader shared by the checker and the lark generator."""
import re

TOK = re.compile(r'''\(\*.*?\*\)|"[^"]*"|'[^']*'|\?[^?]*\?|[A-Za-z_][A-Za-z0-9_]*|[=|\[\]{}();]|\s+''', re.S)


def tokenize(src):
    out = []
    for m in TOK.finditer(src):
        t = m.group(0)
        if t.isspace() or t.startswith("(*"):
            continue
        out.append(t)
    # sanity: everything consumed
    rest = TOK.sub("", src)
    if rest.strip():
        raise SyntaxError(f"unlexable EBNF text: {rest.strip()[:40]!r}")
    return out


def parse(src):
    """Return ordered dict name -> AST. AST: ('alt',[...])|('seq',[...])|('opt',x)|('rep',x)|('nt',name)|('t',str)|('sp',str)"""
    toks = tokenize(src)
    rules = {}
    i = 0

    def expect(s):
        nonlocal i
        if toks[i] != s:
            raise SyntaxError(f"expected {s!r} got {toks[i]!r} near {toks[max(0,i-5):i+3]}")
        i += 1

    def alt():
        nonlocal i
        items = [seq()]
        while i < len(toks) and toks[i] == "|":
            i += 1
            items.append(seq())
        return items[0] if len(items) == 1 else ("alt", items)

    def seq():
        nonlocal i
        items = []
        while i < len(toks) and toks[i] not in ("|", ")", "]", "}", ";"):
            t = toks[i]
            if t == "(":
                i += 1; x = alt(); expect(")"); items.append(x)
            elif t == "[":
                i += 1; x = alt(); expect("]"); items.append(("opt", x))
            elif t == "{":
                i += 1; x = alt(); expect("}"); items.append(("rep", x))
            elif t[0] in "\"'":
                items.append(("t", t[1:-1])); i += 1
            elif t[0] == "?":
                items.append(("sp", t)); i += 1
            else:
                items.append(("nt", t)); i += 1
        return items[0] if len(items) == 1 else ("seq", items)

    while i < len(toks):
        name = toks[i]; i += 1
        expect("=")
        body = alt()
        expect(";")
        if name in rules:
            raise SyntaxError(f"duplicate rule {name}")
        rules[name] = body
    return rules


def refs(ast, acc=None):
    acc = set() if acc is None else acc
    k = ast[0]
    if k == "nt":
        acc.add(ast[1])
    elif k in ("alt", "seq"):
        for x in ast[1]:
            refs(x, acc)
    elif k in ("opt", "rep"):
        refs(ast[1], acc)
    return acc


def terminals(ast, acc=None):
    acc = [] if acc is None else acc
    k = ast[0]
    if k == "t":
        acc.append(ast[1])
    elif k in ("alt", "seq"):
        for x in ast[1]:
            terminals(x, acc)
    elif k in ("opt", "rep"):
        terminals(ast[1], acc)
    return acc
