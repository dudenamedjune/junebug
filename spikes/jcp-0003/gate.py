"""Local gate for JCP-0003. A speed budget that misses is reported; it does not fail this process.

The process fails when a proof breaks: the grammar rejects a golden file, a reference
task fails, two filter implementations disagree, or a measurement command crashes.
"""
import sys
from pathlib import Path

SPIKE = Path(__file__).resolve().parent
sys.path.insert(0, str(SPIKE))
sys.path.insert(0, str(SPIKE / "bench"))

import prove_grammar  # noqa: E402
import harness  # noqa: E402
import vocab  # noqa: E402
import summarize  # noqa: E402
import budgets  # noqa: E402


def main():
    prove_grammar.prove()
    report = harness.dry_run()
    ev = SPIKE / "evidence"
    ev.mkdir(exist_ok=True)
    (ev / "agent.json").write_text(__import__("json").dumps(report, indent=2) + "\n")
    if report["reference_failed"]:
        for row in report["tasks"]:
            if not row["reference_pass"]:
                print(row["id"], row["notes"])
        raise SystemExit(1)
    print(f"agent harness dry-run: {report['reference_passed']} reference tasks passed, agent numbers unmeasured")
    vocab.report()
    summarize.report()
    budgets.run_all()


if __name__ == "__main__":
    main()
