//! Expectation lines and vocabulary sidecars for the conformance runner.
use jb_check::parse;
use serde::Deserialize;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

/// 1-based line and column, matching a diagnostic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct At {
    pub line: u64,
    pub col: u64,
}

/// The first line of a fixture.
///
/// `-- expect: CODE` checks the diagnostic code.
/// `-- expect: CODE LINE:COL` also checks the line and column.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expectation {
    pub code: String,
    pub at: Option<At>,
}

impl Expectation {
    pub fn parse(line: &str) -> Result<Self, String> {
        let rest = line
            .trim()
            .strip_prefix("-- expect:")
            .ok_or("expected `-- expect: CODE` or `-- expect: CODE LINE:COL`")?
            .trim();
        if rest.is_empty() {
            return Err("missing code".into());
        }
        let mut parts = rest.split_whitespace();
        let code = parts.next().unwrap().to_string();
        let at = match parts.next() {
            None => None,
            Some(spec) => {
                if parts.next().is_some() {
                    return Err(format!("extra text after `{spec}`"));
                }
                Some(parse_at(spec)?)
            }
        };
        Ok(Expectation { code, at })
    }

    pub fn label(&self) -> String {
        match self.at {
            Some(at) => format!("{} {}:{}", self.code, at.line, at.col),
            None => self.code.clone(),
        }
    }

    pub fn matches(&self, diag: &Value) -> Result<(), String> {
        let got = diag["code"].as_str().unwrap_or("");
        if got != self.code {
            return Err(format!("got {got}"));
        }
        let Some(at) = self.at else {
            return Ok(());
        };
        match (diag["line"].as_u64(), diag["col"].as_u64()) {
            (Some(line), Some(col)) if line == at.line && col == at.col => Ok(()),
            (Some(line), Some(col)) => Err(format!("got {got} at {line}:{col}")),
            _ => Err(format!("got {got} with no position")),
        }
    }
}

fn parse_at(spec: &str) -> Result<At, String> {
    let (line, col) = spec.split_once(':').ok_or("position is LINE:COL")?;
    if col.contains(':') {
        return Err("position is LINE:COL".into());
    }
    let line: u64 = line.parse().map_err(|_| format!("bad line `{line}`"))?;
    let col: u64 = col.parse().map_err(|_| format!("bad column `{col}`"))?;
    if line == 0 || col == 0 {
        return Err("line and column start at 1".into());
    }
    Ok(At { line, col })
}

/// One export from a vocabulary package. Fields are stored and not checked.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Export {
    pub english: String,
    pub kind: String,
    pub symbol: String,
}

/// The vocabulary package from `{stem}.vocabulary.json`.
/// The runner carries this value. It does not interpret the package.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Vocabulary {
    pub schema: u64,
    pub name: String,
    pub version: String,
    pub exports: Vec<Export>,
}

pub struct Report {
    pub ok: bool,
    pub line: String,
    pub vocabulary: Option<Vocabulary>,
    pub diagnostic: Option<Value>,
}

pub fn case_line(ok: bool, sec: &str, name: &str, detail: &str) -> String {
    let mark = if ok { "PASS" } else { "FAIL" };
    let mut line = format!("{mark}  §{sec:<7} {name}");
    if !ok && !detail.is_empty() {
        line.push_str("  -- ");
        line.push_str(detail);
    }
    line
}

fn vocabulary_path(jb: &Path) -> PathBuf {
    let stem = jb.file_stem().and_then(|s| s.to_str()).unwrap_or("fixture");
    jb.with_file_name(format!("{stem}.vocabulary.json"))
}

pub fn load_vocabulary(jb: &Path) -> Result<Option<Vocabulary>, String> {
    let path = vocabulary_path(jb);
    if !path.is_file() {
        return Ok(None);
    }
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let vocabulary = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Some(vocabulary))
}

