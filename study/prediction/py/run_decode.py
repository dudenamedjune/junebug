"""Decoding experiments for one program (the search screen), greedy, n=1.

Rows:
  off                  unconstrained greedy
  jump                 same, but a forced keyword, comma, or colon is appended
  grammar              token mask from the exported GBNF, applied to llama.cpp logits
  llama-grammar-file   llama.cpp --grammar-file on the exported file (expected to fail)
  speculative          draft model plus ngram prompt lookup, via llama-server

xgrammar, sglang, and vllm are imported. If they are not installed, that is
the result. This machine has no GPU, so those servers are not claimed as run
unless a process actually starts.
"""
import json
import os
import subprocess
import time
import urllib.request
from pathlib import Path

import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))

from briefs import BRIEFS
from common import MODELS, OUT, ROOT, Server, prefill_prompt, render_prompt, write_text

FORCED = ROOT / "study/prediction/target/release/forced"
LOGIC = ROOT / "spikes/jcp-0003/grammar/phrase-logic.gbnf"
VIEW = ROOT / "spikes/jcp-0003/grammar/phrase-view.gbnf"
LLAMA_SERVER = Path("/tmp/llama.cpp/build/bin/llama-server")
SEARCH = (ROOT / "spikes/jcp-0001/screens/search.jb").read_text()


def user_prompt():
    start = (ROOT / "spikes/jcp-0003/tasks/01-status-sentence/start.jb").read_text()
    return (
        "The search screen is below. Change the empty-result sentence from "
        "\"no books match\" to \"nothing on the shelf\". Output only the full junebug program.\n\n"
        f"{start}"
    )


def jump_of(text):
    path = write_text(OUT / "text/decode-prefix.txt", text)
    vocab = write_text(OUT / "text/decode-one.json", json.dumps({"pieces": ["."]}))
    proc = subprocess.run(
        [str(FORCED), "mask", "--logic", str(LOGIC), "--view", str(VIEW),
         "--text", str(path), "--vocab", str(vocab), "--out", str(OUT / "text/decode-one.bin")],
        capture_output=True, text=True,
    )
    if proc.returncode != 0:
        return None, proc.stderr[-300:]
    data = json.loads(proc.stdout)
    return data.get("jump"), None


