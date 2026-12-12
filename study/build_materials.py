"""Build and verify the readability-study materials (READABILITY-STUDY.md §4).
For each item: the junebug text must parse and be formatter output, and the TS twin must print the answer key.
Writes study/assignments.csv."""
import csv, pathlib, random, shutil, subprocess, sys
ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import tree as T, printer as PR

STUDY = ROOT / "study"
FORMS = ["junebug", "ts"]
PARTICIPANTS = 36
SEED = 20261209

# 6 short items written for the study + 6 worked programs from SPEC §15.
# examples 02 through 06 are controlled English as of SPEC v0.3.0. the study
# items stay the v0.2 programs the participants read, so those five are not
# copied from examples/. 08-modules is still the legacy text.
EXAMPLES = {"p2-config": "02-config", "p3-shapes": "03-shapes", "p4-eval": "04-eval",
            "p5-counter": "05-counter", "p6-words": "06-words", "p8-modules": "08-modules"}
FROZEN = {"p2-config", "p3-shapes", "p4-eval", "p5-counter", "p6-words"}


def items():
    for d in sorted((STUDY / "items").iterdir()):
        if d.is_dir() and d.name.startswith("s"):
            yield d.name, d
    for name, ex in EXAMPLES.items():
        d = STUDY / "items" / name
        d.mkdir(exist_ok=True)
        if name in FROZEN:
            yield name, d
            continue
        src = ROOT / "examples" / ex
        if ex == "08-modules":
            (d / "junebug.jb").write_text("-- file geometry.jb\n" + (src / "geometry.jb").read_text() + "\n-- file main.jb\n" + (src / "main.jb").read_text())
            shutil.copy(src / "geometry.ts", d / "geometry.ts")
            shutil.copy(src / "main.ts", d / "ts.ts")
        else:
            shutil.copy(src / "main.jb", d / "junebug.jb")
            shutil.copy(src / "main.ts", d / "ts.ts")
        shutil.copy(src / "expected.txt", d / "answer.txt")
        yield name, d


def main():
    ok, rows = True, []
    built = []
    for name, d in items():
        eng = (d / "junebug.jb").read_text()
        for part in (eng.split("\n-- file main.jb\n") if "-- file main.jb" in eng else [eng]):
            if PR.render(T.build(part.replace("-- file geometry.jb\n", "", 1))) != part.replace("-- file geometry.jb\n", "", 1):
                print(f"FAIL {name}: junebug text is not formatter output"); ok = False
        out = subprocess.run(["node", "--no-warnings", str(d / "ts.ts")], capture_output=True, text=True, cwd=d).stdout
        if out != (d / "answer.txt").read_text():
            print(f"FAIL {name}: ts twin output differs from answer key\n{out}"); ok = False
        built.append(name)
    rng = random.Random(SEED)
    for p in range(1, PARTICIPANTS + 1):
        order = built[:]
        rng.shuffle(order)
        for pos, item in enumerate(order, 1):
            form = FORMS[(built.index(item) + p) % 2]
            rows.append({"participant": f"P{p:02d}", "position": pos, "item": item, "form": form,
                         "file": f"study/items/{item}/{ {'junebug': 'junebug.jb', 'ts': 'ts.ts'}[form] }"})
    with open(STUDY / "assignments.csv", "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0])); w.writeheader(); w.writerows(rows)
    # balance check: each participant sees 6 items per form; each item appears 18 times per form
    from collections import Counter
    per_p = Counter((r["participant"], r["form"]) for r in rows)
    per_i = Counter((r["item"], r["form"]) for r in rows)
    if set(per_p.values()) != {6} or set(per_i.values()) != {18}:
        print("FAIL: assignment is unbalanced"); ok = False
    print(f"{'STUDY MATERIALS: PASS' if ok else 'STUDY MATERIALS: FAIL'} ({len(built)} items, {PARTICIPANTS} participants, {len(rows)} trials)")
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
