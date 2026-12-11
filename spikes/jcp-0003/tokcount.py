"""The six tokenizers used for the JCP-0002 counts. Importing this does not rewrite RESULTS.md."""
import tiktoken
from tokenizers import Tokenizer

TOKENIZERS = {}
ERRORS = {}

for name in ("cl100k_base", "o200k_base"):
    enc = tiktoken.get_encoding(name)
    TOKENIZERS[name] = lambda text, enc=enc: len(enc.encode(text))

for label, hub in (
    ("qwen2.5-coder", "Qwen/Qwen2.5-Coder-7B-Instruct"),
    ("deepseek-v3", "deepseek-ai/DeepSeek-V3"),
    ("mistral-nemo", "mistralai/Mistral-Nemo-Instruct-2407"),
    ("llama-3", "NousResearch/Meta-Llama-3-8B"),
):
    try:
        tk = Tokenizer.from_pretrained(hub)
        TOKENIZERS[label] = lambda text, tk=tk: len(tk.encode(text, add_special_tokens=False).ids)
    except Exception as exc:
        ERRORS[label] = str(exc)


def counts(text):
    return {name: fn(text) for name, fn in TOKENIZERS.items()}


def mean(row):
    values = list(row.values())
    return sum(values) / len(values) if values else 0
