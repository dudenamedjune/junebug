"""Profile checker: runs belief-profile rules on the canonical tree and emits
machine-readable diagnostics (SPEC §11.4, §13). Locations come from the formatter's line spans."""
import copy, json, pathlib, re, sys, tomllib
sys.path.insert(0, str(pathlib.Path(__file__).parent))
import tree as T, printer as PR, parser as P

BOUNDARY = {"fn", "lambda", "test"}
SEVERITY_CODE = {"must": "JB3001", "prefer": "JB3002"}


# ---------------------------------------------------------------- traversal
def walk(node, path="", parent_kind=None, field=None):
    """yield (node, kind, path, ancestors) for every kinded node."""
    out = []
    def rec(n, p, anc, fieldname, ctx):
        if isinstance(n, list):
            for i, c in enumerate(n):
                rec(c, f"{p}/{i}", anc, fieldname, ctx)
            return
        if not isinstance(n, dict):
            return
        kind = n.get("k") or {"args": "arg", "params": "param", "branches": "branch",
                              "fields": "field_arg", "where": "constraint"}.get(fieldname, "?")
        out.append((n, kind, p, list(anc)))
        for key, v in n.items():
            if isinstance(v, (dict, list)):
                rec(v, f"{p}/{key}", anc + [(n, kind)], key, None)
    rec(node, path, [], None, None)
    return out


def same_scope_chain(anc):
    """ancestors up to (not including) the nearest boundary."""
    chain = []
    for n, k in reversed(anc):
        if k in BOUNDARY:
            break
        chain.append((n, k))
    return list(reversed(chain))


# ---------------------------------------------------------------- facts (closed list, SPEC §13.4)
def structs_in(module):
    return {it["name"]: it for it in module["items"] if it.get("k") == "struct"}


def is_literal(e):
    return e["k"] in ("int", "float", "text", "bool", "nothing", "list") and not (e["k"] == "text" and any(not isinstance(p, str) for p in e["parts"]))


def subexprs(e):
    yield e
    for v in e.values():
        if isinstance(v, dict) and "k" in v:
            yield from subexprs(v)
        elif isinstance(v, list):
            for c in v:
                if isinstance(c, dict):
                    if "k" in c:
                        yield from subexprs(c)
                    elif "value" in c and isinstance(c["value"], dict):
                        yield from subexprs(c["value"])


def bound_in_block(stmts):
    names = set()
    for s in stmts:
        if isinstance(s, dict) and s.get("k") == "let":
            names.add(s["name"])
    return names


def scope_facts(module):
    """let nodes that shadow a name bound in an enclosing block of the same function."""
    hits = {}
    def blk(stmts, outer):
        local = set()
        for s in stmts:
            k = s.get("k")
            if k == "let":
                if s["name"] in outer and s["name"] not in local:
                    hits[id(s)] = outer[s["name"]]
                local.add(s["name"])
            inner = dict(outer)
            for n in local:
                inner[n] = "let"
            if k == "for":
                i2 = dict(inner); i2[s["var"]] = "for"
                blk(s["body"], i2)
            elif k == "if" or (k == "do" and s["expr"]["k"] == "if"):
                e = s if k == "if" else s["expr"]
                for b in e["branches"]:
                    blk(b["body"], inner)
                if "else" in e:
                    blk(e["else"], inner)
            elif k == "match":
                for a in s["arms"]:
                    if a.get("k") == "arm" and "block" in a:
                        i2 = dict(inner)
                        for b in a["pattern"].get("binders", []):
                            i2[b] = "pattern"
                        blk(a["block"], i2)
    def fn(f, extra=()):
        params = {p["name"]: "param" for p in f.get("params", [])}
        if "body" in f:
            blk(f["body"], params)
    for it in module["items"]:
        if it.get("k") == "fn":
            fn(it)
        elif it.get("k") == "test":
            blk(it["body"], {})
        elif it.get("k") in ("struct", "protocol"):
            for m in it["members"]:
                if m.get("k") == "fn":
                    fn(m)
    return hits


