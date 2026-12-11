"""Conformance suite. The runner is jb-conformance."""
import pathlib, subprocess, sys

root = pathlib.Path(__file__).resolve().parent.parent
for name in ("debug", "release"):
    binary = root / "tools/target" / name / "jb-conformance"
    if binary.exists():
        raise SystemExit(subprocess.call([str(binary)]))
raise SystemExit("jb-conformance is not built (cargo build --manifest-path tools/Cargo.toml)")
