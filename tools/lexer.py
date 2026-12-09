"""Lexer: indentation, continuation lines, trivia, text interpolation."""
import re
from syntax import spell

class LexError(Exception):
    def __init__(self, msg, line, col):
        super().__init__(msg); self.line, self.col = line, col

class Tok:
    __slots__ = ("type", "value", "line", "col")
    def __init__(self, type, value, line, col):
        self.type, self.value, self.line, self.col = type, value, line, col
    def __repr__(self):
        return f"{self.type}:{self.value!r}@{self.line}:{self.col}"


def surfaces(view, literals):
    """surface string -> list of canonical literals (agent '=' maps to several)."""
    m = {}
    for lit in literals:
        s = spell(view, lit)
        if s is None:
            continue
        m.setdefault(s, []).append(lit)
    return m


def lex(src, view, literals):
    surf = surfaces(view, literals)
    words = {s for s in surf if re.fullmatch(r"[a-z]+( [a-z]+)*", s)}
    phrases = sorted([s for s in words if " " in s], key=lambda s: -len(s))
    symbols = sorted([s for s in surf if s not in words], key=lambda s: -len(s))
    cprefix = view["comment"]
    unit = view["indent"]
    toks = []
    stack = [0]
    depth = 0  # () [] nesting: newlines ignored inside
    lines = src.split("\n")
    if lines and lines[-1] == "":
        lines.pop()
    pending_blank = False
    first_code_seen = False
    i = 0
    interp = []  # stack of brace depth for text interpolation
    while i < len(lines):
        raw = lines[i]
        ln = i + 1
        stripped = raw.strip(" ")
        if "\t" in raw:
            raise LexError("tabs are not allowed; indent with spaces", ln, raw.index("\t") + 1)
        if stripped == "":
            if depth == 0 and first_code_seen:
                pending_blank = True
            i += 1
            continue
        ind = len(raw) - len(raw.lstrip(" "))
        cont = depth > 0 or (stripped.startswith(".") and not stripped.startswith("..") and toks and toks[-1].type == "NEWLINE")
        if cont and depth == 0:
            toks.pop()  # join with previous logical line
            if toks and toks[-1].type == "COMMENT":
                raise LexError("a continuation line cannot follow a trailing comment", ln, 1)
        if not cont:
            if ind % len(unit):
                raise LexError(f"indentation must be a multiple of {len(unit)} space(s)", ln, 1)
            if ind > stack[-1]:
                if ind != stack[-1] + len(unit):
                    raise LexError("indent by exactly one level", ln, 1)
                stack.append(ind); toks.append(Tok("INDENT", "", ln, 1))
            while ind < stack[-1]:
                stack.pop(); toks.append(Tok("DEDENT", "", ln, 1))
            if ind != stack[-1]:
                raise LexError("dedent does not match any outer level", ln, 1)
            if pending_blank:
                toks.append(Tok("BLANK", "", ln, 1))
            pending_blank = False
        first_code_seen = True
        # scan the line
        j = ind
        s = raw
        while j < len(s):
            c = s[j]
            col = j + 1
            if c == " ":
                j += 1; continue
            if s.startswith(cprefix, j):
                text = s[j + len(cprefix):]
                if text.startswith(" "):
                    text = text[1:]
                toks.append(Tok("COMMENT", text, ln, col)); j = len(s); break
            if c == '"' or (c == "}" and interp and interp[-1] == 0):
                # text segment
                start_kind = "open" if c == '"' else "mid"
                if c == "}":
                    interp.pop()
                j += 1
                buf = []
                while True:
                    if j >= len(s):
                        raise LexError("unterminated text", ln, col)
                    ch = s[j]
                    if ch == "\\":
                        nxt = s[j + 1:j + 2]
                        esc = {"n": "\n", "t": "\t", "\\": "\\", '"': '"', "{": "{", "}": "}"}
                        if nxt not in esc:
                            raise LexError(f"unknown escape \\{nxt}", ln, j + 1)
                        buf.append(esc[nxt]); j += 2; continue
                    if ch == '"':
                        j += 1
                        toks.append(Tok("TEXT" if start_kind == "open" else "TEXT_TAIL", "".join(buf), ln, col)); break
                    if ch == "{":
                        j += 1; interp.append(0)
                        toks.append(Tok("TEXT_HEAD" if start_kind == "open" else "TEXT_MID", "".join(buf), ln, col)); break
                    if ch == "}":
                        raise LexError("write \\} for a literal brace in text", ln, j + 1)
                    buf.append(ch); j += 1
                continue
            m = re.match(r"[0-9]+\.[0-9]+", s[j:])
            if m:
                toks.append(Tok("FLOAT", m.group(0), ln, col)); j += len(m.group(0)); continue
            m = re.match(r"[0-9]+", s[j:])
            if m:
                toks.append(Tok("INT", m.group(0), ln, col)); j += len(m.group(0)); continue
            m = re.match(r"[A-Za-z][A-Za-z0-9]*", s[j:])
            if m:
                w = m.group(0)
                # phrases (multi-word keywords)
                hit = None
                for p in phrases:
                    if s.startswith(p, j) and (j + len(p) == len(s) or not s[j + len(p)].isalnum()):
                        hit = p; break
                if hit:
                    toks.append(Tok("LIT", hit, ln, col)); j += len(hit); continue
                if w in words:
                    toks.append(Tok("LIT", w, ln, col))
                elif w[0].isupper():
                    toks.append(Tok("UNAME", w, ln, col))
                else:
                    toks.append(Tok("LNAME", w, ln, col))
                j += len(w); continue
            for sym in symbols:
                if s.startswith(sym, j):
                    if sym in "([":
                        depth += 1
                    elif sym in ")]":
                        depth -= 1
                    if sym == "{" and interp:
                        interp[-1] += 1
                    toks.append(Tok("LIT", sym, ln, col)); j += len(sym); break
            else:
                if c == "_":
                    toks.append(Tok("LIT", "_", ln, col)); j += 1; continue
                raise LexError(f"unexpected character {c!r}", ln, col)
        if depth == 0:
            toks.append(Tok("NEWLINE", "", ln, len(s) + 1))
        i += 1
    if depth:
        raise LexError("unclosed bracket at end of file", len(lines), 1)
    while len(stack) > 1:
        stack.pop(); toks.append(Tok("DEDENT", "", len(lines) + 1, 1))
    return toks
