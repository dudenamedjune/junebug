"""Token-count experiments for junebug v0.1 (SPEC §2.5, §17). Reproduce with:
    .venv/bin/python experiments/tokens.py
Every candidate syntax is printed from the SAME syntax trees by tools/printer.py (the formatter, with options),
so the variants differ only in the dimension under test. TS and Swift are hand-written
baselines in examples/*/ and are counted as files. Writes experiments/RESULTS.md and results.json."""
import glob, json, pathlib, re, sys
ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import tree as T, printer as PR
import tiktoken
from tokenizers import Tokenizer

TOKENIZERS = {}
for n in ("cl100k_base", "o200k_base"):
    enc = tiktoken.get_encoding(n)
    TOKENIZERS[n] = lambda s, enc=enc: len(enc.encode(s))
for label, hub in (("qwen2.5-coder", "Qwen/Qwen2.5-Coder-7B-Instruct"), ("deepseek-v3", "deepseek-ai/DeepSeek-V3"),
                   ("mistral-nemo", "mistralai/Mistral-Nemo-Instruct-2407"), ("llama-3", "NousResearch/Meta-Llama-3-8B")):
    try:
        tk = Tokenizer.from_pretrained(hub)
        TOKENIZERS[label] = lambda s, tk=tk: len(tk.encode(s, add_special_tokens=False).ids)
    except Exception as e:  # offline: skip, and say so in the report
        print(f"skipping {label}: {e}", file=sys.stderr)

PROGRAMS = sorted(p for p in glob.glob(str(ROOT / "examples/[0-9]*/*.jb")))
TREES = [T.build(open(p).read()) for p in PROGRAMS]


def strip_comments_tree(t):
    def rec(n):
        if isinstance(n, dict):
            n = {k: rec(v) for k, v in n.items() if k != "note"}
            return n
        if isinstance(n, list):
            return [rec(x) for x in n if not (isinstance(x, dict) and x.get("k") in ("comment", "blank"))]
        return n
    return rec(t)


def baseline(ext, comments=True):
    out = []
    for p in PROGRAMS:
        f = pathlib.Path(p[:-3] + ext)
        s = f.read_text()
        if not comments:
            s = "\n".join(l for l in s.splitlines() if not l.strip().startswith("//") and l.strip()) + "\n"
        out.append(s)
    return out


def corpus(comments=True, **opts):
    ts = TREES if comments else [strip_comments_tree(t) for t in TREES]
    return [PR.render(t, **opts) for t in ts]


def count(texts):
    return {name: sum(f(s) for s in texts) for name, f in TOKENIZERS.items()}


def mean(d):
    return sum(d.values()) / len(d)


results = {"tokenizers": list(TOKENIZERS), "programs": [str(pathlib.Path(p).relative_to(ROOT)) for p in PROGRAMS]}

# 1. headline: views vs baselines (comments stripped everywhere, so only code is compared)
headline = {
    "junebug": corpus(comments=False),
    "TypeScript baseline": baseline(".ts", comments=False),
    "Swift baseline": baseline(".swift", comments=False),
}
results["headline"] = {k: count(v) for k, v in headline.items()}
results["headline_chars"] = {k: sum(len(s) for s in v) for k, v in headline.items()}

# regression: the 0.1.0 corpus (examples 01-08). syntax did not change in 0.1.1, so these must equal the 0.1.0 numbers.
V010 = [i for i, p in enumerate(PROGRAMS) if re.search(r"examples/0[1-8]-", p)]
results["headline_v010"] = {k: count([v[i] for i in V010]) for k, v in headline.items()}
results["headline_v010_chars"] = {k: sum(len(v[i]) for i in V010) for k, v in headline.items()}

# per program, o200k
results["per_program_o200k"] = {}
enc = TOKENIZERS["o200k_base"]
for i, p in enumerate(PROGRAMS):
    name = str(pathlib.Path(p).relative_to(ROOT / "examples"))
    results["per_program_o200k"][name] = {k: enc(v[i]) for k, v in headline.items()}

