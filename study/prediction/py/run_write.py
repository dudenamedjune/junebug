"""Greedy write-from-brief, one sample, temperature 0.

A program counts only when junebug parses or the JSX type-checks.
Teacher-forced bits of the gold program are measured by run_read.py.
This run is the free generation: tokens, time, and whether it parsed.
Threads are 4. Logprob scoring uses 1 thread because 4-thread matmul on
this CPU did not repeat; generation uses 4 so the samples finish.
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from briefs import writing_prefix
from check_program import parses_junebug, typecheck_tsx, unwrap
from common import OUT, Server, load_programs, prefill_prompt, write_text


def main():
    model = Path(sys.argv[1])
    key = model.stem
    OUT.mkdir(parents=True, exist_ok=True)
    work = OUT / "text"
    work.mkdir(exist_ok=True)
    summary_path = OUT / f"summary-{key}.json"
    lengths = {}
    if summary_path.exists():
        summary = json.loads(summary_path.read_text())
        for row in summary["rows"]:
            lengths[(row["form"], row["screen"])] = row["read"]["content_tokens"]
    programs = load_programs()
    server = Server(model, threads=4, ctx=4096)
    try:
        rows = []
        for program in programs:
            tag = f"{program['form']}-{program['screen']}"
            dest = OUT / f"gen-{key}-{tag}.json"
            if dest.exists():
                rows.append(json.loads(dest.read_text()))
                print(f"skip {tag}", flush=True)
                continue
            cap = lengths.get((program["form"], program["screen"]), 256)
            cap = max(64, min(384, int(cap) + 16))
            try:
                user = writing_prefix(program["screen"], program["form"])
                pre = prefill_prompt(server, user, work / f"gen-{tag}.prompt")
                gen = server.cmd(f"GEN {cap}")
                text = unwrap(gen["text"])
                if program["suffix"] == ".jb":
                    ok, err = parses_junebug(text)
                else:
                    ok, err = typecheck_tsx(text)
            except Exception as exc:
                row = {"form": program["form"], "screen": program["screen"], "error": str(exc)[:400], "parsed": False}
                dest.write_text(json.dumps(row, indent=2) + "\n")
                print(f"{tag} ERROR {exc}", flush=True)
                continue
            row = {
                "form": program["form"],
                "screen": program["screen"],
                "max_tokens": cap,
                "prompt_tokens": pre["n"],
                "sampled_tokens": gen["n"],
                "eog": gen["eog"],
                "prefill_us": pre["us"],
                "first_us": gen["first_us"],
                "gen_us": gen["us"],
                "ttft_s": (pre["us"] + gen["first_us"]) / 1e6,
                "total_s": (pre["us"] + gen["us"]) / 1e6,
                "parsed": ok,
                "error": err,
                "text": text,
            }
            dest.write_text(json.dumps(row, indent=2) + "\n")
            rows.append(row)
            print(
                f"{tag} tok {row['sampled_tokens']} eog {row['eog']} "
                f"parsed {ok} {row['total_s']:.1f}s",
                flush=True,
            )
        write_text(OUT / f"gen-summary-{key}.json", json.dumps(rows, indent=2))
    finally:
        server.close()


if __name__ == "__main__":
    main()
