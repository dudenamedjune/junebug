#!/usr/bin/env python3
"""Token cost of missing operators: word spelling versus symbol.

The six tokenizers are the ones in SPEC §2.5: cl100k_base, o200k_base,
qwen2.5-coder, deepseek-v3, mistral-nemo, llama-3. Each pair is the same
sentence. A negative delta means the symbol form is fewer tokens.
"""
import json
import sys
from pathlib import Path

import tiktoken
from tokenizers import Tokenizer

ROOT = Path(__file__).resolve().parents[2]
OUT = Path(__file__).resolve().parents[1] / "generated"
OUT.mkdir(parents=True, exist_ok=True)

TOKENIZERS = {}
enc = tiktoken.get_encoding("cl100k_base")
TOKENIZERS["cl100k_base"] = lambda s, enc=enc: len(enc.encode(s))
enc = tiktoken.get_encoding("o200k_base")
TOKENIZERS["o200k_base"] = lambda s, enc=enc: len(enc.encode(s))

HUBS = [
    ("qwen2.5-coder", "Qwen/Qwen2.5-Coder-7B-Instruct"),
    ("deepseek-v3", "deepseek-ai/DeepSeek-V3"),
    ("mistral-nemo", "mistralai/Mistral-Nemo-Instruct-2407"),
    ("llama-3", "NousResearch/Meta-Llama-3-8B"),
]
skipped = []
for label, hub in HUBS:
    try:
        tk = Tokenizer.from_pretrained(hub)
        TOKENIZERS[label] = lambda s, tk=tk: len(tk.encode(s, add_special_tokens=False).ids)
    except Exception as e:
        skipped.append(f"{label}: {e}")
        print(f"skipping {label}: {e}", file=sys.stderr)

# One use, as a formatted junebug line (spaces around words, as §7.3 would print).
PAIRS = [
    ("bitwise and", "flags bit and mask", "flags & mask"),
    ("bitwise or", "flags bit or mask", "flags | mask"),
    ("bitwise xor", "flags bit xor mask", "flags ^ mask"),
    ("bitwise not", "bit not flags", "~flags"),
    ("shift left", "n shifted left by k", "n << k"),
    ("shift right", "n shifted right by k", "n >> k"),
    ("power", "n to the power k", "n ** k"),
    ("unsigned", "count: UInt", "count: u64"),
    ("unsigned words", "count: UInt", "count: unsigned Int"),
    ("logical xor", "a xor b", "a != b"),
    ("logical xor vs is not", "a xor b", "a is not b"),
    ("implies", "a implies b", "a => b"),
    ("implies arrow", "a implies b", "a -> b"),
]

# A whole function, one use, so the delta is not just a bare symbol.
FUNCTIONS = [
    (
        "bitwise and",
        "to keep(flags: Int, mask: Int) gives Int\n  flags bit and mask\n",
        "to keep(flags: Int, mask: Int) gives Int\n  flags & mask\n",
    ),
    (
        "bitwise or",
        "to join(flags: Int, mask: Int) gives Int\n  flags bit or mask\n",
        "to join(flags: Int, mask: Int) gives Int\n  flags | mask\n",
    ),
    (
        "bitwise xor",
        "to toggle(flags: Int, mask: Int) gives Int\n  flags bit xor mask\n",
        "to toggle(flags: Int, mask: Int) gives Int\n  flags ^ mask\n",
    ),
    (
        "bitwise not",
        "to invert(flags: Int) gives Int\n  bit not flags\n",
        "to invert(flags: Int) gives Int\n  ~flags\n",
    ),
    (
        "shift left",
        "to scale(n: Int, k: Int) gives Int\n  n shifted left by k\n",
        "to scale(n: Int, k: Int) gives Int\n  n << k\n",
    ),
    (
        "shift right",
        "to shrink(n: Int, k: Int) gives Int\n  n shifted right by k\n",
        "to shrink(n: Int, k: Int) gives Int\n  n >> k\n",
    ),
    (
        "power",
        "to raised(n: Int, k: Int) gives Int\n  n to the power k\n",
        "to raised(n: Int, k: Int) gives Int\n  n ** k\n",
    ),
    (
        "unsigned",
        "to size(count: UInt) gives UInt\n  count\n",
        "to size(count: u64) gives u64\n  count\n",
    ),
    (
        "logical xor",
        "to differ(a: Bool, b: Bool) gives Bool\n  a xor b\n",
        "to differ(a: Bool, b: Bool) gives Bool\n  a != b\n",
    ),
    (
        "implies",
        "to follows(a: Bool, b: Bool) gives Bool\n  a implies b\n",
        "to follows(a: Bool, b: Bool) gives Bool\n  a => b\n",
    ),
]


