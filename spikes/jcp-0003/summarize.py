"""Compact module summary: what a screen gives, what it needs, its effects, its profile.

`python summarize.py` prints the three screens and writes token counts of the
summary against the full file. The summary is a compiler reading, not a hand note.
"""
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SPIKE = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT / "spikes" / "jcp-0001"))
sys.path.insert(0, str(ROOT / "tools"))
sys.path.insert(0, str(SPIKE))

import logiclang  # noqa: E402
import viewlang  # noqa: E402
import tree as T  # noqa: E402
import check as C  # noqa: E402
import shadow as SH  # noqa: E402
import tokcount as TZ  # noqa: E402

PRELUDE = {
    "Text", "Int", "Bool", "Float", "List", "true", "false", "nothing",
    "Effect", "Reply",
}
EFFECTS = ("get", "wait", "save", "load")
SCREENS = ["join.jb", "search.jb", "detail.jb"]


def code_only(text):
    kept = [line for line in text.splitlines() if line.strip() and not line.strip().startswith("--")]
    return "\n".join(kept) + "\n"


def names_of(node, defined, used):
    if isinstance(node, dict):
        kind = node.get("k")
        if kind in ("fn", "struct", "enum", "let", "protocol") and node.get("name"):
            defined.add(node["name"])
        if kind == "pcase":
            defined.add(node.get("name", ""))
            for binder in node.get("binders") or []:
                defined.add(binder)
        for param in node.get("params") or []:
            if isinstance(param, str):
                defined.add(param)
            elif isinstance(param, dict) and param.get("name"):
                defined.add(param["name"])
        if kind == "name" and node.get("v"):
            used.add(node["v"])
        if kind == "tname" and node.get("name"):
            used.add(node["name"])
        for value in node.values():
            names_of(value, defined, used)
    elif isinstance(node, list):
        for item in node:
            names_of(item, defined, used)


def effect_names(lowered):
    found = []
    for name in EFFECTS:
        if f"Effect.{name}" in lowered or f"{name}(" in lowered and name == "wait":
            found.append(name)
    # Effect.get(url: ...) is the phrase lowering of `get "..."`.
    for name in EFFECTS:
        if f"Effect.{name}" in lowered and name not in found:
            found.append(name)
    return found


def summarize_screen(path):
    src = path.read_text()
    logic, view_src = viewlang.split_screen(src)
    lowered = logiclang.lower_logic(logic)
    module = T.build(lowered)
    defined, used = set(), set()
    names_of(module, defined, used)
    gives = []
    for item in module["items"]:
        if item.get("k") in ("fn", "struct", "enum", "let") and item.get("name"):
            gives.append(item["name"])
    needs = sorted(name for name in used - defined - PRELUDE if name)
    effects = effect_names(lowered)
    rules = C.load_rules(ROOT / "june.junebug-profile")
    fired = {d["rule"] for d in C.check(lowered, rules, path.name)}
    purity = C.core_check(lowered, path.name)
    shadow = SH.check(lowered, path.name)
    profile = []
    for rule in rules:
        if rule["severity"] == "allow":
            continue
        profile.append(f"{rule['id']} {'fired' if rule['id'] in fired else 'clean'}")
    profile.append(f"JB2011 {'fired' if purity else 'clean'}")
    profile.append(f"JB2012 {'fired' if shadow else 'clean'}")
    view = viewlang.lower_screen(src)
    kinds = sorted(viewlang.kinds_of(view["tree"]))
    lines = [
        f"module {view['screen']}",
        "gives " + ", ".join(gives),
        "needs " + (", ".join(needs) if needs else "none"),
        "effects " + (", ".join(effects) if effects else "none"),
        "capabilities " + (", ".join(effects) if effects else "pure"),
        "profile " + "; ".join(profile),
        "view " + ", ".join(kinds),
    ]
    text = "\n".join(lines) + "\n"
    return {"file": path.name, "summary": text, "full": code_only(src)}


def report():
    rows = []
    for name in SCREENS:
        row = summarize_screen(ROOT / "spikes/jcp-0001/screens" / name)
        row["summary_tokens"] = TZ.counts(row["summary"])
        row["full_tokens"] = TZ.counts(row["full"])
        row["saved"] = {key: row["full_tokens"][key] - row["summary_tokens"][key] for key in row["full_tokens"]}
        row["summary_mean"] = TZ.mean(row["summary_tokens"])
        row["full_mean"] = TZ.mean(row["full_tokens"])
        row["saved_mean"] = row["full_mean"] - row["summary_mean"]
        rows.append(row)
        print(row["summary"].rstrip())
        print(f"  tokens mean summary {row['summary_mean']:.1f} full {row['full_mean']:.1f} saved {row['saved_mean']:.1f}")
        print()
    ev = SPIKE / "evidence"
    ev.mkdir(exist_ok=True)
    payload = [{k: v for k, v in row.items() if k != "full"} for row in rows]
    (ev / "summaries.json").write_text(json.dumps(payload, indent=2) + "\n")
    return payload


if __name__ == "__main__":
    report()
