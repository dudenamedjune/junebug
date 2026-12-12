//! The conformance suite. Language checks run in this crate. Grammar export,
//! the Lark ambiguity scan, the TS twins, and the study materials stay where they are.
use jb_check::{check, english, parse, print, shadow, total};
use regex::Regex;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Suite {
    pass: usize,
    fail: usize,
}

impl Suite {
    fn case(&mut self, sec: &str, name: &str, ok: bool, detail: &str) {
        let mark = if ok { "PASS" } else { "FAIL" };
        let mut line = format!("{mark}  §{sec:<7} {name}");
        if !ok && !detail.is_empty() {
            line.push_str("  -- ");
            line.push_str(detail);
        }
        println!("{line}");
        if ok {
            self.pass += 1;
        } else {
            self.fail += 1;
        }
    }
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn rel(root: &Path, path: &Path) -> String {
    path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/")
}

fn dumps(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(true) => "true".into(),
        Value::Bool(false) => "false".into(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => serde_json::to_string(s).unwrap(),
        Value::Array(xs) => {
            let inner = xs.iter().map(dumps).collect::<Vec<_>>().join(", ");
            format!("[{inner}]")
        }
        Value::Object(map) => {
            let inner = map
                .iter()
                .map(|(k, v)| format!("{}: {}", serde_json::to_string(k).unwrap(), dumps(v)))
                .collect::<Vec<_>>()
                .join(", ");
            format!("{{{inner}}}")
        }
    }
}

fn write_jsonl(path: &Path, ds: &[Value]) {
    let mut s = String::new();
    for d in ds {
        s.push_str(&dumps(d));
        s.push('\n');
    }
    fs::write(path, s).unwrap();
}

fn py_ok(root: &Path, code: &str) -> bool {
    let out = Command::new("python3").current_dir(root).arg("-c").arg(code).output().unwrap();
    out.status.success() && String::from_utf8_lossy(&out.stdout).contains("ok")
}

fn cmd_ok(root: &Path, program: &str, args: &[&str]) -> bool {
    Command::new(program).current_dir(root).args(args).output().map(|o| o.status.success()).unwrap_or(false)
}

fn blocks(spec: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = spec;
    let open = "```junebug\n";
    while let Some(i) = rest.find(open) {
        let start = i + open.len();
        let Some(j) = rest[start..].find("```") else { break };
        out.push(rest[start..start + j].to_string());
        rest = &rest[start + j + 3..];
    }
    out
}

fn jb_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if !dir.is_dir() {
        return out;
    }
    for ent in fs::read_dir(dir).unwrap() {
        let ent = ent.unwrap();
        if ent.path().extension().and_then(|e| e.to_str()) == Some("jb") {
            out.push(ent.path());
        }
    }
    out.sort();
    out
}

fn worked(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for ent in fs::read_dir(root.join("examples")).unwrap() {
        let ent = ent.unwrap();
        let name = ent.file_name().to_string_lossy().to_string();
        if name.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            out.extend(jb_files(&ent.path()));
        }
    }
    out.sort();
    out
}

fn chars(s: &str) -> Vec<char> {
    s.chars().collect()
}

fn splice(line: &str, col: usize, end_col: usize, text: &str) -> String {
    let cs = chars(line);
    let a = col - 1;
    let b = end_col - 1;
    let mut out: String = cs[..a].iter().collect();
    out.push_str(text);
    out.extend(cs[b..].iter().copied());
    out
}

fn apply_block(src: &str, edits: &[Value]) -> String {
    let mut lines: Vec<String> = src.split('\n').map(|s| s.to_string()).collect();
    let mut edits = edits.to_vec();
    edits.sort_by(|a, b| b["line"].as_u64().unwrap().cmp(&a["line"].as_u64().unwrap()));
    for e in edits {
        let start = e["line"].as_u64().unwrap() as usize - 1;
        let end = e["end_line"].as_u64().unwrap() as usize;
        let repl: Vec<String> = e["text"].as_str().unwrap().split('\n').map(|s| s.to_string()).collect();
        lines.splice(start..end, repl);
    }
    lines.join("\n")
}

