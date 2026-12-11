"""Agent-task harness for JCP-0003.

Dry-run grades the reference solution and records no agent token total and no
first-try result. Those numbers are unmeasured: this process does not call a
model. A later run can pass --submit to grade a directory an agent wrote.
"""
import argparse
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SPIKE = Path(__file__).resolve().parent
TASKS = SPIKE / "tasks"
sys.path.insert(0, str(ROOT / "spikes" / "jcp-0001"))
sys.path.insert(0, str(ROOT / "tools"))

import logiclang  # noqa: E402
import viewlang  # noqa: E402
import parser as core_parser  # noqa: E402
import tree as T  # noqa: E402
import check as C  # noqa: E402

TSX = ROOT / "spikes/jcp-0001/web/node_modules/.bin/tsx"


def read_task(directory):
    meta = json.loads((directory / "task.json").read_text())
    meta["dir"] = directory
    return meta


def discover():
    return [read_task(path) for path in sorted(p for p in TASKS.iterdir() if (p / "task.json").exists())]


def parse_core(src, file):
    core_parser.parse(src)
    return T.build(src)


def case_names(node, found=None):
    found = found if found is not None else set()
    if isinstance(node, dict):
        if node.get("k") == "pcase" and node.get("name"):
            found.add(node["name"])
        for value in node.values():
            case_names(value, found)
    elif isinstance(node, list):
        for item in node:
            case_names(item, found)
    return found


def grade_junebug(task, directory):
    kind = task["kind"]
    notes = []
    if kind == "phrase-screen":
        src = (directory / task["solution"]).read_text()
        logic, view = viewlang.split_screen(src)
        lowered = logiclang.lower_logic(logic)
        view_tree = viewlang.lower_screen(src)
        blob = lowered + "\n" + json.dumps(view_tree)
        for text in task.get("contains", []):
            if text not in blob:
                notes.append(f"missing {text!r}")
        for text in task.get("absent", []):
            if text in blob:
                notes.append(f"still has {text!r}")
        if " screen shows" not in src:
            notes.append("no view")
    elif kind == "core":
        src = (directory / task["solution"]).read_text()
        try:
            mod = parse_core(src, task["id"])
        except Exception as exc:
            return False, [f"parse: {exc}"]
        names = case_names(mod)
        for name in task.get("has_case", []):
            if name not in names:
                notes.append(f"missing case {name}")
        for name in task.get("lacks_case", []):
            if name in names:
                notes.append(f"unexpected case {name}")
        rules = C.load_rules(ROOT / "june.junebug-profile")
        diags = C.check(src, rules, task["id"])
        fired = {d["rule"] for d in diags}
        for rule in task.get("profile_clean", []):
            if rule in fired:
                notes.append(f"{rule} fired")
        for rule in task.get("profile_fires", []):
            if rule not in fired:
                notes.append(f"{rule} did not fire")
        if task.get("check_start_fires"):
            start = (directory / task["start"]).read_text()
            start_fired = {d["rule"] for d in C.check(start, rules, task["id"] + ":start")}
            for rule in task["check_start_fires"]:
                if rule not in start_fired:
                    notes.append(f"start did not fire {rule}")
    else:
        notes.append(f"unknown kind {kind}")
    for name in task.get("jb_tests", []):
        try:
            parse_core((directory / name).read_text(), name)
        except Exception as exc:
            notes.append(f"{name} did not parse: {exc}")
    return not notes, notes


def grade_typescript(task, directory):
    if not TSX.exists():
        return False, ["tsx is not installed (spikes/jcp-0001/web)"]
    notes = []
    for name in task.get("ts_tests", []):
        proc = subprocess.run(
            [str(TSX), "--test", name],
            cwd=directory,
            text=True,
            capture_output=True,
        )
        if proc.returncode != 0:
            tail = (proc.stdout + proc.stderr)[-500:]
            notes.append(f"{name} failed: {tail}")
    return not notes, notes


def grade(task, directory):
    jb_ok, jb_notes = grade_junebug(task, directory)
    ts_ok, ts_notes = grade_typescript(task, directory)
    return {
        "id": task["id"],
        "title": task["title"],
        "kind": task["kind"],
        "ui": task.get("ui", False),
        "junebug_pass": jb_ok,
        "typescript_pass": ts_ok,
        "reference_pass": jb_ok and ts_ok,
        "notes": jb_notes + ts_notes,
    }


def dry_run():
    """Grade reference solutions. Agent tokens and first-try pass stay null."""
    rows = [grade(task, task["dir"]) for task in discover()]
    return {
        "mode": "dry-run",
        "agent_numbers": "unmeasured",
        "agent_tokens": None,
        "first_try_pass": None,
        "note": "No model was called. Prompt tokens, output tokens, retries, and first-try pass are unmeasured.",
        "tasks": rows,
        "reference_passed": sum(1 for row in rows if row["reference_pass"]),
        "reference_failed": sum(1 for row in rows if not row["reference_pass"]),
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--submit", type=Path, help="grade this directory instead of the reference")
    args = parser.parse_args()
    if args.submit:
        task = read_task(args.submit)
        report = {"mode": "submit", "agent_numbers": "unmeasured", "tasks": [grade(task, args.submit)]}
    else:
        report = dry_run()
    out = SPIKE / "evidence"
    out.mkdir(exist_ok=True)
    (out / "agent.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps({k: report[k] for k in ("mode", "agent_numbers", "reference_passed", "reference_failed")}, indent=2))
    for row in report["tasks"]:
        mark = "pass" if row["reference_pass"] else "FAIL"
        print(f"  {mark} {row['id']} jb={row['junebug_pass']} ts={row['typescript_pass']}")
        for note in row["notes"]:
            print("   ", note)
    if report.get("reference_failed"):
        raise SystemExit(1)


if __name__ == "__main__":
    main()
