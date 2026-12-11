"""Reading perplexity and teacher-forced writing cost.

One model stays loaded. Each program is scored twice:
  read: the code alone (BOS context)
  write: the same code after a shared task description
Programs are the comment-stripped sources. Gold files are checked for a
parse (junebug) or a tree-sitter parse (JSX) before they are scored.
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, "/agent/repos/junebug/spikes/jcp-0001")
sys.path.insert(0, str(Path(__file__).resolve().parent))

import logiclang
import viewlang

from briefs import writing_prefix
from common import FORCED, OUT, SCREENS, Server, load_programs, write_text


def parses_junebug(src):
    logic, view = viewlang.split_screen(src)
    logiclang.PARSER.parse(logiclang.lex_logic(logic))
    viewlang.PARSER.parse(viewlang.lex_view(view))


def parses_tsx(path):
    import subprocess
    proc = subprocess.run(
        [str(FORCED), "tsx", "--file", str(path)],
        capture_output=True, text=True, check=True,
    )
    data = json.loads(proc.stdout)
    if not data["parsed"]:
        raise RuntimeError(f"tree-sitter errors in {path}")
    return data


def gate(programs):
    for program in programs:
        if program["suffix"] == ".jb":
            parses_junebug(program["raw"])
            parses_junebug(program["code"])
        else:
            info = parses_tsx(program["path"])
            program["tsx_tokens"] = info["tokens"]
            program["tsx_fraction"] = info["fraction"]
            program["tsx_syntax_fraction"] = info["syntax_fraction"]


def summarize(score, program):
    first = score["first_id"]
    bos = score["bos_id"]
    content = score["n_tokens"] - (1 if first == bos and bos >= 0 else 0)
    return {
        "form": program["form"],
        "screen": program["screen"],
        "n_tokens_with_bos": score["n_tokens"],
        "content_tokens": content,
        "n_scored": score["n_scored"],
        "bits_per_token": score["bits_per_token"],
        "perplexity": score["perplexity"],
        "boundary": score["boundary"],
        "seconds": score["seconds"],
        "n_params": score["n_params"],
        "model_bytes": score["model_bytes"],
    }


def main():
    if len(sys.argv) != 2:
        print("usage: run_read.py <model-path>", file=sys.stderr)
        sys.exit(2)
    model = Path(sys.argv[1])
    key = model.stem
    OUT.mkdir(parents=True, exist_ok=True)
    work = OUT / "text"
    work.mkdir(exist_ok=True)
    programs = load_programs()
    gate(programs)
    words = json.loads(subprocess_words())
    write_text(work / "words.txt", "\n".join(words) + "\n")

    # One thread. Four threads changed individual token logprobs by up to
    # about 0.45 bits on this CPU, so the bits are not repeatable.
    server = Server(model, threads=1)
    try:
        counted = server.cmd(f"COUNT {work / 'words.txt'}")
        write_text(OUT / f"words-{key}.json", json.dumps(counted["words"], indent=2))
        rows = []
        for program in programs:
            tag = f"{program['form']}-{program['screen']}"
            code_path = write_text(work / f"{tag}.txt", program["code"])
            read_out = OUT / f"read-{key}-{tag}.json"
            server.cmd(f"SCORE {code_path} - {read_out}")
            read = json.loads(read_out.read_text())
            prefix_path = write_text(work / f"{tag}.prefix", writing_prefix(program["screen"], program["form"]))
            write_out = OUT / f"write-{key}-{tag}.json"
            server.cmd(f"SCORE {code_path} {prefix_path} {write_out}")
            written = json.loads(write_out.read_text())
            row = {
                "form": program["form"],
                "screen": program["screen"],
                "bytes": len(program["code"].encode()),
                "read": summarize(read, program),
                "write": summarize(written, program),
                "top_bits": top_bits(read),
            }
            rows.append(row)
            print(
                f"{tag} read {row['read']['content_tokens']} tok "
                f"{row['read']['bits_per_token']:.3f} bpt "
                f"write {row['write']['bits_per_token']:.3f} bpt "
                f"boundary {row['write']['boundary']}",
                flush=True,
            )
        summary = {"model": str(model), "rows": rows, "words": counted["words"]}
        write_text(OUT / f"summary-{key}.json", json.dumps(summary, indent=2))
    finally:
        server.close()


def top_bits(score, n=8):
    tokens = sorted(score["tokens"], key=lambda t: -t["bits"])[:n]
    return [{"text": t["text"], "bits": t["bits"], "i": t["i"]} for t in tokens]


def subprocess_words():
    import subprocess
    proc = subprocess.run([str(FORCED), "words"], capture_output=True, text=True, check=True)
    return proc.stdout


if __name__ == "__main__":
    main()