pub fn check_source(src: &str, name: &str, file: &str, vocabulary: Option<Vocabulary>) -> Report {
    let first = src.lines().next().unwrap_or("");
    let expect = match Expectation::parse(first) {
        Ok(e) => e,
        Err(detail) => {
            return Report {
                ok: false,
                line: case_line(
                    false,
                    "4/11.5",
                    &format!("negative {name} expect line"),
                    &detail,
                ),
                vocabulary,
                diagnostic: None,
            };
        }
    };
    let title = format!("negative {name} fails with {}", expect.label());
    match parse(src) {
        Ok(_) => Report {
            ok: false,
            line: case_line(false, "4/11.5", &title, "got parsed"),
            vocabulary,
            diagnostic: None,
        },
        Err(e) => {
            let diagnostic = e.diagnostic(file);
            let (ok, detail) = match expect.matches(&diagnostic) {
                Ok(()) => (true, String::new()),
                Err(detail) => (false, detail),
            };
            Report {
                ok,
                line: case_line(ok, "4/11.5", &title, &detail),
                vocabulary,
                diagnostic: Some(diagnostic),
            }
        }
    }
}

pub fn run_negative(path: &Path, root: &Path) -> Result<Report, String> {
    let src = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let file = path
        .strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/");
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("fixture")
        .to_string();
    let vocabulary = load_vocabulary(path)?;
    Ok(check_source(&src, &name, &file, vocabulary))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_only_parses() {
        let e = Expectation::parse("-- expect: JB1003").unwrap();
        assert_eq!(e.code, "JB1003");
        assert_eq!(e.at, None);
        assert_eq!(e.label(), "JB1003");
    }

    #[test]
    fn position_parses() {
        let e = Expectation::parse("-- expect: JB1003 3:1").unwrap();
        assert_eq!(e.at, Some(At { line: 3, col: 1 }));
        assert_eq!(e.label(), "JB1003 3:1");
    }

    #[test]
    fn clean_is_a_code() {
        let e = Expectation::parse("-- expect: clean").unwrap();
        assert_eq!(e.code, "clean");
        assert_eq!(e.at, None);
    }

    #[test]
    fn bad_position_is_rejected() {
        assert!(Expectation::parse("-- expect: JB1003 3").is_err());
        assert!(Expectation::parse("-- expect: JB1003 0:1").is_err());
        assert!(Expectation::parse("-- expect: JB1003 3:0").is_err());
        assert!(Expectation::parse("-- expect: JB1003 3:1 extra").is_err());
        assert!(Expectation::parse("JB1003").is_err());
        assert!(Expectation::parse("-- expect:").is_err());
    }

    #[test]
    fn code_only_ignores_the_span() {
        let e = Expectation::parse("-- expect: JB1003").unwrap();
        let d = serde_json::json!({"code": "JB1003", "line": 9, "col": 9});
        assert!(e.matches(&d).is_ok());
    }

    #[test]
    fn column_mismatch_names_the_actual_span() {
        let e = Expectation::parse("-- expect: JB1003 3:1").unwrap();
        let d = serde_json::json!({"code": "JB1003", "line": 3, "col": 3});
        assert_eq!(e.matches(&d).unwrap_err(), "got JB1003 at 3:3");
    }

    #[test]
    fn code_mismatch_reports_the_code() {
        let e = Expectation::parse("-- expect: JB1003 3:1").unwrap();
        let d = serde_json::json!({"code": "JB0001", "line": 3, "col": 1});
        assert_eq!(e.matches(&d).unwrap_err(), "got JB0001");
    }

    #[test]
    fn vocabulary_json_is_not_interpreted() {
        let v: Vocabulary = serde_json::from_str(
            r#"{"schema":2,"name":"n","version":"0.0.0","exports":[{"english":"f-16","kind":"nope","symbol":"9bad"}],"extra":true}"#,
        )
        .unwrap();
        assert_eq!(v.schema, 2);
        assert_eq!(v.exports[0].kind, "nope");
        assert_eq!(v.exports[0].symbol, "9bad");
    }
}
