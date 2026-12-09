"""Parse the JCP-0001 screen sources with the v0.1.2 tools.

They must be canonical, free of JB2012, free of JB2011, and free of june's must-rules.
The approved spec is not modified.
"""
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
import check
import printer
import shadow
import tree

SCREENS = pathlib.Path(__file__).resolve().parent / "screens"
RULES = check.load_rules(ROOT / "june.junebug-profile")


def main():
    failed = False
    for path in sorted(SCREENS.glob("*.jb")):
        src = path.read_text()
        built = tree.build(src)
        rendered = printer.render(built)
        if rendered != src:
            print(f"FAIL {path.name} is not canonical formatter output")
            failed = True
        shadows = shadow.check(src, str(path))
        if shadows:
            print(f"FAIL {path.name} JB2012 {shadows}")
            failed = True
        effects = check.core_check(src, str(path))
        if effects:
            print(f"FAIL {path.name} JB2011 {effects}")
            failed = True
        musts = [d for d in check.check(src, RULES, str(path)) if d["severity"] == "must"]
        if musts:
            print(f"FAIL {path.name} must-rule {musts}")
            failed = True
        if not failed:
            print(f"ok {path.name}")
    if failed:
        sys.exit(1)
    print(f"{len(list(SCREENS.glob('*.jb')))} screen files passed")


if __name__ == "__main__":
    main()
