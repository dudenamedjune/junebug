"""Parse junebug and type-check JSX twins. Generated text is scored only after this passes."""
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path("/agent/repos/junebug")
sys.path.insert(0, str(ROOT / "spikes" / "jcp-0001"))
sys.path.insert(0, str(ROOT / "spikes" / "jcp-0003"))

import logiclang  # noqa: E402
import viewlang  # noqa: E402

WEB = ROOT / "spikes/jcp-0001/web"
CHECK_DIR = WEB / "pred-check"


def parses_junebug(src):
    try:
        logic, view = viewlang.split_screen(src)
        logiclang.PARSER.parse(logiclang.lex_logic(logic))
        viewlang.PARSER.parse(viewlang.lex_view(view))
    except Exception as exc:
        return False, str(exc).splitlines()[0][:300]
    return True, ""


def typecheck_tsx(src):
    CHECK_DIR.mkdir(exist_ok=True)
    path = CHECK_DIR / "Program.tsx"
    path.write_text(src)
    proc = subprocess.run(
        [
            "npx", "--no-install", "tsc", "--noEmit", "--jsx", "react-jsx", "--strict",
            "--esModuleInterop", "--moduleResolution", "bundler", "--target", "es2022",
            "--module", "esnext", str(path),
        ],
        cwd=WEB,
        capture_output=True,
        text=True,
    )
    err = (proc.stdout + proc.stderr).strip()
    return proc.returncode == 0, err[:500]


def unwrap(text):
    body = text.strip()
    if body.startswith("```"):
        lines = body.splitlines()
        lines = lines[1:]
        if lines and lines[-1].strip().startswith("```"):
            lines = lines[:-1]
        body = "\n".join(lines).strip()
    return body + ("\n" if body else "")
