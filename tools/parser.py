"""Earley parser generated directly from grammar/syntax.ebnf. A throwaway reference parser for the spec;
the real compiler is phase 2."""
import pathlib, functools
from lark import Lark, Token
from lark.lexer import Lexer
import ebnf
from syntax import ENGLISH, spell
from lexer import lex, LexError

ROOT = pathlib.Path(__file__).resolve().parent.parent
TOKENS = ["LNAME", "UNAME", "INT", "FLOAT", "TEXT", "TEXT_HEAD", "TEXT_MID", "TEXT_TAIL",
          "COMMENT", "NEWLINE", "INDENT", "DEDENT", "BLANK"]


@functools.lru_cache(None)
def rules():
    return ebnf.parse((ROOT / "grammar/syntax.ebnf").read_text())


def literals():
    return sorted({t for b in rules().values() for t in ebnf.terminals(b)})


def to_lark(view=ENGLISH):
    names = {}
    def tname(surface):
        if surface not in names:
            names[surface] = f"T{len(names)}"
        return names[surface]
    def conv(a):
        k = a[0]
        if k == "nt":
            return a[1]
        if k == "t":
            s = spell(view, a[1])
            return None if s is None else tname(s)
        if k == "seq":
            parts = [p for p in (conv(x) for x in a[1]) if p]
            return " ".join(parts) if parts else None
        if k == "alt":
            parts = [conv(x) for x in a[1]]
            return "(" + " | ".join(p if p else "" for p in parts) + ")"
        if k == "opt":
            c = conv(a[1]); return f"[{c}]" if c else None
        if k == "rep":
            c = conv(a[1]); return f"({c})*" if c else None
        raise ValueError(k)
    out = []
    for n, body in rules().items():
        out.append(f"{n}: {conv(body) or ''}")
    for s, t in names.items():
        out.append(f'{t}: "{s}"')
    out.append("%declare " + " ".join(TOKENS))
    return "\n".join(out), names


class _Lexer(Lexer):
    def __init__(self, conf):
        pass
    def lex(self, data):
        for t in data:
            yield t


@functools.lru_cache(None)
def parser(ambiguity="resolve"):
    g, names = to_lark(ENGLISH)
    p = Lark(g, start="module", parser="earley", lexer=_Lexer, ambiguity=ambiguity,
             propagate_positions=False, maybe_placeholders=False)
    return p, names


# what an engineer or agent coming from ts, swift or python types by habit, and the junebug spelling (SPEC §7.4)
FOREIGN_SYMBOLS = {"==": ("`is`", "is"), "!=": ("`is not`", "is not"), "&&": ("`and`", "and"), "||": ("`or`", "or"),
                   "!": ("`not`", "not"), "%": ("`mod`", "mod"), "??": ("`or else`", "or else"), "->": ("`gives`", "gives"),
                   "=": ("`be` in `let x be …`, or `is one of` in a type", None), "?": ("`if … then … else …`", None)}
FOREIGN_WORDS = {"var": ("JB1003", "every binding is `let NAME be VALUE` and never changes"),
                 "const": ("JB1005", "write `let NAME be VALUE`"),
                 "return": ("JB1004", "a block's last line is its value; exit early with `guard CONDITION else VALUE`"),
                 "fn": ("JB1005", "write `to NAME(params) gives Type`"), "function": ("JB1005", "write `to NAME(params) gives Type`"),
                 "def": ("JB1005", "write `to NAME(params) gives Type`"),
                 "struct": ("JB1005", "write `type NAME has` and list the fields below it"),
                 "class": ("JB1005", "junebug has no classes; write `type NAME has` for a value type, `protocol NAME` for a shared shape"),
                 "enum": ("JB1005", "write `type NAME is one of` and list the cases below it"),
                 "while": ("JB1005", "junebug has no while loop; use `for each`, or recursion"),
                 "import": ("JB1005", "write `use package.module`"),
                 "switch": ("JB1005", "write `match VALUE` with one `pattern => result` arm per line"),
                 "null": ("JB1005", "write `nothing`"), "nil": ("JB1005", "write `nothing`"), "None": ("JB1005", "write `nothing`")}


class ParseError(Exception):
    def __init__(self, msg, line, col, code="JB1001", hint=None, edit=None):
        super().__init__(msg); self.line, self.col, self.code, self.hint, self.edit = line, col, code, hint, edit

    def diagnostic(self, file="<src>"):
        """SPEC §11.4: one json object, with a fix when the correction is mechanical."""
        d = {"code": self.code, "severity": "error", "file": file, "line": self.line, "end_line": self.line,
             "col": self.col, "message": str(self)}
        if self.hint:
            d["because"] = self.hint
        if self.edit:
            d["fix"] = {"title": self.hint, "edits": [self.edit]}
        return d


def tokens_for(src):
    view = ENGLISH
    _, names = parser()
    out = []
    for t in lex(src, view, literals()):
        if t.type == "LIT":
            if t.value not in names:
                raise ParseError(f"{t.value!r} is not a junebug word", t.line, t.col)
            ty = names[t.value]
        else:
            ty = t.type
        tok = Token(ty, t.value)
        tok.line, tok.column = t.line, t.col
        out.append(tok)
    return out


def parse(src, ambiguity="resolve"):
    try:
        toks = tokens_for(src)
    except LexError as e:
        line_text = src.split("\n")[e.line - 1] if e.line - 1 < len(src.split("\n")) else ""
        rest = line_text[e.col - 1:]
        hit = next((sp for sp in sorted(FOREIGN_SYMBOLS, key=len, reverse=True) if rest.startswith(sp)), None)
        if "unexpected character" in str(e) and hit:
            words, repl = FOREIGN_SYMBOLS[hit]
            raise ParseError(f"`{hit}` is another language's spelling", e.line, e.col, code="JB0002",
                             hint=f"write {words}", edit=None if repl is None else
                             {"line": e.line, "col": e.col, "end_col": e.col + len(hit), "text": repl})
        raise ParseError(str(e), e.line, e.col, code="JB0001")
    p, _ = parser(ambiguity)
    try:
        return p.parse(toks)
    except Exception as e:  # lark UnexpectedToken / UnexpectedEOF
        tok = getattr(e, "token", None)
        line = getattr(tok, "line", None) or (toks[-1].line if toks else 1)
        col = getattr(tok, "column", None) or 1
        hint = None
        idx = next((i for i, t in enumerate(toks) if t is tok), None) if tok is not None else None
        starts = ("NEWLINE", "INDENT", "DEDENT", "BLANK")
        def line_start(i):
            return i == 0 or toks[i - 1].type in starts
        if idx is not None and tok.type == "LNAME" and tok.value in FOREIGN_WORDS and line_start(idx):
            code, hint2 = FOREIGN_WORDS[tok.value]
            raise ParseError(f"`{tok.value}` is not a junebug word", tok.line, tok.column, code=code, hint=hint2)
        if idx and toks[idx - 1].type == "LNAME" and line_start(idx - 1):
            first = toks[idx - 1]
            if toks[idx].value in ("be", "="):
                raise ParseError(f"`{first.value} be ...` reassigns a binding", first.line, first.column, code="JB1002",
                                 hint="junebug has no reassignment; bindings never change. make a new binding with `let`, or fold with `reduce`")
            if first.value in FOREIGN_WORDS:
                code, hint2 = FOREIGN_WORDS[first.value]
                raise ParseError(f"`{first.value}` is not a junebug word", first.line, first.column, code=code, hint=hint2)
        raise ParseError(f"unexpected {getattr(tok, 'value', 'end of file')!r}", line, col, hint=hint)
