//! Freshness, coverage, links, style, and doctest for the generated set.

use std::collections::BTreeMap;
use std::path::Path;

use crate::doctest::{self, Report};
use crate::ebnf;
use crate::spec;
use crate::style;

pub struct Audit {
    pub problems: Vec<String>,
    pub pass: usize,
    pub fail: usize,
    pub pages: usize,
}

pub fn check(root: &Path) -> Result<String, String> {
    let files = crate::site::files(root)?;
    let mut problems = freshness(root, &files);
    let audit = audit(&files, root);
    problems.extend(audit.problems);
    problems.extend(study_on_disk(root, &files));
    if !problems.is_empty() {
        let n = problems.len();
        let shown = problems.into_iter().take(60).collect::<Vec<_>>().join("\n");
        return Err(format!("{n} problems\n{shown}"));
    }
    let words = word_count(root)?;
    let nodes = node_count(root)?;
    let codes = code_count(root)?;
    Ok(format!(
        "pages: {} markdown\ncoverage: {words} words, {nodes} nodes, {codes} codes\ndoctest: {} passed, {} failed\nfreshness: clean\nstyle: clean\nlinks: clean",
        audit.pages, audit.pass, audit.fail
    ))
}

pub fn audit(files: &BTreeMap<String, String>, root: &Path) -> Audit {
    let mut problems = Vec::new();
    let spec = match load_spec(root) {
        Ok(spec) => spec,
        Err(e) => {
            return Audit {
                problems: vec![e],
                pass: 0,
                fail: 0,
                pages: 0,
            };
        }
    };
    let grammar = match load_grammar(root) {
        Ok(grammar) => grammar,
        Err(e) => {
            return Audit {
                problems: vec![e],
                pass: 0,
                fail: 0,
                pages: 0,
            };
        }
    };
    let pages = files.keys().filter(|k| k.ends_with(".md")).count();
    for (path, body) in files {
        if path.ends_with(".md") {
            problems.extend(style::lint(path, body));
        }
    }
    problems.extend(coverage(files, &grammar, &spec));
    problems.extend(broken_links(files, root));
    let mut report = Report {
        pass: 0,
        fail: 0,
        failures: Vec::new(),
    };
    for (path, body) in files {
        if path.ends_with(".md") {
            doctest::check_markdown(path, body, root, &mut report);
        }
    }
    if report.fail > 0 {
        problems.extend(report.failures.iter().cloned());
    }
    Audit {
        problems,
        pass: report.pass,
        fail: report.fail,
        pages,
    }
}

fn study_on_disk(root: &Path, files: &BTreeMap<String, String>) -> Vec<String> {
    let mut problems = Vec::new();
    let dir = root.join("docs/study");
    if !dir.exists() {
        return problems;
    }
    let mut report = Report {
        pass: 0,
        fail: 0,
        failures: Vec::new(),
    };
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) => return vec![format!("docs/study: {e}")],
    };
    for ent in entries.flatten() {
        let path = ent.path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let rel = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let md = match std::fs::read_to_string(&path) {
            Ok(md) => md,
            Err(e) => {
                problems.push(format!("{rel}: {e}"));
                continue;
            }
        };
        problems.extend(style::lint(&rel, &md));
        problems.extend(links_in(&rel, &md, files, root));
        doctest::check_markdown(&rel, &md, root, &mut report);
    }
    if report.fail > 0 {
        problems.extend(report.failures);
    }
    problems
}

fn coverage(
    files: &BTreeMap<String, String>,
    grammar: &ebnf::Grammar,
    spec: &spec::Spec,
) -> Vec<String> {
    let mut problems = Vec::new();
    for word in grammar.words() {
        require(
            files,
            &format!("docs/reference/words/{}.md", slug(&word)),
            &mut problems,
        );
    }
    for node in &spec.nodes {
        require(
            files,
            &format!("docs/reference/nodes/{}.md", node.name),
            &mut problems,
        );
    }
    for err in &spec.errors {
        require(
            files,
            &format!("docs/reference/errors/{}.md", err.code),
            &mut problems,
        );
    }
    problems
}

fn require(files: &BTreeMap<String, String>, path: &str, problems: &mut Vec<String>) {
    let Some(body) = files.get(path) else {
        problems.push(format!("missing {path}"));
        return;
    };
    if !body.contains("spec: 0.2.0") {
        problems.push(format!("{path} missing spec stamp"));
    }
    for heading in [
        "## Spelling",
        "## Grammar",
        "## Meaning",
        "## Lowering",
        "## Errors",
        "## Foreign spellings",
        "## Example",
    ] {
        if !body.contains(heading) {
            problems.push(format!("{path} missing {heading}"));
        }
    }
}

fn broken_links(files: &BTreeMap<String, String>, root: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    for (path, body) in files {
        if path.ends_with(".md") {
            problems.extend(links_in(path, body, files, root));
        }
    }
    problems
}

