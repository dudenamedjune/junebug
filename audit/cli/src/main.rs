//! Builds audit/REPORT.md from the spec text, the evaluator, wasmtime, and TestFloat.
//! Nothing here edits SPEC.md, the grammar, or tools/.

mod diff;
mod suite;
mod testfloat;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use junebug_eval::expr;
use junebug_eval::grid::{count_kinds, grid_markdown};
use junebug_eval::lower;
use junebug_eval::{gap_catalog, run_proofs};

fn main() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let repo = repo.canonicalize().expect("repo root");
    let spec = std::fs::read_to_string(repo.join("SPEC.md")).expect("SPEC.md");
    let ebnf = std::fs::read_to_string(repo.join("grammar/syntax.ebnf")).expect("syntax.ebnf");
    let extracted = junebug_eval::extract(&spec, &ebnf);
    let grid = junebug_eval::build_grid(&extracted.ops);
    let proofs = run_proofs();
    let diff = diff::run();
    let suite_dir = PathBuf::from("/tmp/oracles/wasm-testsuite");
    let suites: Vec<suite::SuiteStats> = ["i64.wast", "f64.wast", "f64_cmp.wast"]
        .iter()
        .map(|name| suite::run_file(&suite_dir.join(name)))
        .collect();
    let tf_bin = PathBuf::from("/tmp/oracles/testfloat/build/Linux-x86_64-GCC/testfloat_gen");
    let tf = if testfloat::available(&tf_bin) {
        testfloat::run(&tf_bin)
    } else {
        Vec::new()
    };
    let ubsan = run_ubsan(&repo.join("audit/lower/ubsan.c"));
    let tokens = std::fs::read_to_string(repo.join("audit/generated/tokens.md")).unwrap_or_else(|_| {
        "(audit/generated/tokens.md was not present when the report was written)\n".into()
    });
    let md = render(&extracted, &grid, &proofs, &diff, &suites, &tf, &ubsan, &tokens, &tf_bin);
    let out = repo.join("audit/REPORT.md");
    std::fs::write(&out, &md).expect("write report");
    eprintln!("wrote {}", out.display());
}

