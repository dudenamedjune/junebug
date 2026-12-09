"""The formatter: syntax tree -> canonical text (`jb fmt`). The token experiments also use it, with options, to price alternative spellings."""
from syntax import ENGLISH

PREC = {"fail": 0, "if": 0, "orelse": 1, "or": 2, "and": 3, "not": 4,
        "eq": 5, "ne": 5, "lt": 5, "le": 5, "gt": 5, "ge": 5,
        "add": 6, "sub": 6, "mul": 7, "div": 7, "mod": 7, "neg": 8, "try": 8}
OPLIT = {"or": "or", "and": "and", "eq": "is", "ne": "is not", "lt": "<", "le": "<=", "gt": ">",
         "ge": ">=", "add": "+", "sub": "-", "mul": "*", "div": "/", "mod": "mod", "orelse": "or else"}
ESC = {"\\": "\\\\", '"': '\\"', "{": "\\{", "}": "\\}", "\n": "\\n", "\t": "\\t"}


def prec(e):
    k = e["k"]
    if k == "bin":
        return PREC[e["op"]]
    if k in PREC:
        return PREC[k]
    if k in ("member", "call", "index", "with"):
        return 9
    return 10


class Printer:
    def __init__(self, **opts):
        self.v = ENGLISH
        self.lex = dict(self.v["lex"]); self.lex.update(opts.get("lex", {}))
        self.tight = opts.get("tight", self.v["tight"])
        self.tight_ops = opts.get("tight_ops", self.tight)
        self.tight_punct = opts.get("tight_punct", self.tight)
        self.unit = opts.get("indent", self.v["indent"])
        self.cmt = opts.get("comment", self.v["comment"])
        self.block_style = opts.get("block", "indent")
        self.type_style = opts.get("types", "of")
        self.pipe = opts.get("pipe", "chain")
        self.lambda_style = opts.get("lambda", "arrow")
        self.spans = {}

    def w(self, lit):
        return self.lex.get(lit, lit)

    def words(self, *lits):
        return " ".join(s for s in (self.w(l) for l in lits) if s)

    # spacing helpers
    def sym(self, s):
        """binary symbol: spaced (words always spaced). `tight_ops` exists only for the token experiments."""
        if s is None:
            return " "
        if s[0].isalpha() or not self.tight_ops:
            return f" {s} "
        return s

    def comma(self):
        return "," if self.tight_punct else ", "

    def colon(self):
        return ":" if self.tight_punct else ": "

    # types --------------------------------------------------------------
    def type(self, t):
        k = t["k"]
        br = self.type_style == "brackets"
        if k == "tname":
            n = (t["module"] + "." if "module" in t else "") + t["name"]
            if "args" not in t:
                return n
            if br:
                return n + "[" + self.comma().join(self.type(a) for a in t["args"]) + "]"
            return n + " " + self.w("of") + " " + f" {self.w('and')} ".join(self.type_arg(a) for a in t["args"])
        if k == "tmaybe":
            return self.base(t["of"]) + ("?" if br else f" {self.w('or')} {self.w('nothing')}")
        if k == "tresult":
            if br:
                return f"Result[{self.type(t['ok'])}{self.comma()}{self.type(t['err'])}]"
            return f"{self.base(t['ok'])} {self.w('or')} {self.base(t['err'])}"
        if k == "tfn":
            arrow = "->" if br else self.w("gives")
            return "(" + self.comma().join(self.type(p) for p in t["params"]) + ")" + self.sym(arrow) + self.type(t["gives"])
        raise ValueError(k)

    def base(self, t):
        return self.type(t) if t["k"] == "tname" else "(" + self.type(t) + ")"

    def type_arg(self, t):
        return self.type(t) if t["k"] == "tname" and "args" not in t else "(" + self.type(t) + ")"

    # expressions ----------------------------------------------------------
    def x(self, e, need=0):
        s = self.expr(e)
        return s if prec(e) >= need else "(" + s + ")"

    def text(self, e):
        out = ['"']
        for p in e["parts"]:
            if isinstance(p, str):
                out.append("".join(ESC.get(c, c) for c in p))
            else:
                out.append("{" + self.expr(p) + "}")
        return "".join(out) + '"'

    def args(self, args):
        out = []
        for a in args:
            v = a["value"]
            s = self.lam(v) if v["k"] == "lambda" else self.expr(v)
            out.append((a["label"] + self.colon() + s) if "label" in a else s)
        return "(" + self.comma().join(out) + ")"

    def lam(self, v):
        ps = v["params"]
        if self.lambda_style == "each":
            return "each " + " and ".join(ps) + " gives " + self.expr(v["body"])
        if self.lambda_style == "fn":
            return "fn(" + self.comma().join(ps) + ") " + self.expr(v["body"])
        head = ps[0] if len(ps) == 1 else "(" + self.comma().join(ps) + ")"
        return head + self.sym("=>") + self.expr(v["body"])

    def expr(self, e):
        k = e["k"]
        if k == "int":
            return str(e["v"])
        if k == "float":
            return e["v"]
        if k == "text":
            return self.text(e)
        if k == "bool":
            return self.w("true" if e["v"] else "false")
        if k == "nothing":
            return self.w("nothing")
        if k == "self":
            return self.w("self")
        if k in ("name", "tref"):
            return e["v"]
        if k == "list":
            return "[" + self.comma().join(self.expr(i) for i in e["items"]) + "]"
        if k == "member":
            return self.x(e["obj"], 9) + "." + e["name"]
        if k == "call":
            return self.x(e["fn"], 9) + self.args(e["args"])
        if k == "index":
            return self.x(e["obj"], 9) + "[" + self.expr(e["idx"]) + "]"
        if k == "with":
            fs = self.comma().join(f["name"] + self.colon() + self.expr(f["value"]) for f in e["fields"])
            return self.x(e["obj"], 9) + f" {self.w('with')} (" + fs + ")"
        if k == "neg":
            return "-" + self.x(e["x"], 8)
        if k == "try":
            return self.w("try") + " " + self.x(e["x"], 8)
        if k == "not":
            n = self.w("not")
            return n + ("" if not n[0].isalpha() else " ") + self.x(e["x"], 4)
        if k == "fail":
            return self.w("fail") + " " + self.expr(e["x"])
        if k == "if":
            out = []
            for i, b in enumerate(e["branches"]):
                out.append(("" if i == 0 else " " + self.w("else") + " ") + self.w("if") + " " + self.expr(b["cond"])
                           + self.sym(self.w("then")) + self.expr(b["body"][0]["expr"]))
            return "".join(out) + " " + self.w("else") + " " + self.expr(e["else"][0]["expr"])
        if k == "bin":
            op = e["op"]; p = PREC[op]
            s = self.sym(self.w(OPLIT[op]))
            if op == "orelse":
                return self.x(e["l"], 2) + s + self.expr(e["r"])
            if p == 5:
                return self.x(e["l"], 6) + s + self.x(e["r"], 6)
            return self.x(e["l"], p) + s + self.x(e["r"], p + 1)
        raise ValueError(k)

    # chains (top-level statement expressions only) -------------------------
    def chain_lines(self, e):
        links = []
        cur = e
        while cur["k"] in ("member", "call", "index", "with"):
            links.append(cur)
            cur = cur["obj"] if cur["k"] != "call" else cur["fn"]
        links.reverse()
        segs = []  # (start_index_of_member, has_lambda)
        for i, l in enumerate(links):
            if l["k"] == "member":
                nxt = links[i + 1] if i + 1 < len(links) else None
                lam = bool(nxt and nxt["k"] == "call" and any(a["value"]["k"] == "lambda" for a in nxt["args"]))
                segs.append((i, lam))
        if sum(1 for _, lam in segs if lam) < 2:
            return None
        first = next(i for i, lam in segs if lam)
        # rebuild: head = everything before link `first`
        head = links[first - 1] if first > 0 else cur
        lines = [self.expr(head) if first > 0 else self.x(cur, 9)]
        breaks = [i for i, _ in segs if i >= first]
        for bi, start in enumerate(breaks):
            end = breaks[bi + 1] if bi + 1 < len(breaks) else len(links)
            s = ""
            for l in links[start:end]:
                if l["k"] == "member":
                    s += "." + l["name"]
                elif l["k"] == "call":
                    s += self.args(l["args"])
                elif l["k"] == "index":
                    s += "[" + self.expr(l["idx"]) + "]"
                else:
                    s += f" {self.w('with')} (" + self.comma().join(f["name"] + self.colon() + self.expr(f["value"]) for f in l["fields"]) + ")"
            if self.pipe == "pipe":
                s = "|> " + s[1:]
            elif self.pipe == "then":
                s = "then " + s[1:]
            lines.append(s)
        return lines

    def top_expr(self, e):
        """expression at statement top: may break into continuation lines."""
        if e["k"] in ("member", "call"):
            cl = self.chain_lines(e)
            if cl:
                return cl
        return [self.expr(e)]

    # statements -----------------------------------------------------------
    def out(self, lines, depth, s, note=None):
        if note is not None:
            s = s + f" {self.cmt}" + (f" {note}" if note else "")
        lines.append(self.unit * depth + s if s else "")

    def emit_expr_line(self, lines, depth, prefix, e, note=None):
        parts = self.top_expr(e)
        if len(parts) == 1:
            self.out(lines, depth, prefix + parts[0], note)
            return
        self.out(lines, depth, prefix + parts[0])
        for p in parts[1:-1]:
            self.out(lines, depth + 1, p)
        self.out(lines, depth + 1, parts[-1], note)

    def open_block(self, header):
        return header + (" {" if self.block_style == "braces" else "")

    def close_block(self, lines, depth):
        if self.block_style == "braces":
            self.out(lines, depth, "}")
        elif self.block_style == "end":
            self.out(lines, depth, "end")

    def block(self, lines, stmts, depth):
        for s in stmts:
            self.stmt(lines, s, depth)

    def let_text(self, s):
        head = self.words("let")
        name = (head + " " if head else "") + s["name"]
        if "type" in s:
            name += self.colon() + self.type(s["type"])
        be = self.w("be")
        return name + self.sym(be)

    def fn_head(self, s):
        h = self.words("export") + " " if s.get("export") else ""
        h += self.w("to") + " " + s["name"]
        if s["params"]:
            h += "(" + self.comma().join(p["name"] + self.colon() + self.type(p["type"]) for p in s["params"]) + ")"
        if "gives" in s:
            g = self.w("gives")
            h += self.sym(g) + self.type(s["gives"]) if self.tight else " " + g + " " + self.type(s["gives"])
        if "where" in s:
            h += " " + self.w("where") + " " + self.comma().join(
                c["var"] + self.colon() + f" {self.w('and')} ".join(c["protocols"]) for c in s["where"])
        return h

    def stmt(self, lines, s, depth):
        start = len(lines)
        self._stmt(lines, s, depth)
        self.spans[id(s)] = (start + 1, len(lines), depth)

    def _stmt(self, lines, s, depth):
        k = s["k"]
        if k == "comment":
            self.out(lines, depth, self.cmt + (" " + s["text"] if s["text"] else ""))
        elif k == "blank":
            lines.append("")
        elif k == "use":
            self.out(lines, depth, self.w("use") + " " + ".".join(s["path"]) + (f" {self.w('as')} " + s["alias"] if "alias" in s else ""), s.get("note"))
        elif k == "let":
            pre = (self.words("export") + " ") if s.get("export") else ""
            self.emit_expr_line(lines, depth, pre + self.let_text(s), s["value"], s.get("note"))
        elif k == "fn":
            if "body" not in s:
                self.out(lines, depth, self.fn_head(s), s.get("note"))
                return
            self.out(lines, depth, self.open_block(self.fn_head(s)), s.get("note"))
            self.block(lines, s["body"], depth + 1)
            self.close_block(lines, depth)
        elif k in ("struct", "enum", "protocol"):
            h = self.words("export") + " " if s.get("export") else ""
            h += self.w("protocol" if k == "protocol" else "type") + " " + s["name"]
            if "vars" in s:
                h += f" {self.w('of')} " + f" {self.w('and')} ".join(s["vars"])
            if "conforms" in s:
                h += self.colon() + self.comma().join(s["conforms"])
            tail = {"struct": "has", "enum": "is one of", "protocol": None}[k]
            if tail and self.w(tail):
                h += " " + self.w(tail)
            self.out(lines, depth, self.open_block(h), s.get("note"))
            for m in s.get("members", s.get("cases", [])):
                self.stmt(lines, m, depth + 1)
            self.close_block(lines, depth)
        elif k == "field":
            self.out(lines, depth, s["name"] + self.colon() + self.type(s["type"]), s.get("note"))
        elif k == "case":
            p = "(" + self.comma().join(x["name"] + self.colon() + self.type(x["type"]) for x in s["params"]) + ")" if "params" in s else ""
            self.out(lines, depth, s["name"] + p, s.get("note"))
        elif k == "test":
            self.out(lines, depth, self.open_block(self.w("test") + " " + self.text({"parts": [s["name"]]})), s.get("note"))
            self.block(lines, s["body"], depth + 1)
            self.close_block(lines, depth)
        elif k == "guard":
            self.out(lines, depth, self.w("guard") + " " + self.expr(s["cond"]) + " " + self.w("else") + " " + self.expr(s["else"]), s.get("note"))
        elif k == "for":
            self.out(lines, depth, self.open_block(self.w("for each") + " " + s["var"] + " " + self.w("in") + " " + self.expr(s["iter"])), s.get("note"))
            self.block(lines, s["body"], depth + 1)
            self.close_block(lines, depth)
        elif k == "if":
            for i, b in enumerate(s["branches"]):
                kw = self.w("if") if i == 0 else self.w("else") + " " + self.w("if")
                if i and self.block_style == "braces":
                    lines.pop(); kw = "} " + kw
                self.out(lines, depth, self.open_block(kw + " " + self.expr(b["cond"])), b.get("note"))
                self.block(lines, b["body"], depth + 1)
                if self.block_style == "braces":
                    self.out(lines, depth, "}")
            if "else" in s:
                kw = self.w("else")
                if self.block_style == "braces":
                    lines.pop(); kw = "} " + kw
                self.out(lines, depth, self.open_block(kw), s.get("else_note"))
                self.block(lines, s["else"], depth + 1)
                if self.block_style == "braces":
                    self.out(lines, depth, "}")
            if self.block_style == "end":
                self.out(lines, depth, "end")
        elif k == "match":
            self.out(lines, depth, self.open_block(self.w("match") + " " + self.expr(s["subject"])), s.get("note"))
            for a in s["arms"]:
                self.stmt(lines, a, depth + 1)
            self.close_block(lines, depth)
        elif k == "arm":
            head = self.pattern(s["pattern"])
            if "guard" in s:
                head += " " + self.w("if") + " " + self.expr(s["guard"])
            if "block" in s:
                self.out(lines, depth, self.open_block(head + self.sym("=>").rstrip()), s.get("note"))
                self.block(lines, s["block"], depth + 1)
                self.close_block(lines, depth)
            else:
                self.emit_expr_line(lines, depth, head + self.sym("=>"), s["value"], s.get("note"))
        elif k == "do":
            e = s["expr"]
            if e["k"] == "if":
                self.stmt(lines, e, depth)  # statement-position if prints in block form
                return
            self.emit_expr_line(lines, depth, "", e, s.get("note"))
        else:
            raise ValueError(k)

    def pattern(self, p):
        k = p["k"]
        if k == "pwild":
            return "_"
        if k == "pnothing":
            return self.w("nothing")
        if k == "plit":
            return self.expr(p["value"]) if p["value"]["k"] != "int" or p["value"]["v"] >= 0 else "-" + str(-p["value"]["v"])
        return p["name"] + ("(" + self.comma().join(p["binders"]) + ")" if "binders" in p else "")

    def module(self, tree):
        lines = []
        for it in tree["items"]:
            self.stmt(lines, it, 0)
        return "\n".join(lines) + "\n"


def render(tree, **opts):
    return Printer(**opts).module(tree)
