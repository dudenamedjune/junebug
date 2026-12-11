//! Run one documentation example and turn it into a fenced block.
//! `jb-conformance doctest` calls the same functions.

use std::path::Path;

use jb_check::total::{eval_program, show};
use jb_check::{check, parse, print, shadow};

#[derive(Clone, Debug)]
pub enum Via {
    Parse,
    Types,
    Shadow,
    Core,
    Profile,
}

#[derive(Clone, Debug)]
pub enum Task {
    Eval(String),
    Run(String),
    Fmt(String),
    Parse(String),
    Diag {
        src: String,
        code: String,
        via: Via,
    },
    Absent {
        src: String,
        code: String,
    },
    Witness {
        jb: String,
        out: String,
    },
    Query(String),
    /// Full program. The fence body is the program, not a wrapped expression.
    EvalProgram(String),
    /// The spec names `spec_code`. Record the code the parser reports.
    Observed {
        src: String,
        spec_code: String,
    },
}

#[derive(Clone, Debug)]
pub struct Demo {
    pub info: String,
    pub source: String,
    pub output: Option<String>,
    pub lead: String,
    pub note: Option<String>,
}

pub fn prepare(task: &Task, root: &Path) -> Result<Demo, String> {
    match task {
        Task::Eval(expr) => {
            let source = format!("to probe()\n  {expr}\n");
            let output = eval_out(&source)?;
            Ok(Demo {
                info: "junebug eval".into(),
                source,
                output: Some(output.clone()),
                lead: if output.starts_with("panic") {
                    "The operator checker reports this panic.".into()
                } else {
                    "The operator checker evaluates this function and gives the value below.".into()
                },
                note: None,
            })
        }
        Task::Run(src) => {
            let output = crate::run::run_main(src)?;
            Ok(Demo {
                info: "junebug run".into(),
                source: src.clone(),
                output: Some(output),
                lead: "The doc runner executes this subset and prints the text below.".into(),
                note: None,
            })
        }
        Task::Fmt(src) => {
            let tree = parse(src).map_err(|e| format!("fmt example did not parse: {}", e.msg))?;
            let output = print::render(&tree);
            Ok(Demo {
                info: "junebug fmt".into(),
                source: src.clone(),
                output: Some(output),
                lead: "The formatter prints this text.".into(),
                note: None,
            })
        }
        Task::Parse(src) => {
            parse(src).map_err(|e| format!("parse example failed: {}", e.msg))?;
            Ok(Demo {
                info: "junebug parse".into(),
                source: src.clone(),
                output: Some("parses".into()),
                lead: "The parser accepts this program.".into(),
                note: None,
            })
        }
        Task::Diag { src, code, via } => {
            let hit = find_diag(src, via, root, code)?;
            Ok(Demo {
                info: format!("junebug diag {code} {}", via_name(via)),
                source: src.clone(),
                output: Some(format!("{code}\n{}", hit.message)),
                lead: "The checker reports this code and this message.".into(),
                note: None,
            })
        }
        Task::Absent { src, code } => {
            parse(src).map_err(|e| format!("absent example did not parse: {}", e.msg))?;
            let mut found = Vec::new();
            for via in [Via::Parse, Via::Types, Via::Shadow, Via::Core, Via::Profile] {
                found.extend(codes(src, &via, root)?);
            }
            if found.iter().any(|c| c == code) {
                return Err(format!("{code} was raised; it is not absent: {found:?}"));
            }
            Ok(Demo {
                info: format!("junebug absent {code}"),
                source: src.clone(),
                output: Some("not raised".into()),
                lead: "This frontend does not report the spec code for this program.".into(),
                note: None,
            })
        }
        Task::Witness { jb, out } => {
            let source =
                std::fs::read_to_string(root.join(jb)).map_err(|e| format!("{jb}: {e}"))?;
            let expected =
                std::fs::read_to_string(root.join(out)).map_err(|e| format!("{out}: {e}"))?;
            parse(&source).map_err(|e| format!("{jb} did not parse: {}", e.msg))?;
            Ok(Demo {
                info: format!("junebug witness {jb} {out}"),
                source,
                output: Some(expected.trim_end().to_string()),
                lead: "The output below matches the expected file.".into(),
                note: None,
            })
        }
        Task::EvalProgram(src) => {
            let output = eval_out(src)?;
            Ok(Demo {
                info: "junebug eval".into(),
                source: src.clone(),
                output: Some(output.clone()),
                lead: if output.starts_with("panic") {
                    "The operator checker reports this panic.".into()
                } else {
                    "The operator checker evaluates this function and gives the value below.".into()
                },
                note: None,
            })
        }
        Task::Query(q) => {
            let err = check::parse_query(q).err().ok_or("query was accepted")?;
            if !err.contains("JB3103") {
                return Err(format!("query did not report JB3103: {err}"));
            }
            Ok(Demo {
                info: "junebug query".into(),
                source: q.clone(),
                output: Some(err),
                lead: "The profile checker rejects this query.".into(),
                note: None,
            })
        }
        Task::Observed { src, spec_code } => {
            let (actual, message) = parse_diag(src)?;
            let note = if &actual == spec_code {
                None
            } else {
                Some(format!(
                    "The spec names {spec_code}. This frontend reports {actual}."
                ))
            };
            Ok(Demo {
                info: format!("junebug diag {actual} parse"),
                source: src.clone(),
                output: Some(format!("{actual}\n{message}")),
                lead: "The checker reports this code and this message.".into(),
                note,
            })
        }
    }
}