def facts(module):
    F = {}
    def add(n, f):
        F.setdefault(id(n), set()).add(f)
    structs = structs_in(module)
    for n, kind, path, anc in walk(module):
        if kind == "call" and n["fn"]["k"] == "tref" and n["fn"]["v"] in structs:
            add(n, "constructs-struct")
            vals = [(a.get("label"), a["value"]) for a in n["args"]]
            for a in n["args"]:
                for lbl, v in vals:
                    if lbl == a.get("label") or is_literal(v):
                        continue
                    if any(sub == v for sub in subexprs(a["value"])) and a["value"] != v:
                        add(a, "derived-from-sibling")
                        a.setdefault("_from", lbl)
        if kind == "call":
            callee = n["fn"]
            if (callee["k"] == "name" and callee["v"] in EFFECT_FNS) or (
                    callee["k"] == "member" and callee["obj"]["k"] == "name" and callee["obj"]["v"] in EFFECT_MODULES):
                add(n, "effectful")
        if kind == "if" and len(n["branches"]) == 1 and "else" in n:
            sides = [n["branches"][0]["body"], n["else"]]
            if any(len(sd) == 1 and sd[0].get("k") == "do" and sd[0]["expr"]["k"] == "fail" for sd in sides):
                add(n, "else-only-fails")
        if kind == "do" and n["expr"]["k"] == "if":
            pass
        declared = n.get("name") if kind in ("let", "fn", "param", "field") else n.get("var") if kind == "for" else None
        if isinstance(declared, str) and len(declared) <= 2:
            add(n, "short-name")
        if kind == "let" and "type" not in n:
            add(n, "untyped")
        if kind == "lambda" and any(len(p) <= 2 for p in n["params"]):
            add(n, "short-name")
        if kind == "fn" and gives_node(n):
            add(n, "gives-node")
    for nid, src in scope_facts(module).items():
        F.setdefault(nid, set()).add("shadows-outer")
    return F


# ---------------------------------------------------------------- query language (SPEC §13.3)
KNOWN_FACTS = {"shadows-outer", "constructs-struct", "derived-from-sibling", "else-only-fails", "short-name", "untyped", "effectful", "gives-node"}
EFFECT_FNS = {"print"}                                    # prelude functions marked effect (SPEC §14.2)
EFFECT_MODULES = {"io", "fs", "clock", "env", "process"}  # gated modules (SPEC §14.4)
STEP = re.compile(r"^([a-z_]+|\*)((?::[a-z-]+)*)$")


def parse_query(q):
    toks = q.split()
    steps, axes = [], []
    for i, t in enumerate(toks):
        if i % 2:
            if t not in (">", ">>"):
                raise ValueError(f"bad axis {t!r}")
            axes.append(t)
        else:
            m = STEP.match(t)
            if not m:
                raise ValueError(f"bad step {t!r}")
            fs = [f for f in m.group(2).split(":") if f]
            unknown = set(fs) - KNOWN_FACTS
            if unknown:
                raise ValueError(f"JB3103 unknown fact(s) {sorted(unknown)}; facts are a closed list (SPEC §13.4)")
            steps.append((m.group(1), fs))
    return steps, axes


def kind_of(n):
    return n.get("k") if isinstance(n, dict) else None


def run_query(q, module, F):
    steps, axes = parse_query(q)
    def step_ok(n, kind, st):
        k, fs = st
        if k != "*" and k != kind:
            return False
        return all(f in F.get(id(n), set()) for f in fs)
    hits = []
    for n, kind, path, anc in walk(module):
        if kind == "do" and n["expr"]["k"] == "if":
            continue  # the statement wrapper; the if node itself is matched
        if not step_ok(n, kind, steps[-1]):
            continue
        # match previous steps against ancestors, right to left
        j = len(steps) - 2
        pos = len(anc)
        ok = True
        while j >= 0:
            axis = axes[j]
            found = False
            lo = pos - 1
            while lo >= 0:
                an, ak = anc[lo]
                if ak in BOUNDARY and steps[j][0] != ak:
                    if axis == ">>":
                        break
                if step_ok(an, ak, steps[j]):
                    found = True; pos = lo; break
                if axis == ">":
                    # child: only skip un-kinded wrappers
                    if ak not in ("do",) and an is not anc[pos - 1][0]:
                        break
                lo -= 1
            if not found:
                ok = False; break
            j -= 1
        if ok:
            hits.append((n, kind, path, anc))
    return hits