def counts(text):
    return {name: fn(text) for name, fn in TOKENIZERS.items()}


def mean(d):
    return sum(d.values()) / len(d)


def pack(word, symbol):
    cw, cs = counts(word), counts(symbol)
    return {
        "word_tokens": cw,
        "symbol_tokens": cs,
        "word_mean": mean(cw),
        "symbol_mean": mean(cs),
        "delta_mean": mean(cs) - mean(cw),
        "word_chars": len(word),
        "symbol_chars": len(symbol),
    }


lines = []
for name, word, symbol in PAIRS:
    row = pack(word, symbol)
    row["name"] = name
    row["word"] = word
    row["symbol"] = symbol
    row["kind"] = "line"
    lines.append(row)

functions = []
for name, word, symbol in FUNCTIONS:
    row = pack(word, symbol)
    row["name"] = name
    row["word"] = word
    row["symbol"] = symbol
    row["kind"] = "function"
    functions.append(row)

# §2.5 corpus mean, quoted from the spec table, not re-measured here.
CORPUS_MEAN = 2412
for row in lines + functions:
    row["delta_vs_corpus_pct"] = 100.0 * row["delta_mean"] / CORPUS_MEAN

payload = {
    "tokenizers": list(TOKENIZERS),
    "skipped": skipped,
    "corpus_mean_cited": CORPUS_MEAN,
    "lines": lines,
    "functions": functions,
}
(OUT / "tokens.json").write_text(json.dumps(payload, indent=1) + "\n")

cols = list(TOKENIZERS)
md = [
    "Measured by `audit/tokens/measure.py`. Six tokenizers from §2.5.",
    f"Loaded: {', '.join(cols)}.",
]
if skipped:
    md.append("Skipped: " + "; ".join(skipped))
md.append("")
md.append("Delta is symbol minus word, mean across the loaded tokenizers. Negative means the symbol is cheaper. The corpus column is that delta as a percent of the §2.5 junebug mean (2412), which is one use against the whole existing corpus, not a re-run of `experiments/tokens.py`.")
md.append("")
md.append("### one line")
md.append("")
md.append("| pair | word | symbol | " + " | ".join(cols) + " | mean delta | vs corpus |")
md.append("|---|---|---|" + "---|" * len(cols) + "---|---|")
for row in lines:
    per = " | ".join(
        f"{row['symbol_tokens'][c] - row['word_tokens'][c]:+d}" for c in cols
    )
    word = row["word"].replace("|", "\\|")
    symbol = row["symbol"].replace("|", "\\|")
    md.append(
        f"| {row['name']} | `{word}` | `{symbol}` | {per} | {row['delta_mean']:+.2f} | {row['delta_vs_corpus_pct']:+.3f}% |"
    )
md.append("")
md.append("### one function")
md.append("")
md.append("| pair | mean word | mean symbol | mean delta | vs corpus | chars word | chars symbol |")
md.append("|---|---|---|---|---|---|---|")
for row in functions:
    md.append(
        f"| {row['name']} | {row['word_mean']:.2f} | {row['symbol_mean']:.2f} | {row['delta_mean']:+.2f} | {row['delta_vs_corpus_pct']:+.3f}% | {row['word_chars']} | {row['symbol_chars']} |"
    )
(OUT / "tokens.md").write_text("\n".join(md) + "\n")
print("\n".join(md))
