"""Core shadowing check (SPEC §9.2, JB2012): a name is bound once per function, across `let`, parameters,
`for each` variables, lambda parameters and match binders. A binding that reuses a name bound earlier in the
same function, in a scope that is still visible there, is an error. Each finding carries a rename fix.

The tree has no positions, so this module gives every binding name and every use a (line, col, end_col) by
matching names, in source order, to the tokens of the parse. The formatter keeps token order."""
import pathlib, re, sys
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from lark import Tree, Token
import parser as P, printer as PR, tree as T

CODE = "JB2012"
WORD = re.compile(r"\w+")


def _leaves(src):
    out = []
    def rec(t):
        if isinstance(t, Tree):
            for c in t.children:
                rec(c)
        elif isinstance(t, Token) and t.type not in ("NEWLINE", "INDENT", "DEDENT", "BLANK"):
            out.append(t)
    rec(P.parse(src))
    return out


class Positions:
    """cursor over the parse's tokens, in source order."""
    def __init__(self, src):
        self.toks, self.i = _leaves(src), 0

    def take(self, word):
        while self.i < len(self.toks):
            t = self.toks[self.i]; self.i += 1
            if t.value == word and t.type in ("LNAME", "UNAME"):
                return (t.line, t.column, t.column + len(word))
        return None



def attach_positions(module, src):
    """annotate binding names and uses with positions, in source order."""
    pos = Positions(src)
    cases = set()
    for it in module["items"]:
        if it.get("k") == "enum":
            cases |= {c["name"] for c in it.get("cases", []) if c.get("k") == "case"}

    def typ(t):
        # module qualifier `name.Type` is an LNAME; type names and type variables are UNAME
        if isinstance(t, dict):
            if isinstance(t.get("module"), str):
                pos.take(t["module"])
            for v in t.values():
                if isinstance(v, (dict, list)):
                    typ(v)
        elif isinstance(t, list):
            for v in t:
                typ(v)

    def expr(e):
        if not isinstance(e, dict) or "k" not in e:
            return
        k = e["k"]
        if k == "name":
            e["_pos"] = pos.take(e["v"]); e["_use"] = True
        elif k == "lambda":
            e["_ppos"] = [pos.take(p) for p in e["params"]]
            expr(e["body"])
        elif k == "call":
            expr(e["fn"])
            for a in e["args"]:
                if "label" in a:
                    pos.take(a["label"])
                expr(a["value"])
        elif k == "member":
            expr(e["obj"]); pos.take(e["name"])
        elif k == "with":
            expr(e["obj"])
            for f in e["fields"]:
                pos.take(f["name"]); expr(f["value"])
        elif k == "if":
            for b in e["branches"]:
                expr(b["cond"]); block(b["body"])
            if "else" in e:
                block(e["else"])
        else:
            for key, v in e.items():
                if key.startswith("_") or key == "k":
                    continue
                if isinstance(v, dict):
                    expr(v)
                elif isinstance(v, list):
                    for c in v:
                        if isinstance(c, dict):
                            expr(c)

    def pattern(p):
        out = []
        if p["k"] != "pcase":
            return out
        here = pos.take(p["name"])
        if "binders" in p:
            for b in p["binders"]:
                bp = pos.take(b)
                if b != "_":
                    out.append((b, bp))
        elif p["name"] not in cases and p["name"] not in ("ok", "failed"):
            out.append((p["name"], here))  # bare name binds the subject (§9.5)
        p["_binders"] = out
        return out

    def block(stmts):
        for s in stmts:
            stmt(s)

    def stmt(s):
        k = s.get("k")
        if k == "let":
            s["_pos"] = pos.take(s["name"]); s["_bkind"] = "let"
            if "type" in s:
                typ(s["type"])
            expr(s["value"])
        elif k == "guard":
            expr(s["cond"]); expr(s["else"])
        elif k == "for":
            s["_pos"] = pos.take(s["var"]); s["_bkind"] = "for"
            expr(s["iter"]); block(s["body"])
        elif k == "if":
            expr(s)
        elif k == "match":
            expr(s["subject"])
            for a in s["arms"]:
                if a.get("k") != "arm":
                    continue
                pattern(a["pattern"])
                if "guard" in a:
                    expr(a["guard"])
                if "value" in a:
                    expr(a["value"])
                else:
                    block(a["block"])
        elif k == "do":
            expr(s["expr"])

    def fn(f):
        pos.take(f["name"])
        for p in f.get("params", []):
            p["_pos"] = pos.take(p["name"]); p["_bkind"] = "param"
            typ(p["type"])
        if "gives" in f:
            typ(f["gives"])
        if "body" in f:
            block(f["body"])

    for it in module["items"]:
        k = it.get("k")
        if k == "use":
            for s in it.get("path", []):
                pos.take(s)
            if "alias" in it:
                pos.take(it["alias"])
        elif k == "fn":
            fn(it)
        elif k == "test":
            block(it["body"])
        elif k in ("struct", "protocol", "enum"):
            for m in it.get("members", it.get("cases", [])):
                if m.get("k") == "fn":
                    fn(m)
                elif m.get("k") == "let":
                    stmt(m)
                elif m.get("k") == "field":
                    pos.take(m["name"]); typ(m["type"])
                elif m.get("k") == "case":
                    pos.take(m["name"])
                    for p in m.get("params", []):
                        pos.take(p["name"]); typ(p["type"])
        elif k == "let":
            stmt(it)



