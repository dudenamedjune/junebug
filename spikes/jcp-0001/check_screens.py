"""Parse the JCP-0001 screen sources.

ui.jb and effects.jb are ordinary junebug. A screen file is a junebug logic
half plus a view phrase block. The logic half must be canonical, free of
JB2012, free of JB2011, and free of june's must-rules. The phrase block must
parse and lower. The approved spec is not modified.
"""
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import check
import printer
import shadow
import tree
import viewlang

SCREENS = pathlib.Path(__file__).resolve().parent / "screens"
RULES = check.load_rules(ROOT / "june.junebug-profile")


def logic_of(src):
    if " screen shows\n" in src or src.rstrip().endswith(" screen shows"):
        return viewlang.split_screen(src)[0]
    return src


def main():
    failed = False
    for path in sorted(SCREENS.glob("*.jb")):
        src = path.read_text()
        logic = logic_of(src)
        built = tree.build(logic)
        rendered = printer.render(built)
        if rendered != logic:
            print(f"FAIL {path.name} logic is not canonical formatter output")
            failed = True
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
        if logic != src:
            try:
                viewlang.lower_screen(src)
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