fn links_in(path: &str, body: &str, files: &BTreeMap<String, String>, root: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    for dest in extract_links(body) {
        if dest.starts_with("http:") || dest.starts_with("https:") || dest.starts_with("mailto:") {
            continue;
        }
        let bare = dest.split('#').next().unwrap_or("");
        if bare.is_empty() {
            continue;
        }
        let resolved = resolve(path, bare);
        if files.contains_key(&resolved) || root.join(&resolved).is_file() {
            continue;
        }
        problems.push(format!("{path}: broken link {dest} -> {resolved}"));
    }
    problems
}

fn extract_links(md: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = md.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b']' && bytes[i + 1] == b'(' {
            if let Some(end) = md[i + 2..].find(')') {
                let dest = md[i + 2..i + 2 + end]
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_string();
                if !dest.is_empty() {
                    out.push(dest);
                }
                i += end + 2;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn resolve(from: &str, dest: &str) -> String {
    let base: Vec<&str> = parent(from).split('/').filter(|s| !s.is_empty()).collect();
    let mut parts = base;
    for piece in dest.split('/') {
        if piece.is_empty() || piece == "." {
            continue;
        }
        if piece == ".." {
            parts.pop();
        } else {
            parts.push(piece);
        }
    }
    parts.join("/")
}

fn parent(path: &str) -> &str {
    match path.rfind('/') {
        Some(i) => &path[..i],
        None => "",
    }
}

pub fn slug(s: &str) -> String {
    s.replace(' ', "-")
}

fn freshness(root: &Path, files: &BTreeMap<String, String>) -> Vec<String> {
    let mut problems = Vec::new();
    for (rel, body) in files {
        let path = root.join(rel);
        match std::fs::read_to_string(&path) {
            Ok(disk) if disk == *body => {}
            Ok(_) => problems.push(format!("drift {rel}")),
            Err(_) => problems.push(format!("missing on disk {rel}")),
        }
    }
    for prefix in ["docs", "site-prototype"] {
        sweep_extra(root, &root.join(prefix), files, &mut problems);
    }
    problems
}

fn sweep_extra(
    root: &Path,
    dir: &Path,
    files: &BTreeMap<String, String>,
    problems: &mut Vec<String>,
) {
    if !dir.exists() {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for ent in entries.flatten() {
        let path = ent.path();
        let rel = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if ignored(&rel) {
            continue;
        }
        if path.is_dir() {
            sweep_extra(root, &path, files, problems);
        } else if !files.contains_key(&rel) {
            problems.push(format!("extra file {rel}"));
        }
    }
}

pub(crate) fn ignored(rel: &str) -> bool {
    rel == "docs/study"
        || rel.starts_with("docs/study/")
        || rel == "docs/adr"
        || rel.starts_with("docs/adr/")
        || rel == "docs/plans"
        || rel.starts_with("docs/plans/")
        || rel == "docs/prototype/last-run.txt"
        || rel.starts_with("site-prototype/mdbook/book")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_are_hand_written() {
        assert!(ignored("docs/plans"));
        assert!(ignored("docs/plans/strict-prose.md"));
        assert!(ignored("docs/adr/x.md"));
        assert!(!ignored("docs/reference/errors.md"));
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let flagged = check(&root).err().is_some_and(|e| e.contains("docs/plans"));
        assert!(!flagged, "docs/plans was flagged");
    }

    struct TmpDir(std::path::PathBuf);

    impl TmpDir {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "jb-docs-plans-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .expect("clock")
                    .as_nanos()
            ));
            std::fs::create_dir_all(path.join("docs/plans")).unwrap();
            Self(path)
        }
    }

    impl Drop for TmpDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn generate_keeps_a_plan_and_drops_a_stray_file() {
        let tmp = TmpDir::new();
        std::fs::write(tmp.0.join("docs/plans/note.md"), "plan\n").unwrap();
        std::fs::write(tmp.0.join("docs/stray.md"), "stray\n").unwrap();
        crate::site::write(&tmp.0, &std::collections::BTreeMap::new()).unwrap();
        assert!(tmp.0.join("docs/plans/note.md").is_file());
        assert!(!tmp.0.join("docs/stray.md").exists());
    }
}

fn load_spec(root: &Path) -> Result<spec::Spec, String> {
    let text = std::fs::read_to_string(root.join("SPEC.md")).map_err(|e| e.to_string())?;
    spec::load(&text)
}

fn load_grammar(root: &Path) -> Result<ebnf::Grammar, String> {
    let syntax =
        std::fs::read_to_string(root.join("grammar/syntax.ebnf")).map_err(|e| e.to_string())?;
    let lexical =
        std::fs::read_to_string(root.join("grammar/lexical.ebnf")).map_err(|e| e.to_string())?;
    ebnf::load(&syntax, &lexical)
}

fn word_count(root: &Path) -> Result<usize, String> {
    Ok(load_grammar(root)?.words().len())
}

fn node_count(root: &Path) -> Result<usize, String> {
    Ok(load_spec(root)?.nodes.len())
}

fn code_count(root: &Path) -> Result<usize, String> {
    Ok(load_spec(root)?.errors.len())
}