# 2. single-dimension ablations on the junebug syntax (comments kept: identical across variants)
BASE = {}
ABLATIONS = {
    "conditionals": {"if / else (chosen)": BASE, "when / otherwise": {"lex": {"if": "when", "else": "otherwise"}}},
    "binding": {"let x be (chosen)": BASE, "let x =": {"lex": {"be": "="}}, "set x to (AppleScript/HyperTalk)": {"lex": {"let": "set", "be": "to"}},
                "x is (Hedy level 2)": {"lex": {"let": None, "be": "is"}}},
    "function header": {"to f gives T (chosen)": BASE, "fn f -> T": {"lex": {"to": "fn", "gives": "->"}},
                        "action f returns T (Quorum)": {"lex": {"to": "action", "gives": "returns"}}},
    "blocks": {"indent 2 (chosen)": BASE, "indent 4": {"indent": "    "}, "indent + end (Quorum/Ruby)": {"block": "end"},
               "braces": {"block": "braces"}},
    "comparison and logic words": {"is / is not / and / not / mod (chosen)": BASE,
                                   "== != && ! %": {"lex": {"is": "==", "is not": "!=", "and": "&&", "not": "!", "mod": "%"}}},
    "generic types": {"List of Int, Int or nothing (chosen)": BASE, "List[Int], Int?, Result[T, E]": {"types": "brackets"}},
    "pipelines": {"method chain .map() (chosen)": BASE, "|> map()": {"pipe": "pipe"}, "then map()": {"pipe": "then"}},
    "lambdas": {"x => body (chosen)": BASE, "each x gives body": {"lambda": "each"}, "fn(x) body": {"lambda": "fn"}},
    "loops": {"for each (chosen)": BASE, "for": {"lex": {"for each": "for"}}, "repeat with (HyperTalk)": {"lex": {"for each": "repeat with"}}},
    "comments": {"-- (chosen)": BASE, "//": {"comment": "//"}, "#": {"comment": "#"}},
    "defaults": {"or else (chosen)": BASE, "??": {"lex": {"or else": "??"}}},
    # the spellings and layout of the retired 0.1.0 agent syntax, one at a time on the canonical layout (SPEC §2.5, §17.2)
    "alternative spellings, one at a time (the retired 0.1.0 agent syntax)": {
        "chosen (all english)": BASE,
        "to -> fn": {"lex": {"to": "fn"}}, "export -> pub": {"lex": {"export": "pub"}}, "nothing -> nil": {"lex": {"nothing": "nil"}},
        "protocol -> proto": {"lex": {"protocol": "proto"}}, "mod -> %": {"lex": {"mod": "%"}}, "and -> &&": {"lex": {"and": "&&"}},
        "not -> !": {"lex": {"not": "!"}}, "is -> ==": {"lex": {"is": "=="}}, "is not -> !=": {"lex": {"is not": "!="}},
        "then -> ?": {"lex": {"then": "?"}}, "or else -> ??": {"lex": {"or else": "??"}}, "for each -> for": {"lex": {"for each": "for"}},
        "drop `has`": {"lex": {"has": None}}, "is one of -> =": {"lex": {"is one of": "="}}, "drop `let`": {"lex": {"let": None}},
    },
    "alternative layout, one at a time": {
        "chosen (indent 2, spaced)": BASE, "indent 1": {"indent": " "}, "tab indent": {"indent": "\t"},
        "no space around operators": {"tight_ops": True}, "no space after , and :": {"tight_punct": True},
    },
}
results["ablations"] = {}
for dim, variants in ABLATIONS.items():
    results["ablations"][dim] = {name: count(corpus(True, **opts)) for name, opts in variants.items()}

