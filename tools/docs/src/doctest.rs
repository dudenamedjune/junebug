//! Walk markdown fences and run them through the shared checker.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::engine::check_fence;

pub struct Report {
    pub pass: usize,
    pub fail: usize,
    pub failures: Vec<String>,
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "doctest: {} passed, {} failed", self.pass, self.fail)?;
        for item in &self.failures {
            writeln!(f, "FAIL {item}")?;
        }
        Ok(())
    }
}

pub fn run(root: &Path) -> Result<Report, String> {
    let mut report = Report {
        pass: 0,
        fail: 0,
        failures: Vec::new(),
    };
    for prefix in ["docs", "site-prototype"] {
        walk(&root.join(prefix), root, &mut report)?;
    }
    Ok(report)
}

pub fn check_markdown(path: &str, md: &str, root: &Path, report: &mut Report) {
    let fences = split_fences(md);
    let mut i = 0;
    while i < fences.len() {
        let (info, body, line) = &fences[i];
        let lang = info.split_whitespace().next().unwrap_or("");
        if lang == "output" {
            report.fail += 1;
            report
                .failures
                .push(format!("{path}:{line}: orphan output fence"));
            i += 1;
            continue;
        }
        let output = if lang == "junebug" {
            match fences.get(i + 1) {
                Some((next, next_body, _)) if next == "output" => {
                    let owned = next_body.clone();
                    i += 2;
                    Some(owned)
                }
                _ => {
                    report.fail += 1;
                    report
                        .failures
                        .push(format!("{path}:{line}: junebug fence has no output"));
                    i += 1;
                    continue;
                }
            }
        } else {
            i += 1;
            None
        };
        match check_fence(info, body, output.as_deref(), root) {
            Ok(()) => report.pass += 1,
            Err(e) => {
                report.fail += 1;
                let preview: String = body.lines().next().unwrap_or("").chars().take(72).collect();
                report
                    .failures
                    .push(format!("{path}:{line}: {e} ({preview})"));
            }
        }
    }
}

fn walk(dir: &Path, root: &Path, report: &mut Report) -> Result<(), String> {
    if !dir.exists() {
        return Ok(());
    }
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|ent| ent.path())
        .collect();
    entries.sort();
    for path in entries {
        let rel = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if rel.starts_with("site-prototype/mdbook/book") {
            continue;
        }
        if path.is_dir() {
            walk(&path, root, report)?;
        } else if rel.ends_with(".md") {
            let md = std::fs::read_to_string(&path).map_err(|e| format!("{rel}: {e}"))?;
            check_markdown(&rel, &md, root, report);
        }
    }
    Ok(())
}

fn split_fences(md: &str) -> Vec<(String, String, usize)> {
    let mut out = Vec::new();
    let mut lines = md.lines().enumerate();
    while let Some((idx, line)) = lines.next() {
        let trim = line.trim();
        if !trim.starts_with("```") {
            continue;
        }
        let info = trim.trim_start_matches('`').trim().to_string();
        let start = idx + 1;
        let mut body = String::new();
        for (_, next) in lines.by_ref() {
            if next.trim() == "```" {
                break;
            }
            body.push_str(next);
            body.push('\n');
        }
        out.push((info, body.trim_end().to_string(), start));
    }
    out
}