fn apply_spans(src: &str, edits: &[Value]) -> String {
    let mut lines: Vec<String> = src.split('\n').map(|s| s.to_string()).collect();
    let mut edits = edits.to_vec();
    edits.sort_by(|a, b| {
        let la = a["line"].as_u64().unwrap();
        let lb = b["line"].as_u64().unwrap();
        let ca = a["col"].as_u64().unwrap();
        let cb = b["col"].as_u64().unwrap();
        (lb, cb).cmp(&(la, ca))
    });
    for e in edits {
        let i = e["line"].as_u64().unwrap() as usize - 1;
        lines[i] = splice(&lines[i], e["col"].as_u64().unwrap() as usize, e["end_col"].as_u64().unwrap() as usize, e["text"].as_str().unwrap());
    }
    lines.join("\n")
}

fn example_jb(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    fn rec(dir: &Path, out: &mut Vec<PathBuf>) {
        for ent in fs::read_dir(dir).unwrap().flatten() {
            let path = ent.path();
            if path.is_dir() {
                rec(&path, out);
            } else if path.extension().and_then(|e| e.to_str()) == Some("jb") {
                out.push(path);
            }
        }
    }
    rec(&root.join("examples"), &mut out);
    out.sort();
    out
}

fn fmt_contract(root: &Path) -> bool {
    for path in example_jb(root) {
        let src = read(&path);
        let rel = rel(root, &path);
        let parsed = parse(&src);
        if rel.contains("reassign") {
            if parsed.is_ok() {
                return false;
            }
            continue;
        }
        let tree = match parsed {
            Ok(t) => t,
            Err(_) => return false,
        };
        if english::is_controlled(&src) {
            if english::canonicalize(&src) != src {
                return false;
            }
            let messy = messy(&src);
            if english::canonicalize(&messy) != src {
                return false;
            }
            let tm = match parse(&messy) {
                Ok(t) => t,
                Err(_) => return false,
            };
            if tree.to_json() != tm.to_json() {
                return false;
            }
            continue;
        }
        let out = print::render(&tree);
        if out != src {
            return false;
        }
        let messy = messy(&src);
        let tm = match parse(&messy) {
            Ok(t) => t,
            Err(_) => return false,
        };
        let fm = print::render(&tm);
        if fm != src || print::render(&parse(&fm).unwrap()) != fm {
            return false;
        }
        if tree.to_json() != tm.to_json() {
            return false;
        }
        let comments = |s: &str| -> Vec<String> {
            s.lines().filter(|l| l.trim().starts_with("--")).map(|l| l.trim().to_string()).collect()
        };
        if comments(&src) != comments(&fm) {
            return false;
        }
    }
    true
}

fn messy(src: &str) -> String {
    let mut out = Vec::new();
    for line in src.split('\n') {
        if line.trim().is_empty() {
            out.push("".into());
            out.push("".into());
            out.push(line.to_string());
        } else if line.contains("--") {
            out.push(line.to_string());
        } else {
            out.push(format!("{line}   "));
        }
    }
    out.join("\n")
}

fn field_ok(d: &Value) -> bool {
    let required = ["code", "severity", "file", "line", "end_line", "message"];
    let allowed = ["code", "rule", "severity", "file", "line", "end_line", "col", "message", "because", "fix"];
    let Some(obj) = d.as_object() else { return false };
    required.iter().all(|k| obj.contains_key(*k))
        && obj.keys().all(|k| allowed.contains(&k.as_str()))
        && !obj.contains_key("view")
        && !obj.contains_key("path")
}

