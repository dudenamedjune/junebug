"""lark parse tree -> syntax tree (plain dicts; node kinds are listed in SPEC §6). internal: the checker and formatter use it."""
from lark import Tree, Token
import parser as P
from syntax import ENGLISH, spell

KEYWORD_OPS = {"or": "or", "and": "and", "is": "eq", "is not": "ne", "<": "lt", "<=": "le",
               ">": "gt", ">=": "ge", "+": "add", "-": "sub", "*": "mul", "/": "div", "mod": "mod"}


class Builder:
    def __init__(self):
        view = ENGLISH
        _, names = P.parser()
        surf_of = {v: k for k, v in names.items()}  # Tname -> surface
        canon = {}
        for lit in P.literals():
            s = spell(view, lit)
            if s is not None:
                canon.setdefault(s, lit)
        self.lit = lambda tok: canon[surf_of[tok.type]] if tok.type in surf_of else None

    # helpers -------------------------------------------------------------
    def kids(self, t, name=None):
        return [c for c in t.children if isinstance(c, Tree) and (name is None or c.data == name)]

    def toks(self, t, ty=None):
        return [c for c in t.children if isinstance(c, Token) and (ty is None or c.type == ty)]

    def lits(self, t):
        return [self.lit(c) for c in t.children if isinstance(c, Token) and self.lit(c)]

    def note(self, t):
        el = self.kids(t, "end_line")
        if not el:
            return None
        c = self.toks(el[-1], "COMMENT")
        return c[0].value if c else None

    def one(self, t, name):
        k = self.kids(t, name)
        return k[0] if k else None

    def with_note(self, node, t):
        n = self.note(t)
        if n is not None:
            node["note"] = n
        return node

    # module & items --------------------------------------------------------
    def module(self, t):
        return {"k": "module", "items": [self.line(c.children[0]) for c in t.children]}

    def line(self, t):
        if t.data == "trivia":
            return self.trivia(t)
        if t.data == "item":
            return self.item(t)
        if t.data in ("member_line", "req_line", "case_line", "stmt_line", "arm_line"):
            return self.line(self.kids(t)[0]) if self.kids(t) else None
        return getattr(self, t.data)(t)

    def trivia(self, t):
        c = self.toks(t, "COMMENT")
        return {"k": "comment", "text": c[0].value} if c else {"k": "blank"}

    def item(self, t):
        exported = "export" in self.lits(t)
        node = self.line(self.kids(t)[0])
        if exported:
            node["export"] = True
        return node

    def decl(self, t):
        return self.line(self.kids(t)[0])

    def use_decl(self, t):
        path = [x.value for x in self.toks(self.one(t, "module_path"), "LNAME")]
        node = {"k": "use", "path": path}
        alias = self.toks(t, "LNAME")
        if alias:
            node["alias"] = alias[0].value
        return self.with_note(node, t)

    def let_decl(self, t):
        node = {"k": "let", "name": self.toks(t, "LNAME")[0].value}
        ty = self.one(t, "type")
        if ty is not None:
            node["type"] = self.type(ty)
        node["value"] = self.expr(self.one(t, "expr"))
        return self.with_note(node, t)

    def fn_head(self, t):
        node = {"k": "fn", "name": self.toks(t, "LNAME")[0].value, "params": []}
        ps = self.one(t, "params")
        if ps is not None:
            node["params"] = [self.param(p) for p in self.kids(ps, "param")]
        ty = self.one(t, "type")
        if ty is not None:
            node["gives"] = self.type(ty)
        w = self.one(t, "where_clause")
        if w is not None:
            node["where"] = [{"var": self.toks(c, "UNAME")[0].value,
                              "protocols": [x.value for x in self.toks(c, "UNAME")[1:]]}
                             for c in self.kids(w, "constraint")]
        return node

    def param(self, p):
        return {"name": self.toks(p, "LNAME")[0].value, "type": self.type(self.one(p, "type"))}

    def fn_decl(self, t):
        node = self.fn_head(self.one(t, "fn_head"))
        self.with_note(node, t)
        node["body"] = self.block(self.one(t, "block"))
        return node

    def fn_req(self, t):
        return self.with_note(self.fn_head(self.one(t, "fn_head")), t)

    def _type_header(self, t, kind):
        node = {"k": kind, "name": self.toks(t, "UNAME")[0].value}
        tv = self.one(t, "type_vars")
        if tv is not None:
            node["vars"] = [x.value for x in self.toks(tv, "UNAME")]
        cf = self.one(t, "conformance")
        if cf is not None:
            node["conforms"] = [x.value for x in self.toks(cf, "UNAME")]
        return self.with_note(node, t)

    def struct_decl(self, t):
        node = self._type_header(t, "struct")
        node["members"] = [self.line(c.children[0]) for c in self.kids(t, "member_line")]
        return node

    def enum_decl(self, t):
        node = self._type_header(t, "enum")
        node["cases"] = [self.line(c.children[0]) for c in self.kids(t, "case_line")]
        return node

    def protocol_decl(self, t):
        node = self._type_header(t, "protocol")
        node["members"] = [self.line(c.children[0]) for c in self.kids(t, "req_line")]
        return node

    def field_decl(self, t):
        return self.with_note({"k": "field", "name": self.toks(t, "LNAME")[0].value,
                               "type": self.type(self.one(t, "type"))}, t)

    def case_decl(self, t):
        node = {"k": "case", "name": self.toks(t, "LNAME")[0].value}
        ps = self.one(t, "params")
        if ps is not None:
            node["params"] = [self.param(p) for p in self.kids(ps, "param")]
        return self.with_note(node, t)

    def test_decl(self, t):
        node = {"k": "test", "name": self.toks(t, "TEXT")[0].value}
        self.with_note(node, t)
        node["body"] = self.block(self.one(t, "block"))
        return node

    # statements ------------------------------------------------------------
    def block(self, t):
        return [self.line(c.children[0]) for c in self.kids(t, "stmt_line")]

    def stmt(self, t):
        return self.line(self.kids(t)[0])

    def guard_stmt(self, t):
        c, e = self.kids(t, "expr")
        return self.with_note({"k": "guard", "cond": self.expr(c), "else": self.expr(e)}, t)

    def for_stmt(self, t):
        node = {"k": "for", "var": self.toks(t, "LNAME")[0].value, "iter": self.expr(self.one(t, "expr"))}
        self.with_note(node, t)
        node["body"] = self.block(self.one(t, "block"))
        return node

    def if_stmt(self, t):
        br = {"cond": self.expr(self.one(t, "expr")), "body": self.block(self.one(t, "block"))}
        n = self.note(t)
        if n is not None:
            br["note"] = n
        node = {"k": "if", "branches": [br]}
        for ei in self.kids(t, "else_if"):
            b = {"cond": self.expr(self.one(ei, "expr")), "body": self.block(self.one(ei, "block"))}
            n = self.note(ei)
            if n is not None:
                b["note"] = n
            node["branches"].append(b)
        ep = self.one(t, "else_part")
        if ep is not None:
            node["else"] = self.block(self.one(ep, "block"))
            n = self.note(ep)
            if n is not None:
                node["else_note"] = n
        return node

    def match_stmt(self, t):
        node = {"k": "match", "subject": self.expr(self.one(t, "expr"))}
        self.with_note(node, t)
        node["arms"] = [self.line(c.children[0]) for c in self.kids(t, "arm_line")]
        return node

    def arm(self, t):
        node = {"k": "arm", "pattern": self.pattern(self.one(t, "pattern"))}
        g = self.one(t, "expr")
        if g is not None:
            node["guard"] = self.expr(g)
        body = self.one(t, "arm_body")
        if self.one(body, "block") is not None:
            node["block"] = self.block(self.one(body, "block"))
        else:
            node["value"] = self.expr(self.one(body, "expr"))
        return self.with_note(node, body)

    def expr_stmt(self, t):
        return self.with_note({"k": "do", "expr": self.expr(self.one(t, "expr"))}, t)

    # patterns ----------------------------------------------------------------
    def pattern(self, t):
        lits = self.lits(t)
        if self.one(t, "literal_pat") is not None:
            lp = self.one(t, "literal_pat")
            l = self.lits(lp)
            if self.toks(lp, "INT"):
                v = int(self.toks(lp, "INT")[0].value)
                return {"k": "plit", "value": {"k": "int", "v": -v if "-" in l else v}}
            if self.toks(lp, "TEXT"):
                return {"k": "plit", "value": {"k": "text", "parts": [self.toks(lp, "TEXT")[0].value]}}
            return {"k": "plit", "value": {"k": "bool", "v": l[0] == "true"}}
        if lits[:1] == ["_"]:
            return {"k": "pwild"}
        if lits[:1] == ["nothing"]:
            return {"k": "pnothing"}
        node = {"k": "pcase", "name": self.toks(t, "LNAME")[0].value}
        if "(" in lits:
            node["binders"] = [(self.toks(b, "LNAME")[0].value if self.toks(b, "LNAME") else "_")
                               for b in self.kids(t, "binder")]
        return node

    # types ----------------------------------------------------------------
    def type(self, t):
        f = self.one(t, "fn_type")
        if f is not None:
            ts = [self.type(x) for x in self.kids(f, "type")]
            return {"k": "tfn", "params": ts[:-1], "gives": ts[-1]}
        base = self.base_type(self.one(t, "base_type"))
        rhs = self.one(t, "or_rhs")
        if rhs is None:
            return base
        if self.one(rhs, "base_type") is None:
            return {"k": "tmaybe", "of": base}
        return {"k": "tresult", "ok": base, "err": self.base_type(self.one(rhs, "base_type"))}

    def type_name(self, t):
        node = {"k": "tname", "name": self.toks(t, "UNAME")[0].value}
        m = self.toks(t, "LNAME")
        if m:
            node["module"] = m[0].value
        return node

    def base_type(self, t):
        if self.one(t, "type") is not None and self.one(t, "type_name") is None:
            return self.type(self.one(t, "type"))
        node = self.type_name(self.one(t, "type_name"))
        args = [self.type_arg(a) for a in self.kids(t, "type_arg")]
        if args:
            node["args"] = args
        return node

    def type_arg(self, t):
        if self.one(t, "type_name") is not None:
            return self.type_name(self.one(t, "type_name"))
        return self.type(self.one(t, "type"))

    # expressions -----------------------------------------------------------
    def expr(self, t):
        c = self.kids(t)[0]
        return getattr(self, "e_" + c.data)(c)

    def e_expr(self, t):
        return self.expr(t)

    def e_fail_expr(self, t):
        return {"k": "fail", "x": self.expr(self.one(t, "expr"))}

    def e_inline_if(self, t):
        c, a, b = [self.expr(x) for x in self.kids(t, "expr")]
        node = {"k": "if", "branches": [{"cond": c, "body": [{"k": "do", "expr": a}]}]}
        if b["k"] == "if" and b.get("inline"):
            node["branches"] += b["branches"]
            node["else"] = b["else"]
        else:
            node["else"] = [{"k": "do", "expr": b}]
        node["inline"] = True
        return node

    def e_orelse_expr(self, t):
        l = self.e_or_expr(self.one(t, "or_expr"))
        r = self.one(t, "expr")
        return l if r is None else {"k": "bin", "op": "orelse", "l": l, "r": self.expr(r)}

    def _fold(self, t, sub, opname=None):
        parts = []
        for c in t.children:
            if isinstance(c, Tree):
                if c.data in ("add_op", "mul_op", "cmp_op"):
                    parts.append(KEYWORD_OPS[self.lits(c)[0]])
                else:
                    parts.append(getattr(self, "e_" + c.data)(c))
            else:
                l = self.lit(c)
                if l:
                    parts.append(KEYWORD_OPS[l])
        acc = parts[0]
        for i in range(1, len(parts), 2):
            acc = {"k": "bin", "op": parts[i], "l": acc, "r": parts[i + 1]}
        return acc

    def e_or_expr(self, t): return self._fold(t, "and_expr")
    def e_and_expr(self, t): return self._fold(t, "not_expr")
    def e_cmp_expr(self, t): return self._fold(t, "add_expr")
    def e_add_expr(self, t): return self._fold(t, "mul_expr")
    def e_mul_expr(self, t): return self._fold(t, "unary_expr")

    def e_not_expr(self, t):
        if self.one(t, "not_expr") is not None:
            return {"k": "not", "x": self.e_not_expr(self.one(t, "not_expr"))}
        return self.e_cmp_expr(self.one(t, "cmp_expr"))

    def e_unary_expr(self, t):
        u = self.one(t, "unary_expr")
        if u is not None:
            op = self.lits(t)[0]
            return {"k": "neg" if op == "-" else "try", "x": self.e_unary_expr(u)}
        return self.e_postfix_expr(self.one(t, "postfix_expr"))

    def e_postfix_expr(self, t):
        acc = self.e_primary(self.one(t, "primary"))
        for pf in self.kids(t, "postfix"):
            l = self.lits(pf)
            if l[0] == ".":
                acc = {"k": "member", "obj": acc, "name": [x for x in pf.children if isinstance(x, Token) and x.type in ("LNAME", "UNAME")][0].value}
            elif l[0] == "(":
                a = self.one(pf, "args")
                acc = {"k": "call", "fn": acc, "args": [self.arg(x) for x in self.kids(a, "arg")] if a is not None else []}
            elif l[0] == "[":
                acc = {"k": "index", "obj": acc, "idx": self.expr(self.one(pf, "expr"))}
            else:
                fa = self.one(pf, "field_args")
                acc = {"k": "with", "obj": acc, "fields": [
                    {"name": self.toks(f, "LNAME")[0].value, "value": self.expr(self.one(f, "expr"))}
                    for f in self.kids(fa, "field_arg")]}
        return acc

    def arg(self, t):
        node = {}
        if self.toks(t, "LNAME"):
            node["label"] = self.toks(t, "LNAME")[0].value
        lam = self.one(t, "lambda")
        if lam is not None:
            node["value"] = {"k": "lambda",
                             "params": [x.value for x in self.toks(self.one(lam, "lambda_params"), "LNAME")],
                             "body": self.expr(self.one(lam, "expr"))}
        else:
            node["value"] = self.expr(self.one(t, "expr"))
        return node

    def e_primary(self, t):
        for c in t.children:
            if isinstance(c, Token):
                if c.type == "INT":
                    return {"k": "int", "v": int(c.value)}
                if c.type == "FLOAT":
                    return {"k": "float", "v": repr(float(c.value))}
                if c.type == "LNAME":
                    return {"k": "name", "v": c.value}
                if c.type == "UNAME":
                    return {"k": "tref", "v": c.value}
                l = self.lit(c)
                if l in ("true", "false"):
                    return {"k": "bool", "v": l == "true"}
                if l == "nothing":
                    return {"k": "nothing"}
                if l == "self":
                    return {"k": "self"}
        if self.one(t, "text") is not None:
            return self.text(self.one(t, "text"))
        if self.one(t, "list_lit") is not None:
            return {"k": "list", "items": [self.expr(x) for x in self.kids(self.one(t, "list_lit"), "expr")]}
        return self.expr(self.one(t, "expr"))  # parenthesised

    def text(self, t):
        parts = []
        for c in t.children:
            if isinstance(c, Token):
                parts.append(c.value)
            else:
                parts.append(self.expr(c))
        # drop empty literal segments (canonical: parts alternate only as needed)
        return {"k": "text", "parts": [p for p in parts if p != ""]}


def _strip(n):
    if isinstance(n, dict):
        n.pop("inline", None)
        for v in n.values():
            _strip(v)
    elif isinstance(n, list):
        for v in n:
            _strip(v)
    return n


def build(src):
    b = Builder()
    t = P.parse(src)
    return _strip(b.module(t))
