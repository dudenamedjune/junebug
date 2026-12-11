//! Token counts for the screen comparison. Same six tokenizers as experiments/tokens.py.
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::exit;

use tiktoken_rs::CoreBPE;
use tokenizers::Tokenizer;

struct Enc {
    tik: Option<CoreBPE>,
    hf: Option<Tokenizer>,
}

impl Enc {
    fn n(&self, text: &str) -> usize {
        if let Some(t) = &self.tik {
            // tiktoken encode() with an empty special-token allow-list. These sources
            // contain none, so ordinary encoding is the same byte sequence.
            t.encode_ordinary(text).len()
        } else {
            self.hf.as_ref().unwrap().encode(text, false).unwrap().len()
        }
    }
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn hf(path: &str) -> Tokenizer {
    Tokenizer::from_file(path).unwrap_or_else(|e| panic!("tokenizer {path}: {e}"))
}

fn tokenizers() -> Vec<(&'static str, Enc)> {
    let home = env::var("HF_HOME").unwrap_or_else(|_| format!("{}/.cache/huggingface", env::var("HOME").unwrap_or_else(|_| "/home/ubuntu".into())));
    let snap = |model: &str, hash: &str| {
        format!("{home}/hub/models--{model}/snapshots/{hash}/tokenizer.json")
    };
    vec![
        ("cl100k_base", Enc { tik: Some(tiktoken_rs::cl100k_base().unwrap()), hf: None }),
        ("o200k_base", Enc { tik: Some(tiktoken_rs::o200k_base().unwrap()), hf: None }),
        ("qwen2.5-coder", Enc { tik: None, hf: Some(hf(&snap("Qwen--Qwen2.5-Coder-7B-Instruct", "c03e6d358207e414f1eca0bb1891e29f1db0e242"))) }),
        ("deepseek-v3", Enc { tik: None, hf: Some(hf(&snap("deepseek-ai--DeepSeek-V3", "e815299b0bcbac849fa540c768ef21845365c9eb"))) }),
        ("mistral-nemo", Enc { tik: None, hf: Some(hf(&snap("mistralai--Mistral-Nemo-Instruct-2407", "04d8a90549d23fc6bd7f642064003592df51e9b3"))) }),
        ("llama-3", Enc { tik: None, hf: Some(hf(&snap("NousResearch--Meta-Llama-3-8B", "315b20096dc791d381d514deb5f8bd9c8d6d3061"))) }),
    ]
}

fn strip(text: &str, marker: &str) -> String {
    let kept: Vec<&str> = text
        .split('\n')
        .filter(|line| {
            let t = line.trim();
            !t.is_empty() && !t.starts_with(marker)
        })
        .collect();
    // python splitlines() drops a trailing empty line; split('\n') on a
    // trailing-newline file yields one extra empty entry, which the filter drops.
    let mut out = kept.join("\n");
    out.push('\n');
    out
}

fn read_group(files: &[PathBuf]) -> Vec<String> {
    files
        .iter()
        .map(|p| {
            let marker = if p.extension().and_then(|e| e.to_str()) == Some("jb") { "--" } else { "//" };
            strip(&fs::read_to_string(p).unwrap(), marker)
        })
        .collect()
}

fn read_one(file: &Path) -> Vec<String> {
    read_group(&[file.to_path_buf()])
}

type Counts = BTreeMap<String, Vec<i64>>;

fn count(toks: &[(&str, Enc)], texts: &[String]) -> Vec<i64> {
    toks.iter().map(|(_, e)| texts.iter().map(|s| e.n(s) as i64).sum()).collect()
}

fn mean(row: &[i64]) -> f64 {
    row.iter().sum::<i64>() as f64 / row.len() as f64
}

/// Python `format(x, '.0f')`: half goes to even.
fn py0(x: f64) -> i64 {
    let neg = x.is_sign_negative();
    let x = x.abs();
    let floor = x.floor();
    let frac = x - floor;
    let up = if (frac - 0.5).abs() < 1e-9 {
        (floor as i64) % 2 != 0
    } else {
        frac > 0.5
    };
    let n = if up { floor + 1.0 } else { floor } as i64;
    if neg { -n } else { n }
}

fn vs_label(row: &[i64], base: &[i64]) -> String {
    let pct = 100.0 * (mean(row) / mean(base) - 1.0);
    let n = py0(pct);
    if n == 0 {
        "0".into()
    } else {
        format!("{n:+}%")
    }
}

fn table(cols: &[&str], rows: &[(String, Vec<i64>)], chars: &BTreeMap<String, usize>, baseline: &dyn Fn(&str) -> String, column: &str) -> Vec<String> {
    let mut lines = vec![
        format!("| form | {} | mean | {column} | chars |", cols.join(" | ")),
        format!("|---|{}", "---|".repeat(cols.len() + 3)),
    ];
    let map: BTreeMap<_, _> = rows.iter().cloned().collect();
    for (name, row) in rows {
        let base_name = baseline(name);
        let base = &map[&base_name];
        let cells = row.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(" | ");
        lines.push(format!(
            "| {name} | {cells} | {} | {} | {} |",
            py0(mean(row)),
            vs_label(row, base),
            chars[name]
        ));
    }
    lines
}

fn old_view_logic(text: &str) -> (String, String) {
    let mut view = String::new();
    let mut logic = String::new();
    let mut in_view = false;
    for line in text.split_inclusive('\n') {
        let stripped = line.trim();
        if stripped.starts_with("to ") && stripped.contains(" gives ") {
            let gives = stripped.split(" gives ").nth(1).unwrap_or("");
            in_view = gives.starts_with("Node") || gives.starts_with("Row");
        }
        if in_view {
            view.push_str(line);
        } else {
            logic.push_str(line);
        }
    }
    (view, logic)
}

fn report(toks: &[(&str, Enc)]) -> String {
    let root = root();
    let tokens = root.join("spikes/jcp-0001/tokens");
    let screens = root.join("spikes/jcp-0001/screens");
    let twins = root.join("spikes/jcp-0001/web/twins");
    let fair = tokens.join("fair");
    let cols: Vec<&str> = toks.iter().map(|(n, _)| *n).collect();

    let groups: Vec<(&str, Vec<PathBuf>)> = vec![
        ("junebug, node tree", vec!["node-join.jb", "node-search.jb", "node-detail.jb"].into_iter().map(|n| tokens.join(n)).collect()),
        ("junebug, phrases", vec!["phrase-join.jb", "phrase-search.jb", "phrase-detail.jb"].into_iter().map(|n| tokens.join(n)).collect()),
        ("junebug, JCP-0002", vec!["join.jb", "search.jb", "detail.jb"].into_iter().map(|n| screens.join(n)).collect()),
        ("JSX useState", vec!["join.jsx", "search.jsx", "detail.jsx"].into_iter().map(|n| tokens.join(n)).collect()),
        ("TS + Redux Toolkit", vec!["JoinRedux.tsx", "SearchRedux.tsx", "DetailRedux.tsx"].into_iter().map(|n| twins.join(n)).collect()),
        ("SwiftUI", vec!["JoinView.swift", "SearchView.swift", "DetailView.swift"].into_iter().map(|n| tokens.join(n)).collect()),
        ("Compose", vec!["JoinScreen.kt", "SearchScreen.kt", "DetailScreen.kt"].into_iter().map(|n| tokens.join(n)).collect()),
        ("JSX useState, same behavior", vec!["join.jsx", "search.jsx", "detail.jsx"].into_iter().map(|n| fair.join(n)).collect()),
    ];
    let mut counted: Vec<(String, Vec<i64>)> = Vec::new();
    let mut chars: BTreeMap<String, usize> = BTreeMap::new();
    let mut texts: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (name, files) in &groups {
        let bodies = read_group(files);
        chars.insert((*name).into(), bodies.iter().map(|b| b.len()).sum());
        counted.push(((*name).into(), count(toks, &bodies)));
        texts.insert((*name).into(), bodies);
    }
    let mut lines = vec![
        "# view tokens: three screens".into(),
        "".into(),
        "generated by `experiments/tokens.py --views`. code only, comments and blank lines stripped. this command does not rewrite `experiments/RESULTS.md`.".into(),
        "".into(),
        "a plus in `vs junebug` is more tokens than the current junebug screens (`screens/*.jb`). junebug, phrases is the buggy 0001 phrase spelling (`tokens/phrase-*.jb`). junebug, JCP-0002 is the logic-phrase spelling (`screens/*.jb`), and it is the baseline. the comparison is React and TypeScript: JSX useState, the same-behavior JSX, and TS + Redux Toolkit. JSX useState is the hand-written twin in `spikes/jcp-0001/tokens/`. JSX useState, same behavior is `spikes/jcp-0001/tokens/fair/`: the JSX twins with the types, actions, and detail transitions the phrase screens carry. TS + Redux Toolkit is `spikes/jcp-0001/web/twins/`. the node types and the phrase grammar are not counted, same as React itself is not counted.".into(),
        "".into(),
        format!("tokenizers: {}.", cols.join(", ")),
        "".into(),
    ];
    let headline_order = [
        "junebug, JCP-0002",
        "junebug, phrases",
        "JSX useState",
        "TS + Redux Toolkit",
        "JSX useState, same behavior",
    ];
    let cmap: BTreeMap<_, _> = counted.iter().cloned().collect();
    let headline: Vec<_> = headline_order.iter().map(|n| (n.to_string(), cmap[*n].clone())).collect();
    let mut hchars = BTreeMap::new();
    for n in headline_order {
        hchars.insert(n.to_string(), chars[n]);
    }
    lines.extend(table(&cols, &headline, &hchars, &|_| "junebug, JCP-0002".into(), "vs junebug"));
    lines.push("".into());
    lines.push(format!("rejected first spelling, {}.", py0(mean(&cmap["junebug, node tree"]))));

    let screen_names = ["search", "join", "detail"];
    let per_files: Vec<(&str, Vec<(&str, PathBuf)>)> = vec![
        ("junebug", screen_names.iter().map(|n| (*n, screens.join(format!("{n}.jb")))).collect()),
        ("SwiftUI", vec![("search", tokens.join("SearchView.swift")), ("join", tokens.join("JoinView.swift")), ("detail", tokens.join("DetailView.swift"))]),
        ("JSX useState", screen_names.iter().map(|n| (*n, tokens.join(format!("{n}.jsx")))).collect()),
        ("Compose", vec![("search", tokens.join("SearchScreen.kt")), ("join", tokens.join("JoinScreen.kt")), ("detail", tokens.join("DetailScreen.kt"))]),
        ("TS + Redux Toolkit", vec![("search", twins.join("SearchRedux.tsx")), ("join", twins.join("JoinRedux.tsx")), ("detail", twins.join("DetailRedux.tsx"))]),
        ("JSX useState, same behavior", screen_names.iter().map(|n| (*n, fair.join(format!("{n}.jsx")))).collect()),
    ];
    let mut per_counts: BTreeMap<(String, String), Vec<i64>> = BTreeMap::new();
    let mut per_rows: Vec<(String, Vec<i64>)> = Vec::new();
    let mut per_chars: BTreeMap<String, usize> = BTreeMap::new();
    for (form, by_screen) in &per_files {
        for (screen, file) in by_screen {
            let bodies = read_one(file);
            let row = count(toks, &bodies);
            let label = if *form == "junebug" {
                format!("junebug, JCP-0002, {screen}")
            } else {
                format!("{form}, {screen}")
            };
            per_chars.insert(label.clone(), bodies.iter().map(|b| b.len()).sum());
            per_rows.push((label, row.clone()));
            per_counts.insert(((*form).into(), (*screen).into()), row);
        }
    }
    let competitors = ["JSX useState", "TS + Redux Toolkit", "JSX useState, same behavior"];
    lines.extend([
        "".into(),
        "## one screen at a time".into(),
        "".into(),
        "each screen is compared with the junebug file of that same screen. a plus in `vs junebug` is more tokens than that screen.".into(),
        "".into(),
        "`JSX useState, same behavior` is `tokens/fair/`. those files carry the types and actions the phrase screens carry. the published detail twin retries the same book, has no going-back action, and drops a stale response. the fair detail twin retries from river, keeps the record on going back, and derives the get while the status is loading.".into(),
        "".into(),
    ]);
    let header = format!(
        "| screen | junebug | {} |",
        competitors.iter().map(|n| format!("{n} | vs junebug")).collect::<Vec<_>>().join(" | ")
    );
    let rule = format!("|---|{}", "---:|".repeat(1 + 2 * competitors.len()));
    lines.push(header);
    lines.push(rule);
    for screen in screen_names {
        let base = &per_counts[&("junebug".into(), screen.into())];
        let mut cells = vec![screen.to_string(), py0(mean(base)).to_string()];
        for name in competitors {
            let row = &per_counts[&(name.into(), screen.into())];
            cells.push(py0(mean(row)).to_string());
            cells.push(vs_label(row, base));
        }
        lines.push(format!("| {} |", cells.join(" | ")));
    }
    lines.extend([
        "".into(),
        "per tokenizer, same comparison. the `vs junebug` column is that screen's junebug file.".into(),
        "".into(),
    ]);
    let focus: Vec<_> = per_rows
        .iter()
        .filter(|(n, _)| !n.starts_with("SwiftUI") && !n.starts_with("Compose"))
        .cloned()
        .collect();
    let mut focus_chars = BTreeMap::new();
    for (n, _) in &focus {
        focus_chars.insert(n.clone(), per_chars[n]);
    }
    lines.extend(table(
        &cols,
        &focus,
        &focus_chars,
        &|name| format!("junebug, JCP-0002, {}", name.rsplit(", ").next().unwrap()),
        "vs junebug",
    ));

    let mut split_rows = Vec::new();
    let mut split_chars = BTreeMap::new();
    for (label, files, use_old) in [
        ("node tree", "junebug, node tree", true),
        ("phrases", "junebug, phrases", false),
        ("JCP-0002", "junebug, JCP-0002", false),
    ] {
        let mut view_parts = Vec::new();
        let mut logic_parts = Vec::new();
        for body in &texts[files] {
            if use_old {
                let (view, logic) = old_view_logic(body);
                view_parts.push(view);
                logic_parts.push(logic);
            } else {
                let marker = body
                    .split('\n')
                    .find(|line| line.starts_with("the ") && line.ends_with(" screen shows"))
                    .unwrap()
                    .to_string();
                let mut parts = body.splitn(2, &marker);
                let logic = parts.next().unwrap().to_string();
                let rest = parts.next().unwrap_or("");
                view_parts.push(format!("{marker}{rest}"));
                logic_parts.push(logic);
            }
        }
        for (part, chunks) in [("view", &view_parts), ("logic", &logic_parts)] {
            let key = format!("junebug {label}, {part}");
            split_chars.insert(key.clone(), chunks.iter().map(|c| c.len()).sum());
            split_rows.push((key, count(toks, chunks)));
        }
    }
    lines.extend([
        "".into(),
        "## view lines and logic lines".into(),
        "".into(),
        "the node-tree view is every function that gives `Node` or `Row`. the phrase view is the `the <name> screen shows` block. the rest of each file is logic.".into(),
        "".into(),
    ]);
    lines.extend(table(&cols, &split_rows, &split_chars, &|_| "junebug phrases, view".into(), "vs junebug phrases, view"));

    let inventory_src = strip(&fs::read_to_string(screens.join("search.jb")).unwrap(), "--");
    let marker = inventory_src
        .split('\n')
        .find(|line| line.starts_with("the ") && line.ends_with(" screen shows"))
        .unwrap()
        .to_string();
    let inventory = format!("{marker}{}", inventory_src.splitn(2, &marker).nth(1).unwrap_or(""));
    let cand = [
        ("inventory (chosen)", inventory),
        ("sentences", strip(&fs::read_to_string(root.join("spikes/jcp-0001/candidates/search-sentences.jb")).unwrap(), "--")),
        ("stage directions", strip(&fs::read_to_string(root.join("spikes/jcp-0001/candidates/search-stage.jb")).unwrap(), "--")),
    ];
    let cand_rows: Vec<_> = cand.iter().map(|(n, body)| ((*n).into(), count(toks, &[body.clone()]))).collect();
    let mut cand_chars = BTreeMap::new();
    for (n, body) in &cand {
        cand_chars.insert((*n).to_string(), body.len());
    }
    lines.extend(["".into(), "## candidate search screens, view text only".into(), "".into()]);
    lines.extend(table(&cols, &cand_rows, &cand_chars, &|_| "inventory (chosen)".into(), "vs inventory (chosen)"));

    let logic_of = |path: &Path| {
        let body = strip(&fs::read_to_string(path).unwrap(), "--");
        let marker = body.split('\n').find(|line| line.starts_with("the ") && line.ends_with(" screen shows"));
        match marker {
            None => body,
            Some(m) => body.splitn(2, m).next().unwrap().to_string(),
        }
    };
    let logic_cand = [
        ("definitions (chosen)", logic_of(&screens.join("search.jb"))),
        ("ledger", strip(&fs::read_to_string(root.join("spikes/jcp-0001/candidates/logic-ledger.jb")).unwrap(), "--")),
        ("questions", strip(&fs::read_to_string(root.join("spikes/jcp-0001/candidates/logic-questions.jb")).unwrap(), "--")),
    ];
    let logic_rows: Vec<_> = logic_cand.iter().map(|(n, body)| ((*n).into(), count(toks, &[body.clone()]))).collect();
    let mut logic_chars = BTreeMap::new();
    for (n, body) in &logic_cand {
        logic_chars.insert((*n).to_string(), body.len());
    }
    lines.extend(["".into(), "## candidate search logic, logic text only".into(), "".into()]);
    lines.extend(table(&cols, &logic_rows, &logic_chars, &|_| "definitions (chosen)".into(), "vs definitions (chosen)"));

    lines.extend([
        "".into(),
        "## other ecosystems (history)".into(),
        "".into(),
        "SwiftUI and Compose are not targets. React and TypeScript are the audience. SwiftUI was not compiled. the numbers stay here so the old comparison can be read.".into(),
        "".into(),
        format!("| form | {} | mean | vs junebug | chars |", cols.join(" | ")),
        format!("|---|{}", "---|".repeat(cols.len() + 3)),
    ]);
    let base = &cmap["junebug, JCP-0002"];
    for name in ["SwiftUI", "Compose"] {
        let row = &cmap[name];
        let cells = row.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(" | ");
        lines.push(format!("| {name} | {cells} | {} | {} | {} |", py0(mean(row)), vs_label(row, base), chars[name]));
    }
    lines.push("".into());
    for name in ["SwiftUI", "Compose"] {
        let bits: Vec<_> = screen_names
            .iter()
            .map(|screen| {
                let row = &per_counts[&(name.into(), (*screen).into())];
                let b = &per_counts[&("junebug".into(), (*screen).into())];
                format!("{screen} {} ({})", py0(mean(row)), vs_label(row, b))
            })
            .collect();
        lines.push(format!("{name}: {}.", bits.join(", ")));
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

fn main() {
    let toks = tokenizers();
    let text = report(&toks);
    let args: Vec<_> = env::args().skip(1).collect();
    if args.iter().any(|a| a == "--write") {
        let path = root().join("experiments/view-tokens.md");
        fs::write(&path, &text).unwrap();
        eprintln!("wrote {}", path.display());
    }
    print!("{text}");
    if text.is_empty() {
        exit(1);
    }
}