def mask_for(text, vocab_path, n_vocab, eos):
    path = write_text(OUT / "text/decode-prefix.txt", text)
    out = OUT / "text/decode-mask.bin"
    t0 = time.time()
    proc = subprocess.run(
        [str(FORCED), "mask", "--logic", str(LOGIC), "--view", str(VIEW),
         "--text", str(path), "--vocab", str(vocab_path), "--out", str(out)],
        capture_output=True, text=True,
    )
    seconds = time.time() - t0
    if proc.returncode != 0:
        return None, seconds, proc.stderr[-300:]
    raw = bytearray(out.read_bytes())
    # The mask is indexed by vocab order, which is token id order.
    for eid in eos:
        if eid < n_vocab:
            raw[eid // 8] |= 1 << (eid % 8)
    out.write_bytes(raw)
    info = json.loads(proc.stdout)
    info["mask_s"] = seconds
    return info, seconds, None


def greedy(server, cap):
    pre = prefill_prompt(server, user_prompt(), OUT / "text/decode-prompt.txt")
    gen = server.cmd(f"GEN {cap}")
    return {
        "mode": "off",
        "prompt_tokens": pre["n"],
        "sampled_tokens": gen["n"],
        "jumped_tokens": 0,
        "eog": gen["eog"],
        "ttft_s": (pre["us"] + gen["first_us"]) / 1e6,
        "total_s": (pre["us"] + gen["us"]) / 1e6,
        "text": gen["text"],
    }


def with_jumps(server, cap):
    pre = prefill_prompt(server, user_prompt(), OUT / "text/decode-prompt.txt")
    text = ""
    sampled = 0
    jumped = 0
    eog = False
    t0 = time.time()
    first = None
    for _ in range(cap):
        jump, err = jump_of(text)
        if err:
            return {"mode": "jump", "error": err, "text": text}
        if jump:
            piece_path = write_text(OUT / "text/decode-jump.txt", jump)
            adv = server.cmd(f"ADVANCE {piece_path}")
            text += jump
            jumped += adv["n"]
            if first is None:
                first = time.time()
            continue
        sample = server.cmd("SAMPLE -")
        if first is None:
            first = time.time()
        if sample["eog"]:
            eog = True
            break
        text += sample["text"]
        sampled += 1
    return {
        "mode": "jump",
        "prompt_tokens": pre["n"],
        "sampled_tokens": sampled,
        "jumped_tokens": jumped,
        "eog": eog,
        "ttft_s": (first - t0) + pre["us"] / 1e6 if first else None,
        "total_s": (time.time() - t0) + pre["us"] / 1e6,
        "text": text,
    }


def imports():
    found = {}
    for name in ("xgrammar", "sglang", "vllm"):
        try:
            __import__(name)
            found[name] = "imported"
        except Exception as exc:
            found[name] = f"{type(exc).__name__}: {exc}".splitlines()[0][:240]
    return found


def llama_grammar_file(model):
    proc = subprocess.run(
        ["/tmp/llama.cpp/build/bin/llama-cli", "-m", str(model),
         "--grammar-file", str(LOGIC), "-p", "a book is", "-n", "8",
         "--temp", "0", "--no-jinja", "--simple-io", "-t", "2", "--no-display-prompt"],
        capture_output=True, text=True,
    )
    err = proc.stderr
    line = next((ln for ln in err.splitlines() if "error parsing grammar" in ln or "failed to parse" in ln), "")
    return {"exit": proc.returncode, "parse_error": line, "stderr_head": "\n".join(err.splitlines()[:8])}


def speculative(model, draft, port):
    """One completion. Returns timings including draft_n when the server reports them."""
    user = render_prompt(model, user_prompt())
    # The start file is inside the prompt so ngram lookup has a source.
    prompt_path = write_text(OUT / "text/spec-prompt.txt", user)
    log = Path(f"/tmp/spec-{port}.err")
    proc = subprocess.Popen(
        [str(LLAMA_SERVER), "-m", str(model), "--model-draft", str(draft),
         "--spec-type", "draft-simple,ngram-simple",
         "--spec-ngram-simple-size-n", "4", "--spec-draft-n-max", "4",
         "-c", "4096", "-t", "4", "--port", str(port), "--temp", "0", "-n", "128"],
        stdout=subprocess.DEVNULL, stderr=log.open("w"),
    )
    url = f"http://127.0.0.1:{port}/completion"
    body = json.dumps({
        "prompt": user,
        "n_predict": 96,
        "temperature": 0,
        "cache_prompt": False,
    }).encode()
    data = None
    error = None
    for _ in range(180):
        if proc.poll() is not None:
            error = log.read_text()[-800:]
            break
        try:
            req = urllib.request.Request(url, data=body, headers={"Content-Type": "application/json"})
            with urllib.request.urlopen(req, timeout=120) as res:
                data = json.loads(res.read().decode())
            break
        except Exception:
            time.sleep(1)
    proc.terminate()
    try:
        proc.wait(timeout=10)
    except subprocess.TimeoutExpired:
        proc.kill()
    if data is None:
        return {"mode": "speculative", "error": error or "no response", "log_tail": log.read_text()[-500:]}
    timings = data.get("timings") or {}
    draft_n = timings.get("draft_n")
    accepted = timings.get("draft_n_accepted")
    rate = (accepted / draft_n) if draft_n else None
    return {
        "mode": "speculative",
        "sampled_tokens": data.get("tokens_predicted"),
        "ttft_s": None,
        "total_s": (timings.get("prompt_ms", 0) + timings.get("predicted_ms", 0)) / 1000,
        "draft_n": draft_n,
        "draft_n_accepted": accepted,
        "acceptance": rate,
        "text": data.get("content", "")[:2000],
        "note": "draft_n is absent when the server drafted nothing",
    }


def main():
    which = sys.argv[1]
    OUT.mkdir(parents=True, exist_ok=True)
    if which == "imports":
        write_text(OUT / "decode-imports.json", json.dumps(imports(), indent=2))
        print(imports())
        return
    if which == "grammar-file":
        model = Path(sys.argv[2])
        result = llama_grammar_file(model)
        write_text(OUT / "decode-llama-grammar-file.json", json.dumps(result, indent=2))
        print(result["parse_error"] or result["exit"])
        return
    if which == "spec":
        model = Path(sys.argv[2])
        draft = Path(sys.argv[3])
        port = int(sys.argv[4])
        result = speculative(model, draft, port)
        write_text(OUT / f"decode-spec-{model.stem}.json", json.dumps(result, indent=2))
        print({k: result.get(k) for k in ("sampled_tokens", "acceptance", "draft_n", "error", "total_s")})
        return
    if which == "grammar":
        model = Path(sys.argv[2])
        cap = int(sys.argv[3])
        server = Server(model, threads=4, ctx=4096)
        try:
            vocab_path = OUT / f"vocab-{model.stem}.json"
            if not vocab_path.exists():
                server.cmd(f"VOCAB {vocab_path}")
            vocab = json.loads(vocab_path.read_text())
            pre = prefill_prompt(server, user_prompt(), OUT / "text/decode-prompt.txt")
            text = ""
            sampled = 0
            mask_times = []
            eog = False
            error = None
            t0 = time.time()
            first = None
            for _ in range(cap):
                info, seconds, err = mask_for(text, vocab_path, vocab["n_vocab"], vocab["eos"])
                mask_times.append(seconds)
                if err or info is None:
                    error = err
                    break
                if seconds > 8 and sampled >= 2:
                    error = "stopped: a mask took longer than 8s"
                    break
                sample = server.cmd(f"SAMPLE {OUT / 'text/decode-mask.bin'}")
                if first is None:
                    first = time.time()
                if sample["eog"]:
                    eog = True
                    break
                text += sample["text"]
                sampled += 1
            row = {
                "mode": "grammar",
                "prompt_tokens": pre["n"],
                "sampled_tokens": sampled,
                "eog": eog,
                "mask_s_mean": (sum(mask_times) / len(mask_times)) if mask_times else None,
                "mask_s_max": max(mask_times) if mask_times else None,
                "ttft_s": (first - t0) + pre["us"] / 1e6 if first else None,
                "total_s": (time.time() - t0) + pre["us"] / 1e6,
                "error": error,
                "text": text,
            }
        finally:
            server.close()
        write_text(OUT / f"decode-grammar-{model.stem}.json", json.dumps(row, indent=2))
        print("grammar", row["sampled_tokens"], "mask_mean", row["mask_s_mean"], row["error"])
        return
    if which == "greedy":
        model = Path(sys.argv[2])
        cap = int(sys.argv[3])
        server = Server(model, threads=4, ctx=4096)
        try:
            row = greedy(server, cap)
            jumped = with_jumps(server, cap)
        finally:
            server.close()
        write_text(OUT / f"decode-off-{model.stem}.json", json.dumps(row, indent=2))
        write_text(OUT / f"decode-jump-{model.stem}.json", json.dumps(jumped, indent=2))
        print("off", row["sampled_tokens"], f"{row['total_s']:.1f}s")
        print("jump", jumped.get("sampled_tokens"), "jumped", jumped.get("jumped_tokens"), jumped.get("error"))
        return
    print("usage: imports | grammar-file MODEL | spec MODEL DRAFT PORT | greedy MODEL CAP")
    sys.exit(2)


if __name__ == "__main__":
    main()