# ---------------------------------------------------------------- scope analysis
WORDCH = re.compile(r"[A-Za-z0-9]")
KIND_WORD = {"let": "`let`", "param": "a parameter", "for": "a `for each` variable",
             "lambda": "a lambda parameter", "binder": "a match binder"}


class Scope:
    def __init__(self, parent=None):
        self.parent, self.names = parent, {}

    def lookup(self, name):
        s = self
        while s is not None:
            if name in s.names:
                return s.names[name]
            s = s.parent
        return None


def _word_at(line, col, name):
    """col is 1-based. the name is a whole word there."""
    if line[col - 1:col - 1 + len(name)] != name:
        return False
    before = line[col - 2] if col >= 2 else ""
    after = line[col - 1 + len(name)] if col - 1 + len(name) < len(line) else ""
    return not (before and WORDCH.match(before)) and not (after and WORDCH.match(after))


def analyze(module, src):
    """returns findings: list of dicts with the later binding, the earlier one, and the uses to rename."""
    attach_positions(module, src)
    lines = src.split("\n")
    findings = []
    units = []  # (kind, node) function-like units and module-level lets

    def unit_roots():
        for it in module["items"]:
            k = it.get("k")
            if k in ("fn", "test", "let"):
                yield it
            elif k in ("struct", "protocol"):
                for m in it["members"]:
                    if m.get("k") in ("fn", "let"):
                        yield m
    for u in unit_roots():
        run_unit(u, lines, findings)
    return findings


