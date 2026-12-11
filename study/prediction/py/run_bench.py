"""Real 10-task agent run. One greedy sample, one retry if the grade fails.

pass@1 is the first sample. A retry is a second sample with the same prompt
and a larger token cap. Junebug is graded by harness.grade_junebug and
TypeScript by harness.grade_typescript, separately, so the other language's
reference cannot pass the task.
"""
import json
import os
import sys
import time
from pathlib import Path

ROOT = Path("/agent/repos/junebug")
sys.path.insert(0, str(ROOT / "spikes" / "jcp-0003"))
sys.path.insert(0, str(Path(__file__).resolve().parent))

import harness  # noqa: E402
from common import OUT, Server, prefill_prompt, write_text
from check_program import unwrap


def prompt_for(task, lang):
    brief = (task["dir"] / "brief.txt").read_text().strip()
    start = (task["dir"] / task["start"]).read_text()
    if lang == "junebug":
        return (
            "Edit the junebug program so it does what the task says. "
            "Output only the full program.\n\n"
            f"Task:\n{brief}\n\n"
            f"Current program:\n{start}"
        )
    test = ""
    for name in task.get("ts_tests", []):
        test += (task["dir"] / name).read_text() + "\n"
    return (
        "Write solution.ts in TypeScript so the tests pass. "
        "Output only the program.\n\n"
        f"Task:\n{brief}\n\n"
        f"Tests:\n{test}"
    )


def grade(task, lang, text):
    directory = OUT / "submit" / task["id"] / lang
    directory.mkdir(parents=True, exist_ok=True)
    if lang == "junebug":
        name = task["solution"]
        (directory / name).write_text(text)
        for extra in task.get("jb_tests", []):
            (directory / extra).write_text((task["dir"] / extra).read_text())
        if task["kind"] == "core" and "start" in task:
            (directory / task["start"]).write_text((task["dir"] / task["start"]).read_text())
        return harness.grade_junebug(task, directory)
    (directory / "solution.ts").write_text(text)
    for extra in task.get("ts_tests", []):
        (directory / extra).write_text((task["dir"] / extra).read_text())
    return harness.grade_typescript(task, directory)


def once(server, task, lang, cap):
    user = prompt_for(task, lang)
    pre = prefill_prompt(server, user, OUT / "text" / f"bench-{task['id']}-{lang}.prompt")
    gen = server.cmd(f"GEN {cap}")
    text = unwrap(gen["text"])
    try:
        ok, notes = grade(task, lang, text)
    except Exception as exc:
        # A program that does not parse raises inside the phrase-screen grader.
        # That is a failed sample. Keep the token counts.
        ok, notes = False, [f"{type(exc).__name__}: {exc}".splitlines()[0][:300]]
    return {
        "ok": ok,
        "notes": notes,
        "prompt_tokens": pre["n"],
        "sampled_tokens": gen["n"],
        "eog": gen["eog"],
        "prefill_us": pre["us"],
        "gen_us": gen["us"],
        "seconds": (pre["us"] + gen["us"]) / 1e6,
        "text": text,
    }


def main():
    os.environ["NODE_PATH"] = str(ROOT / "spikes/jcp-0003/node_modules")
    model = Path(sys.argv[1])
    key = model.stem
    OUT.mkdir(parents=True, exist_ok=True)
    tasks = harness.discover()
    server = Server(model, threads=4, ctx=4096)
    rows = []
    try:
        for task in tasks:
            for lang in ("junebug", "typescript"):
                dest = OUT / f"bench-{key}-{task['id']}-{lang}.json"
                if dest.exists():
                    rows.append(json.loads(dest.read_text()))
                    print(f"skip {task['id']} {lang}", flush=True)
                    continue
                cap = 320 if task["kind"] == "phrase-screen" else 160
                t0 = time.time()
                try:
                    first = once(server, task, lang, cap)
                except Exception as exc:
                    row = {"model": key, "task": task["id"], "lang": lang, "error": str(exc)[:400], "pass_at_1": False, "solved": False, "retries": 0, "tokens": 0, "seconds": 0}
                    dest.write_text(json.dumps(row, indent=2) + "\n")
                    print(f"{task['id']} {lang} ERROR {exc}", flush=True)
                    continue
                retries = 0
                second = None
                if not first["ok"]:
                    retries = 1
                    try:
                        second = once(server, task, lang, cap + 64)
                    except Exception as exc:
                        second = {"ok": False, "notes": [str(exc)[:300]], "prompt_tokens": 0, "sampled_tokens": 0, "seconds": 0, "eog": False}
                solved = first["ok"] or (second or {}).get("ok", False)
                used = first if first["ok"] or second is None or not second["ok"] else second
                if first["ok"]:
                    used = first
                row = {
                    "model": key,
                    "task": task["id"],
                    "kind": task["kind"],
                    "lang": lang,
                    "pass_at_1": first["ok"],
                    "retries": retries,
                    "solved": solved,
                    "tokens": (first["prompt_tokens"] + first["sampled_tokens"])
                    + (0 if not retries else second["prompt_tokens"] + second["sampled_tokens"]),
                    "seconds": first["seconds"] + (0 if not retries else second["seconds"]),
                    "first": {k: v for k, v in first.items() if k != "text"},
                    "retry": None if second is None else {k: v for k, v in second.items() if k != "text"},
                    "wall_s": time.time() - t0,
                }
                dest.write_text(json.dumps(row, indent=2) + "\n")
                (dest.with_suffix(".txt")).write_text(first["text"])
                rows.append(row)
                print(
                    f"{task['id']} {lang} pass@1 {first['ok']} solved {solved} "
                    f"tok {row['tokens']} {row['seconds']:.1f}s",
                    flush=True,
                )
    finally:
        server.close()
    write_text(OUT / f"bench-summary-{key}.json", json.dumps(rows, indent=2))


if __name__ == "__main__":
    main()