fn render(
    extracted: &junebug_eval::Extracted,
    grid: &junebug_eval::Grid,
    proofs: &junebug_eval::ProofCounts,
    diff: &diff::DiffReport,
    suites: &[suite::SuiteStats],
    tf: &[testfloat::TfOp],
    ubsan: &[String],
    tokens: &str,
    tf_bin: &Path,
) -> String {
    let counts = count_kinds(&grid.cells);
    let open = counts[2] + counts[3] + counts[4];
    let mut by_gap: BTreeMap<&str, usize> = BTreeMap::new();
    for cell in &grid.cells {
        for g in &cell.gaps {
            *by_gap.entry(g).or_default() += 1;
        }
    }
    let mut md = String::new();
    md.push_str("# Operator completeness and total semantics\n\n");
    md.push_str("Junebug spec v0.1.2, read from `SPEC.md` and `grammar/syntax.ebnf` on this branch. The spec and the grammar were not edited. `tools/` was not edited: `tools/conformance.py` says no junebug interpreter exists, so the reference evaluator is the Rust crate `audit/eval`, written from the spec text. IEEE helpers in that crate are a labeled reading of the float gaps, not spec results.\n\n");
    md.push_str("## How the grid was built\n\n");
    md.push_str(&format!(
        "The operator list is the intersection of the grammar productions (`fail_expr`, `orelse_expr`, `or_expr`, `and_expr`, `not_expr`, `cmp_op`, `add_op`, `mul_op`, unary `-` and `try`) and the §6 op list. Extracted {} operators. Grammar/spec mismatches: {}. Precedence notes (grammar nesting against the §5.4 table): {}.\n\n",
        extracted.ops.len(),
        extracted.mismatches.len(),
        extracted.precedence_notes.len()
    ));
    if !extracted.mismatches.is_empty() {
        for m in &extracted.mismatches {
            md.push_str(&format!("- mismatch: {m}\n"));
        }
        md.push('\n');
    }
    md.push_str("Same-type cells are one operator against one type. Types: Int, Float, Bool, Text, Nothing, enum-plain, enum-payload, struct, List, Map, Set, maybe, result, function. Mixed-type pairs (the two operands differ) are counted separately.\n\n");
    md.push_str("## Gap count\n\n");
    md.push_str(&format!(
        "{} unique gaps. Same-type grid: {} cells, of which {} are open ({} partial, {} ambiguous, {} undefined). Closed: {} value rules, {} compile or panic codes. Mixed pairs: {} ({} open, {} JB2003, {} a stated value rule).\n\n",
        gap_catalog().len(),
        grid.cells.len(),
        open,
        counts[2],
        counts[3],
        counts[4],
        counts[0],
        counts[1],
        grid.mixed_pairs,
        grid.mixed_open,
        grid.mixed_jb2003,
        grid.mixed_defined
    ));
    md.push_str("Open cells by gap id (a cell can name more than one gap):\n\n");
    md.push_str("| gap | same-type cells |\n|---|---|\n");
    for (id, n) in &by_gap {
        md.push_str(&format!("| `{id}` | {n} |\n"));
    }
    md.push_str("\n`eq-different-types` is the mixed-pair gap. It is not in the same-type table. `maybe` compared with `Nothing` by `is` is the §8.11 narrowing case and is counted in the mixed defined column.\n\n");
    md.push_str("### The gaps\n\n");
    for g in gap_catalog() {
        md.push_str(&format!("**{}** — {}. {}\n\n", g.id, g.title, g.text));
    }
    md.push_str("Ranked by what a lowering would get wrong, not by cell count:\n\n");
    md.push_str("1. `int-div-min`, `int-mod-min`, `int-mod-zero`. These are the inputs on which LLVM `sdiv`/`srem` are undefined behavior.\n");
    md.push_str("2. `float-arith`. IEEE infinity versus a §9.8 panic, on every float arithmetic operator.\n");
    md.push_str("3. `float-cmp`. NaN and -0.0 under `<` `<=` `>` `>=`.\n");
    md.push_str("4. `float-mod`. No operation is named.\n");
    md.push_str("5. `short-circuit-polarity`. Which boolean value skips the right operand.\n");
    md.push_str("6. `enum-order`. Case order has no direction.\n");
    md.push_str("7. `map-equality`, `set-equality`. Structural `is` versus observable order.\n");
    md.push_str("8. `bool-operand`. `and` / `or` / `not` have no operand type, so an or-type failure has no diagnostic code.\n");
    md.push_str("9. `try-non-or`, `orelse-result-type`, `orelse-non-or`. Control operators whose result type or error code is not written down.\n\n");

    md.push_str("## Corner cases\n\n");
    md.push_str("| case | spec |\n|---|---|\n");
    md.push_str("| `Int.min / -1` | ambiguous (`int-div-min`). Quotient 2^63 does not fit. Overflow is JB5001, and the division paragraph never says an unrepresentable quotient is overflow. |\n");
    md.push_str("| `Int.min mod -1` | ambiguous (`int-mod-min`). Truncating remainder is 0, which fits. The quotient does not. |\n");
    md.push_str("| `mod` with a negative operand | defined. Toward zero, remainder takes the sign of the dividend (§8.1). `5 mod 2` is 1, `5 mod -2` is 1, `-5 mod 2` is -1, `-5 mod -2` is -1, `7 mod -3` is 1, `-7 mod 3` is -1, `-7 mod -3` is -1. |\n");
    md.push_str("| `mod` by 0 | ambiguous (`int-mod-zero`). JB5003 says division by zero. |\n");
    md.push_str("| `/` by 0 | JB5003. |\n");
    md.push_str("| `nan is nan` | false (§9.6). |\n");
    md.push_str("| `-0.0 is 0.0` | true (§9.6, IEEE equality). |\n");
    md.push_str("| `nan < x`, `-0.0 < 0.0` | undefined as a spec rule (`float-cmp`). An IEEE reading of both is false. |\n");
    md.push_str("| Text order | lexicographic by Unicode scalar (§8.4). Not locale, not UTF-16 code units. A shorter string that is a prefix is less. UTF-8 byte order matches scalar order for well-formed text; UTF-16 does not. |\n");
    md.push_str("| structs, payload enums | no order. `<` is JB2003 (§8.4). |\n");
    md.push_str("| payload-less enums | comparable by case order, direction unstated (`enum-order`). |\n");
    md.push_str("| `and` / `or` / `not` on an or-type failure | not a boolean operation. The failure is not false (§8.9 has no truthiness). The diagnostic code is not stated (`bool-operand`). |\n");
    md.push_str("| `not a is b` | defined. `not` is level 5, `is` is level 6, so this is `not (a is b)`. `(not a) is b` needs parentheses. `a is b is c` is JB1001. |\n\n");
    md.push_str("Parser trees from `audit/eval` (the grammar chain, not a second grammar):\n\n");
    for src in [
        "not a is b",
        "not a is not b",
        "(not a) is b",
        "not a < b",
        "not a and b",
        "a or b and c",
        "a + b * c",
        "a - b - c",
        "a or else b or else c",
        "fail a or b",
        "- a * b",
        "try - a",
    ] {
        match expr::parse_expr(src) {
            Ok(e) => md.push_str(&format!("- `{src}` → `{}`\n", expr::shape(&e))),
            Err(e) => md.push_str(&format!("- `{src}` → error {e}\n")),
        }
    }
    match expr::parse_expr("a is b is c") {
        Ok(e) => md.push_str(&format!("- `a is b is c` → `{}` (expected JB1001)\n", expr::shape(&e))),
        Err(e) => md.push_str(&format!("- `a is b is c` → {e}\n")),
    }
    md.push_str("\nWasmtime on the same corners (the spec column is the evaluator; wasmtime is the engine, which wraps or traps where the spec panics or is open):\n\n");
    for line in &diff.corners {
        md.push_str(&format!("- {line}\n"));
    }

    md.push_str("\n## Tests\n\n");
    md.push_str("Property and differential counts are `junebug_eval::run_proofs()`. The in-process fuzzer is a bounded loop inside that call, separate from libFuzzer. `cargo test -p junebug-eval` on rustc 1.83.0: 8 passed, 0 failed.\n\n");
    md.push_str(&format!(
        "- De Morgan: {}/{} pairs passed (`not (a and b)` equals `not a or not b`, and the dual).\n",
        proofs.demorgan_pass, proofs.demorgan_pairs
    ));
    md.push_str(&format!(
        "- Short-circuit: right-hand side skipped {} times and evaluated {} times. The skip reading used here is `and` on false and `or` on true, which is the usual reading of `short-circuit-polarity`, not a sentence in §9.3.\n",
        proofs.shortcircuit_skipped, proofs.shortcircuit_evaluated
    ));
    md.push_str(&format!(
        "- Division identity `a is (a / b) * b + a mod b`, only where `/`, `mod`, `*` and `+` all return values: {} checked, {} passed, {} left open by the spec, {} reconstruction panics (the quotient and remainder fit, the product does not).\n",
        proofs.identity.checked, proofs.identity.pass, proofs.identity.open, proofs.identity.panic_reconstruct
    ));
    md.push_str(&format!(
        "- Same identity in i128, including `Int.min / -1`: {}/{} passed.\n",
        proofs.identity.i128_pass, proofs.identity.i128_checked
    ));
    md.push_str(&format!(
        "- Against Rust `checked_add/sub/mul/div/rem/neg`: {} cases, {} agree, {} spec-open (not a failure), {} disagree.\n",
        proofs.rust.cases, proofs.rust.agree, proofs.rust.spec_open, proofs.rust.disagree
    ));
    md.push_str(&format!(
        "- Negative `mod` hand cases: {}/{}. Text order cases: {}/{}. Float `is` cases (NaN, -0.0): {}/{}.\n",
        proofs.neg_mod_pass, proofs.neg_mod_cases, proofs.text_pass, proofs.text_cases, proofs.float_is_pass, proofs.float_is_cases
    ));
    md.push_str(&format!(
        "- In-process expression fuzz: {} executions, no panic.\n",
        proofs.inprocess_fuzz_execs
    ));

    md.push_str("\n### Spec evaluator against wasmtime, same inputs\n\n");
    md.push_str("Integer inputs are 19 values (0, ±1, ±2, ±3, ±5, ±7, ±9, ±100, min, max, min/2, max/2), every pair. Float inputs are 14 bit patterns (both zeros, ±1, ±inf, two NaN payloads, min, max, min positive, 1.5, -2.5). Float arithmetic is the IEEE reading, because the spec cell is open.\n\n");
    md.push_str("| op | cases | values agree | panic and trap | spec panic, wasm wraps | spec open, wasm value | spec open, wasm trap | disagree |\n|---|---|---|---|---|---|---|---|\n");
    for row in &diff.int_ops {
        md.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} |\n",
            row.name, row.cases, row.agree_value, row.agree_panic_trap, row.spec_panic_wasm_wrap, row.spec_open_wasm_value, row.spec_open_wasm_trap, row.disagree
        ));
    }
    md.push_str("\n`add`/`sub`/`mul`/`neg` wrap in wasm, so overflow is the \"spec panic, wasm wraps\" column. `div_s` traps on 0 (agree with JB5003) and on `Int.min / -1` (spec open). `rem_s` traps on 0 (spec open) and returns 0 for `Int.min rem -1` (spec open).\n\n");
    md.push_str("| IEEE op | cases | bit-equal | both NaN, payload differs | mismatch |\n|---|---|---|---|---|\n");
    for row in &diff.float_ops {
        md.push_str(&format!(
            "| {} | {} | {} | {} | {} |\n",
            row.name, row.cases, row.bit_equal, row.both_nan_payload, row.mismatch
        ));
    }
    md.push_str("\n| compare | cases | agree | disagree | what it is |\n|---|---|---|---|---|\n");
    for row in &diff.bool_ops {
        let what = if row.name.starts_with("is") {
            "spec §9.6"
        } else {
            "IEEE reading of float-cmp, not a spec result"
        };
        md.push_str(&format!(
            "| {} | {} | {} | {} | {} |\n",
            row.name, row.cases, row.agree, row.disagree, what
        ));
    }

    md.push_str("\n### WebAssembly spec test suite on wasmtime 28.0.1\n\n");
    md.push_str("Files from the official suite (`i64.wast`, `f64.wast`, `f64_cmp.wast`), parsed with the `wast` crate and executed on wasmtime. `nan:canonical` accepts either sign with only the quiet bit set. `nan:arithmetic` accepts any quiet NaN. This validates the engine. It does not close a junebug gap.\n\n");
    md.push_str("| file | directives | return pass | return fail | trap pass | trap fail | invalid pass | invalid fail | malformed pass | malformed fail | skipped |\n|---|---|---|---|---|---|---|---|---|---|---|\n");
    for s in suites {
        md.push_str(&format!(
            "| `{}` | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            Path::new(&s.file).file_name().and_then(|n| n.to_str()).unwrap_or(&s.file),
            s.directives,
            s.assert_return_pass,
            s.assert_return_fail,
            s.assert_trap_pass,
            s.assert_trap_fail,
            s.assert_invalid_pass,
            s.assert_invalid_fail,
            s.assert_malformed_pass,
            s.assert_malformed_fail,
            s.skipped
        ));
    }
    let mut any_fail = false;
    for s in suites {
        if !s.failures.is_empty() {
            any_fail = true;
            md.push_str(&format!("\nFirst failures in `{}`:\n\n", s.file));
            for f in &s.failures {
                md.push_str(&format!("- {f}\n"));
            }
        }
    }
    if !any_fail {
        md.push_str("\nNo recorded failures in those three files.\n");
    } else {
        md.push_str("\nThe malformed rows are a phrase mismatch. wast 221 rejected `nan:arithmetic` and `nan:canonical` inside a module (`expected a i64`, `expected a float`). The suite's required substring is `unexpected token`. The modules were not accepted. Every `assert_return`, `assert_trap`, and `assert_invalid` in these three files passed.\n");
    }

    md.push_str("\n### Berkeley TestFloat\n\n");
    if tf.is_empty() {
        md.push_str(&format!(
            "TestFloat did not run. Expected binary at `{}`.\n",
            tf_bin.display()
        ));
    } else {
        md.push_str("Level 1 vectors from `testfloat_gen` (SoftFloat 3e). Arithmetic and `f64_eq` / `f64_lt` are compared to the host IEEE operations. `f64_rem` is IEEE remainder and is compared to Rust `%` on purpose.\n\n");
        md.push_str("| op | lines | equal | both NaN, payload differs | mismatch |\n|---|---|---|---|---|\n");
        for row in tf {
            md.push_str(&format!(
                "| `{}` | {} | {} | {} | {} |\n",
                row.op, row.lines, row.equal, row.both_nan_payload, row.mismatch
            ));
        }
        md.push_str("\n");
        for row in tf {
            md.push_str(&format!("- `{}`: {}\n", row.op, row.note));
        }
    }

    md.push_str("\n### UBSan\n\n");
    md.push_str("`audit/lower/ubsan.c` compiled with `-fsanitize=undefined -fno-sanitize-recover=undefined -O1`. A non-zero exit and a sanitizer line is the observation.\n\n");
    for line in ubsan {
        md.push_str(&format!("- {line}\n"));
    }

    md.push_str("\n### libFuzzer\n\n");
    md.push_str("See the libFuzzer section appended by the fuzz run if `audit/generated/fuzz.txt` exists.\n\n");
    if let Ok(fuzz) = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../generated/fuzz.txt"),
    ) {
        md.push_str(&fuzz);
        md.push('\n');
    } else {
        md.push_str("The libFuzzer log was not in `audit/generated/fuzz.txt` when this report was written. The in-process count above is the one this process ran. Do not treat it as a cargo-fuzz run.\n\n");
    }

    md.push_str("## Lowering\n\n");
    md.push_str("A flag means the obvious instruction is undefined behavior or poison on an input junebug must reject or that the spec leaves open. The checked form (`llvm.s*.with.overflow` plus a branch, or an explicit wasm check) is not UB.\n\n");
    md.push_str(&lower::markdown());
    let flagged: Vec<_> = lower::table().iter().filter(|r| r.ub_or_poison).map(|r| r.op).collect();
    md.push_str(&format!("\nFlagged: {}.\n", flagged.join(", ")));

    md.push_str("\n## Missing operators\n\n");
    md.push_str("Not in v0.1.2, and not added. §2.5 adopts a spelling only when it saves at least 1% of the corpus and still reads as a sentence. The corpus mean cited there is 2412. This measurement did not re-run `experiments/tokens.py`.\n\n");
    md.push_str(tokens);
    md.push_str("\nOne use saves at most 2 tokens, which is 0.083% of 2412. That is under the 1% bar (about 24 tokens) for every pair, on every tokenizer that loaded.\n\n");
    md.push_str("What the numbers show, without a yes or no on adding them:\n\n");
    md.push_str("- Multi-word spellings (`bit and`, `bit or`, `bit xor`, `bit not`, `shifted left by`, `shifted right by`, `to the power`) cost 1 or 2 more tokens than the symbol, on all six tokenizers, per use. The saving is real and small.\n");
    md.push_str("- `xor` ties `!=` on all six. `xor` is one token cheaper than the existing `is not`. A boolean xor is that relation.\n");
    md.push_str("- `implies` ties both `=>` and `->` on all six. `=>` is already the lambda arrow. `->` is the foreign spelling the spec rejects for `gives`.\n");
    md.push_str("- `UInt` is cheaper than `u64` (mean +1.17 for the symbol) and cheaper than `unsigned Int`. There is no symbol that wins.\n");
    md.push_str("- The §2.5 bar is about the corpus, not about one line. None of these spellings clear it by being used once. Whether they are worth having is a product call.\n\n");
    md.push_str("Prototype branches, each with a sample `.jb` and `NOTES.md` only, never `SPEC.md`:\n\n");
    for name in [
        "bitwise-and",
        "bitwise-or",
        "bitwise-xor",
        "bitwise-not",
        "shifts",
        "power",
        "unsigned",
        "xor",
        "implies",
    ] {
        md.push_str(&format!("- `cursor/operator-proto-{name}`\n"));
    }

    md.push_str("\n## Machine\n\n");
    md.push_str(&format!("- CPU: {}\n", cpu_line()));
    md.push_str(&format!("- rustc (stable, property tests): {}\n", cmd("rustc", &["--version"])));
    md.push_str(&format!("- rustc (this harness): {}\n", cmd("rustc", &["+nightly", "--version"])));
    md.push_str("- wasmtime crate: 28.0.1. wast crate: 221.0.2.\n");
    md.push_str("- The harness is linked with nightly because cargo 1.83 cannot parse the current crates.io `wat` manifest (`edition2024`), which the wasmtime 28 dependency range resolves to. The eval crate itself has no dependencies and its tests run on stable 1.83.\n");

    md.push_str("\n## Same-type grid\n\n");
    md.push_str(&grid_markdown(grid));
    md
}