struct Hit {
    message: String,
}

fn find_diag(src: &str, via: &Via, root: &Path, code: &str) -> Result<Hit, String> {
    let got = codes(src, via, root)?;
    if !got.iter().any(|c| c == code) {
        return Err(format!("wanted {code} via {}, got {got:?}", via_name(via)));
    }
    let message = message_for(src, via, root, code)?;
    Ok(Hit { message })
}

pub fn codes(src: &str, via: &Via, root: &Path) -> Result<Vec<String>, String> {
    match via {
        Via::Parse => match parse(src) {
            Ok(_) => Ok(vec![]),
            Err(e) => Ok(vec![e.code]),
        },
        Via::Types => {
            let analysis = jb_check::total::analyze(src, "docs.jb").map_err(|e| e.msg)?;
            Ok(json_codes(&analysis.errors))
        }
        Via::Shadow => match shadow::check(src, "docs.jb") {
            Ok(ds) => Ok(json_codes(&ds)),
            Err(e) => Ok(vec![e.code]),
        },
        Via::Core => {
            let ds = check::core_check(src, "docs.jb").map_err(|e| e.msg)?;
            Ok(json_codes(&ds))
        }
        Via::Profile => {
            let rules = check::load_rules(&root.join("june.junebug-profile"));
            let ds = check::check(src, &rules, "docs.jb").map_err(|e| e.msg)?;
            Ok(json_codes(&ds))
        }
    }
}

fn json_codes(ds: &[serde_json::Value]) -> Vec<String> {
    ds.iter()
        .filter_map(|d| d.get("code").and_then(|c| c.as_str()).map(str::to_string))
        .collect()
}

fn message_for(src: &str, via: &Via, root: &Path, code: &str) -> Result<String, String> {
    match via {
        Via::Parse => {
            let err = parse(src).err().ok_or("parsed")?;
            Ok(err.msg)
        }
        Via::Types => {
            let analysis = jb_check::total::analyze(src, "docs.jb").map_err(|e| e.msg)?;
            json_message(&analysis.errors, code)
        }
        Via::Shadow => {
            let ds = shadow::check(src, "docs.jb").map_err(|e| e.msg)?;
            json_message(&ds, code)
        }
        Via::Core => {
            let ds = check::core_check(src, "docs.jb").map_err(|e| e.msg)?;
            json_message(&ds, code)
        }
        Via::Profile => {
            let rules = check::load_rules(&root.join("june.junebug-profile"));
            let ds = check::check(src, &rules, "docs.jb").map_err(|e| e.msg)?;
            json_message(&ds, code)
        }
    }
}

fn json_message(ds: &[serde_json::Value], code: &str) -> Result<String, String> {
    ds.iter()
        .find(|d| d.get("code").and_then(|c| c.as_str()) == Some(code))
        .and_then(|d| {
            d.get("message")
                .and_then(|m| m.as_str())
                .map(str::to_string)
        })
        .ok_or_else(|| format!("no message for {code}"))
}

fn parse_diag(src: &str) -> Result<(String, String), String> {
    match parse(src) {
        Ok(_) => Err("observed example parsed".into()),
        Err(e) => Ok((e.code, e.msg)),
    }
}

fn eval_out(src: &str) -> Result<String, String> {
    match eval_program(src).map_err(|e| format!("eval rejected the program: {e}"))? {
        Ok(v) => Ok(show(&v)),
        Err(code) => Ok(format!("panic {code}")),
    }
}

fn via_name(via: &Via) -> &'static str {
    match via {
        Via::Parse => "parse",
        Via::Types => "types",
        Via::Shadow => "shadow",
        Via::Core => "core",
        Via::Profile => "profile",
    }
}

