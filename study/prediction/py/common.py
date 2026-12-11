"""Shared paths and program lists for the prediction-cost study."""
import json
import subprocess
from pathlib import Path

ROOT = Path("/agent/repos/junebug")
STUDY = ROOT / "study" / "prediction"
OUT = STUDY / "out"
FORCED = STUDY / "target" / "release" / "forced"
LOGPROBS = Path("/tmp/prediction-bin/logprobs")
MODELS_DIR = Path("/tmp/prediction-models")
PY = Path("/tmp/pred-venv/bin/python")

MODELS = [
    {
        "key": "qwen2.5-coder",
        "file": MODELS_DIR / "qwen2.5-coder-7b-instruct-q6_k.gguf",
        "draft": MODELS_DIR / "qwen2.5-coder-0.5b-instruct-q8_0.gguf",
        "quant": "Q6_K",
        "draft_quant": "Q8_0",
        "family": "qwen2.5-coder-7b-instruct",
    },
    {
        "key": "llama-3",
        "file": MODELS_DIR / "Meta-Llama-3-8B-Instruct-Q6_K.gguf",
        "draft": MODELS_DIR / "Llama-3.2-1B-Instruct-Q6_K.gguf",
        "quant": "Q6_K",
        "draft_quant": "Q6_K",
        "family": "Meta-Llama-3-8B-Instruct",
    },
    {
        "key": "deepseek-coder",
        "file": MODELS_DIR / "deepseek-coder-6.7b-instruct.Q6_K.gguf",
        "draft": MODELS_DIR / "deepseek-coder-1.3b-instruct.Q6_K.gguf",
        "quant": "Q6_K",
        "draft_quant": "Q6_K",
        "family": "deepseek-coder-6.7b-instruct",
    },
]

SCREENS = ("search", "join", "detail")
FORMS = {
    "junebug": lambda name: ROOT / "spikes/jcp-0001/screens" / f"{name}.jb",
    "jsx-usestate": lambda name: ROOT / "spikes/jcp-0001/tokens" / f"{name}.jsx",
    "jsx-same-behavior": lambda name: ROOT / "spikes/jcp-0001/tokens/fair" / f"{name}.jsx",
}


def code_only(text, suffix):
    marker = "--" if suffix == ".jb" else "//"
    kept = []
    for line in text.splitlines():
        stripped = line.strip()
        if not stripped or stripped.startswith(marker):
            continue
        kept.append(line)
    return "\n".join(kept) + "\n"


def load_programs():
    programs = []
    for form, path_of in FORMS.items():
        for name in SCREENS:
            path = path_of(name)
            raw = path.read_text()
            programs.append({
                "form": form,
                "screen": name,
                "path": str(path),
                "suffix": path.suffix,
                "raw": raw,
                "code": code_only(raw, path.suffix),
            })
    return programs


class Server:
    """One llama.cpp logprobs process. Load a model once, score many files."""

    def __init__(self, model_path, threads=4, ctx=4096):
        self.model = str(model_path)
        self.proc = subprocess.Popen(
            [str(LOGPROBS), "serve", "--model", str(model_path), "--threads", str(threads), "--ctx", str(ctx)],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            bufsize=1,
        )
        self.ready = self.proc.stderr.readline()

    def cmd(self, line):
        if self.proc.poll() is not None:
            err = self.proc.stderr.read() if self.proc.stderr else ""
            raise RuntimeError(f"logprobs exited: {err[-500:]}")
        self.proc.stdin.write(line + "\n")
        self.proc.stdin.flush()
        reply = self.proc.stdout.readline()
        if not reply:
            err = self.proc.stderr.read() if self.proc.stderr else ""
            raise RuntimeError(f"no reply to {line[:80]}: {err[-500:]}")
        data = json.loads(reply)
        if not data.get("ok", False):
            raise RuntimeError(data.get("error", reply))
        return data

    def close(self):
        try:
            self.cmd("QUIT")
        except Exception:
            pass
        try:
            self.proc.terminate()
        except Exception:
            pass


# This GGUF has no chat template. llama.cpp would wrap it as ChatML, which this
# model was not trained on. The instruct card uses ### Instruction / ### Response.
DEEPSEEK_PREAMBLE = (
    "You are an AI programming assistant, utilizing the Deepseek Coder model, "
    "developed by Deepseek Company, and you only answer questions related to computer science. "
    "For politically sensitive questions, security and privacy issues, and other non-computer "
    "science questions, you will refuse to answer.\n"
    "### Instruction:\n"
)


def render_prompt(model, user):
    """The same string PROMPT would prefill. DeepSeek has no template in its GGUF."""
    manual = manual_prompt(model, user)
    if manual is not None:
        return manual
    name = Path(model).name.lower()
    if "llama-3" in name:
        body = user.strip()
        return (
            "<|start_header_id|>user<|end_header_id|>\n\n"
            f"{body}<|eot_id|><|start_header_id|>assistant<|end_header_id|>\n\n"
        )
    return f"<|im_start|>user\n{user}<|im_end|>\n<|im_start|>assistant\n"


def manual_prompt(model, user):
    if "deepseek" in Path(model).name.lower():
        return DEEPSEEK_PREAMBLE + user.rstrip() + "\n### Response:\n"
    return None


def prefill_prompt(server, user, path):
    """Render the user turn and prefill it. Returns the PREFILL reply."""
    manual = manual_prompt(server.model, user)
    if manual is not None:
        write_text(path, manual)
        pre = server.cmd(f"PREFILL {path}")
        pre["template"] = "deepseek-coder-###-instruction"
        return pre
    user_path = write_text(Path(str(path) + ".user"), user)
    rendered = server.cmd(f"PROMPT {user_path}")
    write_text(path, rendered["prompt"])
    pre = server.cmd(f"PREFILL {path}")
    pre["template"] = rendered.get("template", "")
    return pre


def write_text(path, text):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    return path