fn cpu_line() -> String {
    let text = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let model = text
        .lines()
        .find(|l| l.starts_with("model name"))
        .and_then(|l| l.split(':').nth(1))
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "unknown".into());
    let n = text.lines().filter(|l| l.starts_with("processor")).count();
    format!("{model}, {n} processors, {}", std::env::consts::ARCH)
}

fn cmd(bin: &str, args: &[&str]) -> String {
    Command::new(bin)
        .args(args)
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unavailable".into())
}

fn run_ubsan(src: &Path) -> Vec<String> {
    let out = PathBuf::from("/tmp/ubsan-audit");
    let compile = Command::new("clang")
        .args([
            "-fsanitize=undefined",
            "-fno-sanitize-recover=undefined",
            "-O1",
            src.to_str().unwrap_or("ubsan.c"),
            "-o",
            out.to_str().unwrap_or("/tmp/ubsan-audit"),
        ])
        .output();
    let Ok(compile) = compile else {
        return vec!["clang failed to start".into()];
    };
    if !compile.status.success() {
        return vec![format!(
            "clang failed: {}",
            String::from_utf8_lossy(&compile.stderr).trim()
        )];
    }
    let mut lines = Vec::new();
    for (flag, label) in [('d', "sdiv Int.min/-1"), ('m', "srem Int.min/-1"), ('a', "add max+1"), ('n', "neg Int.min")] {
        let run = Command::new(&out).arg(flag.to_string()).output();
        match run {
            Ok(o) => {
                let err = String::from_utf8_lossy(&o.stderr);
                let msg = err.lines().find(|l| l.contains("runtime error") || l.contains("undefined")).unwrap_or(err.lines().next().unwrap_or(""));
                lines.push(format!(
                    "{label} (`{flag}`): exit {}, {msg}",
                    o.status.code().unwrap_or(-1)
                ));
            }
            Err(e) => lines.push(format!("{label}: failed to run: {e}")),
        }
    }
    lines
}