fn main() {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("doctest") {
        let root = root();
        match jb_docs::doctest::run(&root) {
            Ok(report) => {
                print!("{report}");
                if report.fail > 0 {
                    std::process::exit(1);
                }
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }
    let root = root();
    let mut s = Suite { pass: 0, fail: 0 };
    let spec_ok = cmd_ok(&root, "python3", &["tools/build_spec.py", "--check"]);
    s.case("16", "SPEC.md is up to date with grammar, examples and results", spec_ok, "");
    let spec = read(&root.join("SPEC.md"));
    let blocks = blocks(&spec);
    let mut bad = 0usize;
    for b in &blocks {
        if parse(b).is_err() {
            bad += 1;
        }
    }
    let want_fail = blocks.iter().filter(|b| b.starts_with("-- core error") || b.starts_with("-- reassign") || b.starts_with("-- expect:")).count();
    s.case(
        "5.2",
        &format!("all {} `junebug` blocks in SPEC.md parse ({want_fail} negative examples expected to fail)", blocks.len()),
        bad == want_fail,
        "",
    );
    let ebnf = cmd_ok(&root, "python3", &["tools/check_ebnf.py"]);
    s.case("5.2", "EBNF: no undefined/unused nonterminals, SPEC embeds grammar verbatim", ebnf, "");
    let unambig = cmd_ok(&root, "python3", &["tools/parse_examples.py"]);
    s.case("5.2", "every example parses unambiguously", unambig, "");
    s.case(
        "7.2",
        "formatter: examples are canonical, formatting is idempotent, keeps comments, never changes the tree",
        fmt_contract(&root),
        "",
    );

    let rules = check::load_rules(&root.join("june.junebug-profile"));
    let mut neg_diags = Vec::new();
    for path in jb_files(&root.join("conformance/negative")) {
        let src = read(&path);
        let want = src.lines().next().unwrap().split("expect:").nth(1).unwrap().trim();
        let name = path.file_name().unwrap().to_string_lossy();
        match parse(&src) {
            Ok(_) => s.case("4/11.5", &format!("negative {name} fails with {want}"), false, "got parsed"),
            Err(e) => {
                let file = rel(&root, &path);
                let d = e.diagnostic(&file);
                let got = d["code"].as_str().unwrap();
                s.case("4/11.5", &format!("negative {name} fails with {want}"), got == want, &format!("got {got}"));
                neg_diags.push(d);
            }
        }
    }

    let must: Vec<_> = rules.iter().filter(|r| r.severity == "must").map(|r| r.id.clone()).collect();
    let violations = [("june.no-nested-if", "nested-if.jb"), ("june.derive-dont-store", "two-truths.jb")];
    let must_set: std::collections::BTreeSet<_> = must.iter().cloned().collect();
    let viol_set: std::collections::BTreeSet<_> = violations.iter().map(|(id, _)| (*id).to_string()).collect();
    s.case("13.8", "every must-rule in june.junebug-profile has a failing program", must_set == viol_set, "");
    for (rid, fname) in violations {
        let path = root.join("examples/violations").join(fname);
        let src = read(&path);
        let file = rel(&root, &path);
        let ds = check::check(&src, &rules, &file).unwrap();
        let hit: Vec<_> = ds.iter().filter(|d| d["rule"] == rid && d["severity"] == "must").cloned().collect();
        s.case("13.5", &format!("{fname} fails the build with {rid}"), !hit.is_empty(), "");
        write_jsonl(&path.with_extension("diagnostics.jsonl"), &ds);
        if let Some(fix) = hit.first().and_then(|d| d.get("fix")) {
            let fixed = apply_block(&src, fix["edits"].as_array().unwrap());
            fs::write(path.with_extension("fixed.jb"), &fixed).unwrap();
            match check::check(&fixed, &rules, &file) {
                Ok(after) => {
                    let ok = !after.iter().any(|d| d["severity"] == "must");
                    s.case("13.7", &format!("applying the suggested fix to {fname} builds clean"), ok, "");
                    let rendered = print::render(&parse(&fixed).unwrap());
                    s.case("7.2", &format!("fixed {fname} is formatter output"), rendered == fixed, "");
                }
                Err(_) => s.case("13.7", &format!("applying the suggested fix to {fname} builds clean"), false, "parse"),
            }
        }
    }
    for r in &rules {
        if r.severity == "allow" {
            continue;
        }
        match (check::check(&r.bad, &rules, "<src>"), check::check(&r.good, &rules, "<src>")) {
            (Ok(bad), Ok(good)) => {
                s.case("13.2", &format!("{}: bad example triggers it", r.id), bad.iter().any(|d| d["rule"] == r.id), "");
                s.case("13.2", &format!("{}: good example passes every must-rule", r.id), !good.iter().any(|d| d["severity"] == "must"), "");
            }
            _ => s.case("13.2", &format!("{} examples parse", r.id), false, ""),
        }
    }
    for path in jb_files(&root.join("conformance/core")) {
        let src = read(&path);
        let want = src.lines().next().unwrap().split("expect:").nth(1).unwrap().trim();
        let name = path.file_name().unwrap().to_string_lossy();
        let mut got: Vec<_> = check::core_check(&src, &name).unwrap().into_iter().map(|d| d["code"].as_str().unwrap().to_string()).collect();
        got.sort();
        got.dedup();
        if got.is_empty() {
            got.push("clean".into());
        }
        s.case("9.7", &format!("core {name} reports {want}"), got == vec![want.to_string()], &format!("got {got:?}"));
    }
    let ev = root.join("examples/violations/effect-in-lambda.jb");
    let eds = check::core_check(&read(&ev), &rel(&root, &ev)).unwrap();
    s.case("9.7", "effect-in-lambda.jb fails the build with JB2011", eds.len() == 1 && eds[0]["code"] == "JB2011", "");
    write_jsonl(&ev.with_extension("diagnostics.jsonl"), &eds);
    let pure = worked(&root).iter().all(|f| check::core_check(&read(f), &rel(&root, f)).unwrap().is_empty());
    s.case("9.7", "no worked program has an effect in a pure position", pure, "");
    let profile_text = read(&root.join("june.junebug-profile"));
    s.case(
        "9.7",
        "the effect fact is in the closed list and is not a profile rule",
        check::KNOWN_FACTS.contains(&"effectful") && !profile_text.contains("pure-lambdas"),
        "",
    );
    for path in worked(&root) {
        let ds = check::check(&read(&path), &rules, &rel(&root, &path)).unwrap();
        let name = rel(&root, &path).trim_start_matches("examples/").to_string();
        s.case("13.5", &format!("{name} has no must violations"), !ds.iter().any(|d| d["severity"] == "must"), "");
    }
    let unknown = check::parse_query("let:made-up-fact");
    s.case("13.4", "unknown facts are rejected (JB3103)", unknown.is_err() && unknown.unwrap_err().contains("JB3103"), "");

    let mut diags = Vec::new();
    let mut jsonl: Vec<_> = fs::read_dir(root.join("examples/violations")).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().and_then(|x| x.to_str()) == Some("jsonl")).collect();
    jsonl.sort();
    for path in jsonl {
        for line in read(&path).lines() {
            if !line.is_empty() {
                diags.push(serde_json::from_str::<Value>(line).unwrap());
            }
        }
    }
    diags.extend(neg_diags);
    let shape = diags.iter().all(field_ok);
    s.case("11.4", &format!("all {} diagnostics have the fixed field set, and no removed field (view, path, key)", diags.len()), shape, "");
    for name in ["foreign-eq", "foreign-and"] {
        let path = root.join(format!("conformance/negative/{name}.jb"));
        let src = read(&path);
        match parse(&src) {
            Ok(_) => s.case("11.4", &format!("{name}.jb: applying the suggested span edit gives a program that parses"), false, "parsed"),
            Err(e) => {
                let d = e.diagnostic(&name);
                let ed = &d["fix"]["edits"][0];
                let fixed = apply_spans(&src, std::slice::from_ref(ed));
                s.case("11.4", &format!("{name}.jb: applying the suggested span edit gives a program that parses"), parse(&fixed).is_ok(), "");
            }
        }
    }

    let compose_conflict = py_ok(&root, r#"
import pathlib, shutil, tempfile, sys
sys.path.insert(0, "tools")
import compose
root = pathlib.Path(".").resolve()
tmp = pathlib.Path(tempfile.mkdtemp())
for f in ("june.junebug-profile", "sam.junebug-profile"):
    shutil.copy(root / "examples/team" / f, tmp / f)
man = (root / "examples/team/junebug.toml").read_text()
(tmp / "junebug.toml").write_text(man.split("[[profiles.resolve]]")[0])
_, errs = compose.compose(tmp / "junebug.toml")
print("ok" if any(e["code"] == "JB3101" for e in errs) else "bad")
"#);
    s.case("13.6", "conflicting severities without a resolve entry fail with JB3101", compose_conflict, "");
    let compose_lock = py_ok(&root, r#"
import sys
sys.path.insert(0, "tools")
import compose
lock, errs = compose.compose("examples/team/junebug.toml")
nested = [e for e in lock if e["pattern"] == "if >> if"]
print("ok" if (not errs and nested and nested[0]["severity"] == "must" and nested[0]["resolved_by"] == "june") else "bad")
"#);
    s.case("13.6", "a resolve entry settles the conflict and is recorded in the lock", compose_lock, "");

    let mut example_dirs: Vec<_> = fs::read_dir(root.join("examples")).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir() && p.file_name().unwrap().to_string_lossy().chars().next().is_some_and(|c| c.is_ascii_digit())).collect();
    example_dirs.sort();
    for dir in &example_dirs {
        if dir.file_name().unwrap().to_string_lossy().contains("07-tests") {
            continue;
        }
        let out = Command::new("node").current_dir(&root).args(["--no-warnings", &dir.join("main.ts").to_string_lossy()]).output().unwrap();
        let name = dir.file_name().unwrap().to_string_lossy();
        let exp = read(&dir.join("expected.txt"));
        s.case("15", &format!("{name}: TS twin prints expected.txt"), String::from_utf8_lossy(&out.stdout) == exp, "");
    }
    let tap = Command::new("node").current_dir(&root).args(["--no-warnings", "--test", "--test-reporter=tap", "examples/07-tests/stats.ts"]).output().unwrap();
    let tap_out = String::from_utf8_lossy(&tap.stdout);
    s.case("15", "07-tests: TS twin's 3 tests pass", tap.status.success() && tap_out.contains("# pass 3"), "");
    let study = cmd_ok(&root, "python3", &["study/build_materials.py"]);
    s.case("15", "study items parse, are canonical, and their ts twins print the answer keys", study, "");

    let defs_re = Regex::new(r"(?m)^(?:#+ |- )?§(\d+(?:\.\d+)*) ").unwrap();
    let refs_re = Regex::new(r"§(\d+(?:\.\d+)*)").unwrap();
    let defs: std::collections::HashSet<_> = defs_re.captures_iter(&spec).map(|c| c[1].to_string()).collect();
    for doc in ["SPEC.md", "june.junebug-profile", "README.md", "READABILITY-STUDY.md"] {
        let refs: std::collections::HashSet<_> = refs_re.captures_iter(&read(&root.join(doc))).map(|c| c[1].to_string()).collect();
        let missing: Vec<_> = refs.difference(&defs).collect();
        s.case("16", &format!("every § reference in {doc} names a section of SPEC.md"), missing.is_empty(), "");
    }
    let dead = ["agent view", "projection", "views", ".jba", "jbt.json", "round trip"];
    let mut leaks = Vec::new();
    let mut docs: Vec<String> = ["SPEC.md", "june.junebug-profile", "README.md", "READABILITY-STUDY.md", "CONFORMANCE.md"].into_iter().map(|s| s.to_string()).collect();
    for ent in fs::read_dir(root.join("tools")).unwrap() {
        let ent = ent.unwrap();
        let name = ent.file_name().to_string_lossy().to_string();
        if name.ends_with(".py") && name != "conformance.py" {
            docs.push(format!("tools/{name}"));
        }
    }
    for doc in docs {
        let text = read(&root.join(&doc)).to_lowercase();
        for w in dead {
            if text.contains(w) && !(doc == "SPEC.md" && (w == "projection" || w == "views")) {
                leaks.push(format!("{doc}: {w}"));
            }
        }
    }
    s.case("16", "no trace of the cut views, agent syntax, tree storage or round-trip contract in docs or tools", leaks.is_empty(), &leaks.join(", "));
    let junk = walk_junk(&root);
    s.case("16", "no .jba or .jbt.json files remain", junk.is_empty(), &junk.join(", "));
    s.case(
        "13.6",
        "the team example's copy of june's profile is the real one",
        read(&root.join("examples/team/june.junebug-profile")) == read(&root.join("june.junebug-profile")),
        "",
    );

    for name in ["let-in-loop", "let-in-if", "param", "for-var", "lambda-param", "match-binder", "same-block"] {
        let file = format!("conformance/shadow/{name}.jb");
        let src = read(&root.join(&file));
        let ds = shadow::check(&src, &file).unwrap();
        let codes: Vec<_> = ds.iter().map(|d| d["code"].as_str().unwrap()).collect();
        s.case("9.2", &format!("shadow/{name}.jb fails with JB2012"), codes == ["JB2012"], "");
        if let Some(d) = ds.first() {
            let fixed = apply_spans(&src, d["fix"]["edits"].as_array().unwrap());
            let after = shadow::check(&fixed, &file);
            let parsed = parse(&fixed).is_ok();
            let clean = after.as_ref().map(|v| v.is_empty()).unwrap_or(false);
            s.case("9.2", &format!("shadow/{name}.jb: the rename fix applies and leaves no JB2012"), parsed && clean, "");
        }
        let fx = root.join(format!("conformance/shadow/{name}.fixed.jb"));
        if fx.exists() {
            let clean = shadow::check(&read(&fx), &rel(&root, &fx)).unwrap().is_empty();
            s.case("9.2", &format!("shadow/{name}.fixed.jb builds clean"), clean, "");
        }
    }
    let sibling = root.join("conformance/shadow/sibling-ok.jb");
    s.case("9.2", "shadow/sibling-ok.jb: sibling scopes may reuse a name", shadow::check(&read(&sibling), "conformance/shadow/sibling-ok.jb").unwrap().is_empty(), "");
    let sv = root.join("examples/violations/shadowing.jb");
    let sds = shadow::check(&read(&sv), &rel(&root, &sv)).unwrap();
    s.case("9.2", "examples/violations/shadowing.jb fails the build with JB2012", sds.len() == 1 && sds[0]["code"] == "JB2012", "");
    write_jsonl(&sv.with_extension("diagnostics.jsonl"), &sds);
    let sfixed = root.join("examples/violations/shadowing.fixed.jb");
    s.case("9.2", "examples/violations/shadowing.fixed.jb (reduce rewrite) builds clean", shadow::check(&read(&sfixed), &rel(&root, &sfixed)).unwrap().is_empty(), "");
    let mut clean_files = worked(&root);
    for ent in fs::read_dir(root.join("study/items")).unwrap() {
        let ent = ent.unwrap();
        if ent.path().is_dir() {
            clean_files.extend(jb_files(&ent.path()));
        }
    }
    clean_files.retain(|p| !p.to_string_lossy().contains("s3-shadow"));
    let shadowed: Vec<_> = clean_files.iter().filter(|p| !shadow::check(&read(p), &rel(&root, p)).unwrap().is_empty()).cloned().collect();
    s.case("9.2", &format!("no worked program or study item has a JB2012 finding ({} files, s3 excluded)", clean_files.len()), shadowed.is_empty(), "");
    let prof = read(&root.join("june.junebug-profile"));
    let mut parts = prof.splitn(2, "[[native]]");
    let before = parts.next().unwrap_or("");
    let native = parts.next().unwrap_or("");
    s.case("13.8", "june.no-outer-mutation is a [[native]] belief, not a rule", !before.contains("no-outer-mutation") && native.contains("no-outer-mutation"), "");

    match total::suite(&root) {
        Ok(rows) => {
            for row in rows {
                s.case(row.section, &row.name, row.ok, &row.detail);
            }
        }
        Err(e) => s.case("8.1", "operator suite", false, &e),
    }

    println!("\n{} passed, {} failed", s.pass, s.fail);
    if s.fail > 0 {
        std::process::exit(1);
    }
}

fn walk_junk(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    fn rec(dir: &Path, root: &Path, out: &mut Vec<String>) {
        let Ok(rd) = fs::read_dir(dir) else { return };
        for ent in rd.flatten() {
            let path = ent.path();
            if path.components().any(|c| c.as_os_str() == ".venv") {
                continue;
            }
            if path.is_dir() {
                rec(&path, root, out);
            } else {
                let name = path.file_name().unwrap().to_string_lossy();
                if name.ends_with(".jba") || name.ends_with(".jbt.json") {
                    out.push(rel(root, &path));
                }
            }
        }
    }
    rec(root, root, &mut out);
    out
}