# 3. stdlib names: single token with a leading space? (tokenizers "already know" them)
# every name in the SPEC §14 surface
NAMES = ['print', 'panic', 'expect', 'asFloat', 'abs', 'description', 'min', 'max', 'parse', 'asText', 'rounded', 'floor', 'ceil', 'squareRoot', 'fixed', 'pi', 'count', 'isEmpty', 'trimmed', 'upper', 'lower', 'lines', 'words', 'split', 'startsWith', 'endsWith', 'contains', 'replace', 'first', 'last', 'reversed', 'indexed', 'at', 'map', 'filter', 'reduce', 'scan', 'tryMap', 'find', 'any', 'all', 'sortedBy', 'sorted', 'join', 'index', 'value', 'keys', 'values', 'entries', 'get', 'set', 'remove', 'key', 'items', 'add', 'isNothing', 'empty', 'readLine', 'read', 'write', 'list', 'now', 'millis', 'args', 'exit', 'Int', 'Float', 'Bool', 'Text', 'Nothing', 'Never', 'List', 'Map', 'Set', 'Indexed', 'Entry', 'Instant', 'FsError']
results["stdlib_names"] = {n: {k: f(" " + n) for k, f in TOKENIZERS.items()} for n in NAMES}

(ROOT / "experiments/results.json").write_text(json.dumps(results, indent=1) + "\n")

# ---------------------------------------------------------------- markdown
cols = list(TOKENIZERS)
md = ["# token experiments: results", "",
      "generated by `experiments/tokens.py`; do not edit by hand. corpus: every worked program in `examples/` "
      f"({len(PROGRAMS)} files). tokenizers: {', '.join(cols)}.", ""]
md += ["## 1. junebug vs baselines (code only, comments and blank lines stripped)", "",
       "| form | " + " | ".join(cols) + " | mean | vs TS | chars |", "|---|" + "---|" * (len(cols) + 3)]
ts_mean = mean(results["headline"]["TypeScript baseline"])
for k, v in results["headline"].items():
    md.append(f"| {k} | " + " | ".join(str(v[c]) for c in cols) + f" | {mean(v):.0f} | {100*(mean(v)/ts_mean-1):+.0f}% | {results['headline_chars'][k]} |")
md += ["", "### per program (o200k_base)", "", "| program | junebug | TS | Swift |", "|---|---|---|---|"]
for name, v in results["per_program_o200k"].items():
    md.append(f"| {name} | " + " | ".join(str(x) for x in v.values()) + " |")
ts010 = mean(results["headline_v010"]["TypeScript baseline"])
md += ["", "### the 0.1.0 corpus only (examples 01-08)", "",
       "| form | " + " | ".join(cols) + " | mean | vs TS | chars |", "|---|" + "---|" * (len(cols) + 3)]
for k, v in results["headline_v010"].items():
    md.append(f"| {k} | " + " | ".join(str(v[c]) for c in cols) + f" | {mean(v):.0f} | {100*(mean(v)/ts010-1):+.0f}% | {results['headline_v010_chars'][k]} |")
md += ["", "## 2. syntax ablations (one dimension at a time, same trees, comments kept)", "",
       "delta is the change in mean tokens across all tokenizers vs the chosen form.", ""]
for dim, variants in results["ablations"].items():
    md += [f"### {dim}", "", "| variant | " + " | ".join(cols) + " | mean | delta |", "|---|" + "---|" * (len(cols) + 2)]
    base = mean(next(iter(variants.values())))
    for name, v in variants.items():
        md.append(f"| {name} | " + " | ".join(str(v[c]) for c in cols) + f" | {mean(v):.0f} | {mean(v)-base:+.0f} ({100*(mean(v)/base-1):+.1f}%) |")
    md.append("")
multi = {n: v for n, v in results["stdlib_names"].items() if max(v.values()) > 1}
md += ["", "## 3. stdlib names (tokens for the name with a leading space)", "",
       f"{len(NAMES) - len(multi)} of {len(NAMES)} names are one token in every tokenizer. the rest:", "",
       "| name | " + " | ".join(cols) + " |", "|---|" + "---|" * len(cols)]
for n, v in multi.items():
    md.append(f"| `{n}` | " + " | ".join(str(v[c]) for c in cols) + " |")
(ROOT / "experiments/RESULTS.md").write_text("\n".join(md) + "\n")
print("\n".join(md))
