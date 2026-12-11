"""Earley parser for the token-level GBNF this spike exports.

Each symbol is a lexer token name. Empty alternatives are nullable. A set never
holds the same item twice, which is what keeps left recursion finite. The first
completed derivation is kept, so a golden file yields one tree the JSON Schema
can check.
"""


def parse_gbnf(text):
    rules = []
    start = None
    for raw in text.splitlines():
        line = raw.split("#", 1)[0].strip()
        if not line:
            continue
        if "::=" not in line:
            raise ValueError(f"not a GBNF rule: {raw}")
        lhs, rest = line.split("::=", 1)
        lhs = lhs.strip()
        if start is None:
            start = lhs
        for alt in rest.split("|"):
            rules.append((lhs, tuple(alt.split())))
    if start is None:
        raise ValueError("GBNF is empty")
    return start, rules


class Earley:
    def __init__(self, start, rules):
        self.start = start
        self.rules = rules
        self.lhs = [lhs for lhs, _ in rules]
        self.by = {}
        non = set()
        for i, (lhs, _) in enumerate(rules):
            non.add(lhs)
            self.by.setdefault(lhs, []).append(i)
        self.non = non

    def parse(self, tokens):
        n = len(tokens)
        seen = [set() for _ in range(n + 1)]
        order = [[] for _ in range(n + 1)]
        # (position, item) -> ("scan", prev_pos, prev_item, token) | ("complete", prev_pos, prev_item, child_pos, child_item)
        bp = {}

        def add(i, item, how):
            if item in seen[i]:
                return
            seen[i].add(item)
            order[i].append(item)
            if how is not None:
                bp[(i, item)] = how

        for idx in self.by.get(self.start, []):
            add(0, (idx, 0, 0), None)

        for i in range(n + 1):
            pos = 0
            while pos < len(order[i]):
                rule, dot, origin = order[i][pos]
                item = (rule, dot, origin)
                rhs = self.rules[rule][1]
                if dot == len(rhs):
                    lhs = self.lhs[rule]
                    parent = 0
                    parents = order[origin]
                    while parent < len(parents):
                        pr, pdot, porigin = parents[parent]
                        prhs = self.rules[pr][1]
                        if pdot < len(prhs) and prhs[pdot] == lhs:
                            add(i, (pr, pdot + 1, porigin), ("complete", origin, parents[parent], i, item))
                        parent += 1
                else:
                    sym = rhs[dot]
                    if sym in self.non:
                        for alt in self.by.get(sym, []):
                            add(i, (alt, 0, i), None)
                        done = 0
                        finished = order[i]
                        while done < len(finished):
                            cr, cdot, corigin = finished[done]
                            if cdot == len(self.rules[cr][1]) and self.lhs[cr] == sym:
                                child = finished[done]
                                add(i, (rule, dot + 1, origin), ("complete", i, item, i, child))
                            done += 1
                    elif i < n and tokens[i] == sym:
                        add(i + 1, (rule, dot + 1, origin), ("scan", i, item, sym))
                pos += 1

        winner = None
        for rule, dot, origin in order[n]:
            if origin == 0 and dot == len(self.rules[rule][1]) and self.lhs[rule] == self.start:
                winner = (rule, dot, origin)
                break
        if winner is None:
            return None
        return self._tree(n, winner, bp)

    def _tree(self, end, item, bp):
        children = []
        cur_i, cur = end, item
        while cur[1] > 0:
            how = bp[(cur_i, cur)]
            kind = how[0]
            if kind == "scan":
                prev_i, prev, tok = how[1], how[2], how[3]
                children.append(tok)
            else:
                prev_i, prev, child_i, child = how[1], how[2], how[3], how[4]
                children.append(self._tree(child_i, child, bp))
            cur_i, cur = prev_i, prev
        children.reverse()
        return {"r": self.lhs[item[0]], "c": children}