# ---------------------------------------------------------------- fixes (SPEC §13.7)
def stmt_owner(anc, n):
    """nearest statement-level node (one the printer has a span for)."""
    return n


def fix_flatten(n, anc, module, pr):
    outer = None
    for a, k in reversed(anc):
        if k == "if":
            outer = a; break
    if not outer or len(outer["branches"]) != 1 or "else" not in outer:
        return None
    body = outer["branches"][0]["body"]
    inner = body[0]["expr"] if len(body) == 1 and body[0].get("k") == "do" and body[0]["expr"]["k"] == "if" else (body[0] if len(body) == 1 and body[0].get("k") == "if" else None)
    if inner is not n or len(inner["branches"]) != 1 or "else" not in inner:
        return None
    a = outer["branches"][0]["cond"]; b = inner["branches"][0]["cond"]
    new = {"k": "if", "branches": [
        {"cond": {"k": "bin", "op": "and", "l": a, "r": b}, "body": inner["branches"][0]["body"]},
        {"cond": a, "body": inner["else"]}], "else": outer["else"]}
    return outer, [new]


def fix_reduce(n, anc, module, pr):
    # shape: let X be init ... for each v in xs / (single stmt) let X be expr
    loop = next((a for a, k in reversed(anc) if k == "for"), None)
    block_owner = None
    for a, k in reversed(anc):
        if isinstance(a, dict) and isinstance(a.get("body"), list) and loop in a["body"]:
            block_owner = a; break
    if not loop or not block_owner or len(loop["body"]) != 1:
        return None
    stmts = block_owner["body"]
    i = stmts.index(loop)
    init = next((s for s in reversed(stmts[:i]) if s.get("k") == "let" and s["name"] == n["name"]), None)
    if init is None:
        return None
    new = {"k": "let", "name": n["name"], "value": {"k": "call", "fn": {"k": "member", "obj": loop["iter"], "name": "reduce"},
           "args": [{"value": init["value"]}, {"value": {"k": "lambda", "params": [n["name"], loop["var"]], "body": n["value"]}}]}}
    return (init, loop), [new]


def fix_derive(n, anc, module, pr):
    call = next((a for a, k in reversed(anc) if k == "call"), None)
    struct = structs_in(module)[call["fn"]["v"]]
    src_label = n["_from"]
    src_val = next(a["value"] for a in call["args"] if a.get("label") == src_label)
    def replace(e):
        if e == src_val:
            return {"k": "name", "v": src_label}
        if isinstance(e, dict):
            return {k: (replace(v) if isinstance(v, (dict, list)) else v) for k, v in e.items()}
        if isinstance(e, list):
            return [replace(x) for x in e]
        return e
    field = next(m for m in struct["members"] if m.get("k") == "field" and m["name"] == n["label"])
    derived = {"k": "let", "name": n["label"], "value": replace(n["value"])}
    new_call = copy.deepcopy(call)
    new_call["args"] = [a for a in new_call["args"] if a.get("label") != n["label"]]
    # statement holding the call
    holder = next(a for a, k in reversed(anc) if k in ("let", "do", "guard"))
    def swap(e):
        if e is call:
            return new_call
        if isinstance(e, dict):
            return {k: (swap(v) if isinstance(v, (dict, list)) else v) for k, v in e.items()}
        if isinstance(e, list):
            return [swap(x) for x in e]
        return e
    new_holder = swap(holder)
    return [(field, [derived]), (holder, [new_holder])]


FIXES = {"flatten-nested-if": fix_flatten, "loop-to-reduce": fix_reduce, "store-to-derived": fix_derive}


def edit_for(pr, old, new_stmts):
    olds = old if isinstance(old, tuple) else (old,)
    spans = [pr.spans[id(o)] for o in olds]
    start, end, depth = spans[0][0], spans[-1][1], spans[0][2]
    lines = []
    sub = PR.Printer()
    for s in new_stmts:
        sub.stmt(lines, s, depth)
    return {"line": start, "end_line": end, "text": "\n".join(lines)}


# ---------------------------------------------------------------- driver
def load_rules(profile_path):
    d = tomllib.load(open(profile_path, "rb"))
    return d["rule"]