pub fn render_demo(demo: &Demo) -> String {
    let mut out = String::new();
    out.push_str(&demo.lead);
    out.push_str("\n\n");
    if let Some(note) = &demo.note {
        out.push_str(note);
        out.push_str("\n\n");
    }
    out.push_str(&format!(
        "```{}\n{}\n```\n",
        demo.info,
        demo.source.trim_end()
    ));
    if let Some(body) = &demo.output {
        out.push_str(&format!("\n```output\n{}\n```\n", body.trim_end()));
    }
    out
}

pub fn check_fence(
    info: &str,
    source: &str,
    output: Option<&str>,
    root: &Path,
) -> Result<(), String> {
    let mut parts = info.split_whitespace();
    let lang = parts.next().unwrap_or("");
    match lang {
        "junebug" => check_junebug(&info["junebug".len()..].trim(), source, output, root),
        "output" => Ok(()),
        "ebnf" => {
            let syntax = std::fs::read_to_string(root.join("grammar/syntax.ebnf"))
                .map_err(|e| e.to_string())?;
            let lexical = std::fs::read_to_string(root.join("grammar/lexical.ebnf"))
                .map_err(|e| e.to_string())?;
            let body = source.trim();
            if syntax.contains(body) || lexical.contains(body) {
                Ok(())
            } else {
                Err("ebnf excerpt is not in grammar/*.ebnf".into())
            }
        }
        "mermaid" => {
            if source.trim_start().starts_with("flowchart") {
                Ok(())
            } else {
                Err("mermaid block does not start with flowchart".into())
            }
        }
        "json" => {
            serde_json::from_str::<serde_json::Value>(source).map_err(|e| format!("json: {e}"))?;
            Ok(())
        }
        "sh" => {
            if source.trim().is_empty() {
                Err("empty shell block".into())
            } else {
                Ok(())
            }
        }
        "text" => Ok(()),
        other => Err(format!("unknown fence {other}")),
    }
}

fn check_junebug(
    mode: &str,
    source: &str,
    output: Option<&str>,
    root: &Path,
) -> Result<(), String> {
    let output = output.ok_or("junebug block has no output fence")?;
    let mut parts = mode.split_whitespace();
    let kind = parts.next().unwrap_or("");
    let got = match kind {
        "eval" => eval_out(source)?,
        "run" => crate::run::run_main(source)?,
        "fmt" => {
            let tree = parse(source).map_err(|e| e.msg)?;
            print::render(&tree)
        }
        "parse" => {
            parse(source).map_err(|e| e.msg)?;
            "parses".into()
        }
        "diag" => {
            let code = parts.next().ok_or("diag needs a code")?;
            let via = parse_via(parts.next().unwrap_or("parse"))?;
            let hit = find_diag(source, &via, root, code)?;
            format!("{code}\n{}", hit.message)
        }
        "absent" => {
            let code = parts.next().ok_or("absent needs a code")?;
            parse(source).map_err(|e| e.msg)?;
            let mut found = Vec::new();
            for via in [Via::Parse, Via::Types, Via::Shadow, Via::Core, Via::Profile] {
                found.extend(codes(source, &via, root)?);
            }
            if found.iter().any(|c| c == code) {
                return Err(format!("{code} was raised: {found:?}"));
            }
            "not raised".into()
        }
        "witness" => {
            let jb = parts.next().ok_or("witness needs a source")?;
            let out = parts.next().ok_or("witness needs an expected file")?;
            let file = std::fs::read_to_string(root.join(jb)).map_err(|e| e.to_string())?;
            if file.trim_end() != source.trim_end() {
                return Err(format!("{jb} does not match the fence"));
            }
            parse(source).map_err(|e| e.msg)?;
            std::fs::read_to_string(root.join(out)).map_err(|e| e.to_string())?
        }
        "query" => {
            let err = check::parse_query(source.trim())
                .err()
                .ok_or("query was accepted")?;
            if !err.contains("JB3103") {
                return Err(err);
            }
            err
        }
        other => return Err(format!("unknown junebug mode {other}")),
    };
    if got.trim_end() != output.trim_end() {
        return Err(format!(
            "output mismatch\n--- got ---\n{}\n--- want ---\n{}",
            got.trim_end(),
            output.trim_end()
        ));
    }
    Ok(())
}

fn parse_via(name: &str) -> Result<Via, String> {
    match name {
        "parse" => Ok(Via::Parse),
        "types" => Ok(Via::Types),
        "shadow" => Ok(Via::Shadow),
        "core" => Ok(Via::Core),
        "profile" => Ok(Via::Profile),
        other => Err(format!("unknown via {other}")),
    }
}
