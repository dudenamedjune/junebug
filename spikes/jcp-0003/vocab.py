"""Token counts for keywords and phrase words, plus the article-drop experiment.

The article drop is not adopted. The screens on disk stay as they are. A word is
flagged only when every loaded tokenizer splits it. An alternative is reported
only when it was measured as one token on every one of those tokenizers.
"""
import json
import re
import sys
from pathlib import Path

import tokcount as TZ

ROOT = Path(__file__).resolve().parents[2]
SPIKE = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT / "spikes" / "jcp-0001"))

import logiclang  # noqa: E402
import viewlang  # noqa: E402

# Candidates to try. Reported only if a measurement says the candidate is one token everywhere.
ALTERNATIVES = {
    "otherwise": ["else", "other"],
    "ignoring": ["skip", "ignore"],
    "contains": ["has", "holds"],
    "nothing": ["none", "empty"],
    "submitting": ["submit", "send"],
    "scrolling": ["scroll"],
    "described": ["about"],
    "between": ["gap"],
    "hinting": ["hint"],
    "waiting": ["wait"],
    "picture": ["image", "pic"],
    "switching": ["switch"],
    "retrying": ["retry"],
    "opening": ["open"],
    "arrives": ["comes"],
    "accepted": ["ok"],
    "selects": ["pick", "choose"],
    "fails": ["fail"],
    "beside": ["by", "next"],
    "goes": ["go"],
    "pressing": ["press"],
    "retries": ["retry"],
    "shows": ["show"],
    "submits": ["send", "submit"],
    "tapping": ["tap"],
    "typing": ["type"],
    "blank": ["empty"],
    "starts": ["start"],
    "keeps": ["keep"],
    "whose": ["with"],
    "hearing": ["hear"],
    "goingBack": ["back"],
    "going back": ["back"],
    "smallPrint": ["note"],
    "small print": ["note"],
    "for each": ["each"],
    "or else": ["else"],
    "is one of": ["one"],
    "is not": ["not"],
}

PHRASES = [
    "going back", "small print", "for each", "or else", "is one of", "is not",
    "goingBack", "smallPrint",
]


def words():
    found = []
    seen = set()

    def add(word, source):
        if word not in seen:
            seen.add(word)
            found.append((word, source))

    for word in sorted(logiclang.KEYWORDS):
        add(word, "phrase logic")
    for word in sorted(viewlang.KEYWORDS):
        add(word, "phrase view")
    lexical = (ROOT / "grammar/lexical.ebnf").read_text().splitlines()
    chunk = []
    keep = False
    for line in lexical:
        if line.startswith("keyword") or line.startswith("phrase"):
            keep = True
        elif keep and line and not line[0].isspace():
            keep = False
        if keep:
            chunk.append(line)
    for word in re.findall(r'"([^"]+)"', "\n".join(chunk)):
        add(word, "core")
    for word in PHRASES:
        add(word, "glossary")
    return found


def one_token(word):
    row = TZ.counts(word)
    return row, all(n == 1 for n in row.values())


def report():
    if len(TZ.TOKENIZERS) != 6:
        missing = sorted(TZ.ERRORS)
        raise SystemExit(f"need all 6 tokenizers, missing {missing}: {TZ.ERRORS}")
    rows = []
    flagged = []
    for word, source in words():
        row, single = one_token(word)
        entry = {"word": word, "source": source, "tokens": row, "single": single, "alternative": None}
        if not single:
            for candidate in ALTERNATIVES.get(word, []):
                cand, ok = one_token(candidate)
                if ok:
                    entry["alternative"] = {"word": candidate, "tokens": cand}
                    break
            if entry["alternative"] is None:
                entry["tried"] = {
                    candidate: TZ.counts(candidate) for candidate in ALTERNATIVES.get(word, [])
                }
            flagged.append(entry)
        rows.append(entry)
    articles = article_drop()
    out = {
        "tokenizers": list(TZ.TOKENIZERS),
        "words": rows,
        "flagged": [{"word": e["word"], "source": e["source"], "tokens": e["tokens"], "alternative": e["alternative"]} for e in flagged],
        "articles": articles,
        "adopted": False,
    }
    ev = SPIKE / "evidence"
    ev.mkdir(exist_ok=True)
    (ev / "vocab.json").write_text(json.dumps(out, indent=2) + "\n")
    (ev / "articles.md").write_text(articles["samples"])
    print(f"words {len(rows)}, flagged {len(flagged)}")
    for entry in flagged:
        alt = entry["alternative"]["word"] if entry["alternative"] else "none measured"
        print(f"  {entry['word']}: {entry['tokens']} -> {alt}")
    for screen in articles["screens"]:
        print(f"  {screen['name']}: mean {screen['before_mean']:.1f} -> {screen['after_mean']:.1f} ({screen['saved_mean']:+.1f})")
    return out


def code_only(text):
    kept = []
    for line in text.splitlines():
        stripped = line.strip()
        if not stripped or stripped.startswith("--"):
            continue
        kept.append(line)
    return "\n".join(kept) + "\n"


def strip_articles(text):
    """Drop the/a/an outside strings. Indentation stays. Not a parseable program."""
    lines = []
    for line in text.splitlines():
        indent = re.match(r"[ \t]*", line).group(0)
        rest = line[len(indent):]
        parts = re.split(r'("(?:\\.|[^"\\])*")', rest)
        rebuilt = []
        for i, part in enumerate(parts):
            if i % 2 == 1:
                rebuilt.append(part)
            else:
                rebuilt.append(re.sub(r"\b(?:the|a|an)\b\s*", "", part, flags=re.IGNORECASE))
        lines.append(indent + "".join(rebuilt).rstrip())
    return "\n".join(lines) + "\n"


def article_drop():
    sys.path.insert(0, str(ROOT / "spikes" / "jcp-0001"))
    import logiclang
    import viewlang
    screens = []
    samples = ["# article drop (not adopted)", "", "Articles outside strings are removed. The grammar still requires them, so the stripped screen does not parse.", ""]
    for name in ("join.jb", "search.jb", "detail.jb"):
        src = (ROOT / "spikes/jcp-0001/screens" / name).read_text()
        stripped = strip_articles(src)
        before = TZ.counts(code_only(src))
        after = TZ.counts(code_only(stripped))
        saved = {key: before[key] - after[key] for key in before}
        try:
            logic, view = viewlang.split_screen(stripped)
            logiclang.parse_logic(logic)
            viewlang.parse_view(view)
            parsed = True
            error = None
        except Exception as exc:
            parsed = False
            error = str(exc).splitlines()[0]
        screens.append({
            "name": name,
            "before": before,
            "after": after,
            "saved": saved,
            "before_mean": TZ.mean(before),
            "after_mean": TZ.mean(after),
            "saved_mean": TZ.mean(saved),
            "parses": parsed,
            "error": error,
        })
        if name == "search.jb":
            samples.append("## search.jb")
            samples.append("")
            samples.append("| with articles | without articles |")
            samples.append("|---|---|")
            left = src.splitlines()
            right = stripped.splitlines()
            for i in range(max(len(left), len(right))):
                a = left[i] if i < len(left) else ""
                b = right[i] if i < len(right) else ""
                samples.append(f"| `{a}` | `{b}` |")
            samples.append("")
            samples.append(f"parse: {error}")
            samples.append("")
    return {"screens": screens, "adopted": False, "samples": "\n".join(samples) + "\n"}


if __name__ == "__main__":
    report()
