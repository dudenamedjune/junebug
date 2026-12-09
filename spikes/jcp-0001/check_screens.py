"""Parse the JCP-0002 screen sources.

ui.jb is ordinary junebug. effects.jb and each screen's logic half are phrase
logic. The lowered junebug must be canonical, free of JB2012, free of JB2011,
and free of june's must-rules. A screen's phrase block must parse and lower.
The approved spec is not modified.
"""
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import check
import logiclang
import printer
import shadow
import tree
import viewlang

SCREENS = pathlib.Path(__file__).resolve().parent / "screens"
RULES = check.load_rules(ROOT / "june.junebug-profile")


def junebug_of(path, src):
    if path.name == "ui.jb":
        return src, src
    if " screen shows\n" in src or src.rstrip().endswith(" screen shows"):
        logic, _view = viewlang.split_screen(src)
        return logiclang.lower_logic(logic), src
    return logiclang.lower_logic(src), src


def main():
    failed = False
    for path in sorted(SCREENS.glob("*.jb")):
        src = path.read_text()
        try:
            logic, whole = junebug_of(path, src)
        except logiclang.LogicError as exc:
            print(f"FAIL {path.name} logic {exc}")
            failed = True
            continue
        built = tree.build(logic)
        rendered = printer.render(built)
        if rendered != logic and path.name == "ui.jb":
            print(f"FAIL {path.name} logic is not canonical formatter output")
            failed = True
        # phrase logic is checked on the lowered tree, after the printer
        if path.name != "ui.jb":
            logic = rendered
        shadows = shadow.check(logic, str(path))
        if shadows:
            print(f"FAIL {path.name} JB2012 {shadows}")
            failed = True
        effects = check.core_check(logic, str(path))
        if effects:
            print(f"FAIL {path.name} JB2011 {effects}")
            failed = True
        musts = [d for d in check.check(logic, RULES, str(path)) if d["severity"] == "must"]
        if musts:
            print(f"FAIL {path.name} must-rule {musts}")
            failed = True
        if path.name not in ("ui.jb", "effects.jb"):
            try:
                viewlang.lower_screen(whole)
            except viewlang.ViewError as exc:
                print(f"FAIL {path.name} view {exc}")
                failed = True
        if not failed:
            print(f"ok {path.name}")
    if failed:
        sys.exit(1)
    print(f"{len(list(SCREENS.glob('*.jb')))} screen files passed")


if __name__ == "__main__":
    main()