def check(src, rules, file="<src>"):
    module = T.build(src)
    pr = PR.Printer()
    pr.module(module)
    F = facts(module)
    out = []
    for r in rules:
        if r["severity"] == "allow":
            continue
        for n, kind, path, anc in run_query(r["pattern"], module, F):
            target = n
            if id(target) not in pr.spans:
                target = next((a for a, k in reversed(anc) if id(a) in pr.spans), module)
            line, end_line, _ = pr.spans.get(id(target), (1, 1, 0))
            d = {"code": SEVERITY_CODE[r["severity"]], "rule": r["id"], "severity": r["severity"],
                 "file": file, "line": line, "end_line": end_line,
                 "message": message(r, n, kind), "because": r["because"]}
            fx = FIXES.get(r.get("fix"))
            if fx:
                res = fx(n, anc, module, pr)
                if res:
                    pairs = res if isinstance(res, list) else [res]
                    d["fix"] = {"title": r["fix"], "edits": [edit_for(pr, o, ns) for o, ns in pairs]}
            out.append(d)
    return out


def gives_node(fn):
    """a function whose written result is Node or Node of A. JCP-0001; the prototype matches the type name."""
    gives = fn.get("gives")
    return isinstance(gives, dict) and gives.get("k") == "tname" and gives.get("name") == "Node"


# ---------------------------------------------------------------- core checks (SPEC §9.7): errors for everyone, not profile rules
CORE_PURITY = [("lambda >> call:effectful", "a lambda"), ("struct > let >> call:effectful", "a derived `let`"),
               ("module > let >> call:effectful", "a top-level `let`"),
               ("fn:gives-node >> call:effectful", "a function that gives `Node`")]


def core_check(src, file="<src>"):
    """JB2011: an effect in a pure position. the prototype checks lambdas, derived lets, top-level lets,
    and functions whose gives type is named Node (JCP-0001). passing an effectful named function as a
    function argument needs the call graph (planned)."""
    module = T.build(src)
    pr = PR.Printer()
    pr.module(module)
    F = facts(module)
    out = []
    for query, where in CORE_PURITY:
        for n, kind, path, anc in run_query(query, module, F):
            target = n if id(n) in pr.spans else next((a for a, k in reversed(anc) if id(a) in pr.spans), module)
            line, end_line, _ = pr.spans.get(id(target), (1, 1, 0))
            callee = n["fn"]["v"] if n["fn"]["k"] == "name" else f"{n['fn']['obj']['v']}.{n['fn']['name']}"
            out.append({"code": "JB2011", "severity": "error", "file": file, "line": line, "end_line": end_line,
                        "message": f"`{callee}` performs an effect inside {where}, which must be pure",
                        "because": "pure code can be cached, reordered and replayed (SPEC §10.6). do the calculation here and the effect in a statement, such as a `for each` body."})
    return out


def message(r, n, kind):
    if r["id"].endswith("no-nested-if"):
        return "this if is inside another if's branch"
    if r["id"].endswith("no-outer-mutation"):
        return f"`{n['name']}` is re-bound inside an inner block; the outer `{n['name']}` never changes"
    if r["id"].endswith("derive-dont-store"):
        return f"field `{n['label']}` is computed from field `{n['_from']}`: two sources of truth"
    if r["id"].endswith("prefer-guard"):
        return "one side of this if only fails; state it as a guard"
    if r["id"].endswith("prose-names"):
        return f"`{n.get('name') or n.get('var')}` is too short to read as prose"
    return r["id"]


if __name__ == "__main__":
    import argparse
    ap = argparse.ArgumentParser()
    ap.add_argument("profile"); ap.add_argument("files", nargs="+")
    a = ap.parse_args()
    rules = load_rules(a.profile)
    failed = False
    for f in a.files:
        try:
            ds = check(open(f).read(), rules, f)
        except P.ParseError as e:
            ds = [{"code": e.code, "severity": "error", "file": f, "line": e.line, "col": e.col,
                   "message": str(e), **({"fix": {"title": e.hint}} if e.hint else {})}]
        for d in ds:
            d.pop("_from", None)
            print(json.dumps(d, ensure_ascii=False))
            failed |= d["severity"] in ("must", "error")
    sys.exit(1 if failed else 0)