def run_unit(u, lines, findings):
    all_names = set()   # every name bound or used in this unit, for picking a fresh name
    bindings = []       # binding records in source order

    def record(name, kind, pos, scope, uses_owner):
        rec = {"name": name, "kind": kind, "pos": pos, "uses": [], "scope": scope}
        bindings.append(rec); all_names.add(name)
        earlier = scope.lookup(name)
        if earlier is not None:
            findings.append({"later": rec, "earlier": earlier})
        scope.names[name] = rec   # the later binding wins for what follows, so a third binding is reported against the second
        return rec

    def expr(e, scope):
        if not isinstance(e, dict) or "k" not in e:
            return
        k = e["k"]
        if k == "name":
            all_names.add(e["v"])
            b = scope.lookup(e["v"])
            if b is not None:
                b["uses"].append(e.get("_pos"))
            return
        if k == "lambda":
            inner = Scope(scope)
            for p, pp in zip(e["params"], e.get("_ppos", [])):
                record(p, "lambda", pp, inner, None)
            expr(e["body"], inner)
            return
        if k == "if":
            for b in e["branches"]:
                expr(b["cond"], scope); block(b["body"], Scope(scope))
            if "else" in e:
                block(e["else"], Scope(scope))
            return
        if k == "call":
            expr(e["fn"], scope)
            for a in e["args"]:
                expr(a["value"], scope)
            return
        if k == "member":
            expr(e["obj"], scope); return
        if k == "with":
            expr(e["obj"], scope)
            for f in e["fields"]:
                expr(f["value"], scope)
            return
        if k == "text":
            for p in e["parts"]:
                if isinstance(p, dict):
                    expr(p, scope)
            return
        for key, v in e.items():
            if key.startswith("_") or key == "k":
                continue
            if isinstance(v, dict):
                expr(v, scope)
            elif isinstance(v, list):
                for c in v:
                    if isinstance(c, dict):
                        expr(c, scope)

    def block(stmts, scope):
        for s in stmts:
            k = s.get("k")
            if k == "let":
                expr(s["value"], scope)          # the name is not in scope in its own value
                record(s["name"], "let", s.get("_pos"), scope, None)
            elif k == "guard":
                expr(s["cond"], scope); expr(s["else"], scope)
            elif k == "for":
                expr(s["iter"], scope)
                inner = Scope(scope)
                record(s["var"], "for", s.get("_pos"), inner, None)
                block(s["body"], inner)
            elif k == "if":
                expr(s, scope)
            elif k == "match":
                expr(s["subject"], scope)
                for a in s["arms"]:
                    if a.get("k") != "arm":
                        continue
                    inner = Scope(scope)
                    for b, bp in a["pattern"].get("_binders", []):
                        record(b, "binder", bp, inner, None)
                    if "guard" in a:
                        expr(a["guard"], inner)
                    if "value" in a:
                        expr(a["value"], inner)
                    else:
                        block(a["block"], inner)
            elif k == "do":
                expr(s["expr"], scope)

    root = Scope()
    k = u.get("k")
    if k == "fn":
        for p in u.get("params", []):
            record(p["name"], "param", p.get("_pos"), root, None)
        if "body" in u:
            block(u["body"], root)
    elif k == "test":
        block(u["body"], root)
    elif k == "let":
        block([u], root)
    for f in findings:
        f["unit_names"] = all_names


def fresh_name(name, taken):
    i = 2
    while f"{name}{i}" in taken:
        i += 1
    return f"{name}{i}"


def check(src, file="<src>"):
    """JB2012 diagnostics, SPEC §11.4 format, each with a rename fix (span edits)."""
    module = T.build(src)
    findings = analyze(module, src)
    lines = src.split("\n")
    out = []
    for f in findings:
        later, earlier = f["later"], f["earlier"]
        new = fresh_name(later["name"], f["unit_names"])
        edits = []
        for p in [later["pos"]] + later["uses"]:
            if p is not None and _word_at(lines[p[0] - 1], p[1], later["name"]):
                edits.append({"line": p[0], "col": p[1], "end_col": p[2], "text": new})
        pos = later["pos"] or (1, 1, 1)
        epos = earlier["pos"] or (1, 1, 1)
        d = {"code": CODE, "severity": "error", "file": file, "line": pos[0], "end_line": pos[0], "col": pos[1],
             "message": f"`{later['name']}` is bound again here ({KIND_WORD[later['kind']]}); it is already bound on line {epos[0]} ({KIND_WORD[earlier['kind']]})",
             "because": "a name is bound once per function. a second binding with the same name reads as an update of the first, and it is not: the first never changes. give the new value its own name.",
             "fix": {"title": f"rename this `{later['name']}` to `{new}`", "edits": edits}}
        out.append(d)
    out.sort(key=lambda d: (d["line"], d["col"]))
    return out
