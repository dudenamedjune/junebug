//! `jb-lsp` speaks Language Server Protocol over stdin and stdout.
//! Diagnostics, quick fixes, semantic tokens, and formatting all come from `jb-fmt`.

use jb_fmt::{
    analyze, format_source, Class, Diagnostic, Report, SemToken, TOKEN_MODIFIERS, TOKEN_TYPES,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{self, BufRead, Write};
use std::process::exit;

fn main() {
    if let Err(e) = serve(io::stdin().lock(), io::stdout()) {
        eprintln!("jb-lsp: {e}");
        exit(1);
    }
}

fn serve(input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let mut input = input;
    let mut docs: HashMap<String, String> = HashMap::new();
    let mut shutdown = false;
    loop {
        let msg = match read_msg(&mut input) {
            Ok(msg) => msg,
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(()),
            Err(e) => return Err(e),
        };
        if msg.get("id").is_none() && msg.get("method").is_none() {
            continue;
        }
        let method = msg["method"].as_str().unwrap_or("").to_string();
        let id = msg.get("id").cloned();
        if method == "exit" {
            exit(if shutdown { 0 } else { 1 });
        }
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        match method.as_str() {
            "initialize" => {
                reply(&mut output, id, initialize_result())?;
            }
            "initialized" => {}
            "shutdown" => {
                shutdown = true;
                reply(&mut output, id, Value::Null)?;
            }
            "textDocument/didOpen" => {
                if let Some((uri, text)) = document_text(&params, "textDocument") {
                    docs.insert(uri.clone(), text);
                    publish(
                        &mut output,
                        &uri,
                        docs.get(&uri).map(String::as_str).unwrap_or(""),
                    )?;
                }
            }
            "textDocument/didChange" => {
                let uri = params["textDocument"]["uri"]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
                let mut text = docs.get(&uri).cloned().unwrap_or_default();
                if let Some(changes) = params["contentChanges"].as_array() {
                    for change in changes {
                        text = apply_change(&text, change);
                    }
                }
                docs.insert(uri.clone(), text);
                publish(
                    &mut output,
                    &uri,
                    docs.get(&uri).map(String::as_str).unwrap_or(""),
                )?;
            }
            "textDocument/didSave" => {
                let uri = params["textDocument"]["uri"]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
                if let Some(text) = params["text"].as_str() {
                    docs.insert(uri.clone(), text.to_string());
                }
                publish(
                    &mut output,
                    &uri,
                    docs.get(&uri).map(String::as_str).unwrap_or(""),
                )?;
            }
            "textDocument/didClose" => {
                let uri = params["textDocument"]["uri"].as_str().unwrap_or("");
                docs.remove(uri);
            }
            "textDocument/semanticTokens/full" => {
                let uri = params["textDocument"]["uri"].as_str().unwrap_or("");
                let text = docs.get(uri).map(String::as_str).unwrap_or("");
                let report = analyze(text);
                reply(
                    &mut output,
                    id,
                    json!({ "data": encode_tokens(&report.tokens) }),
                )?;
            }
            "textDocument/codeAction" => {
                let uri = params["textDocument"]["uri"].as_str().unwrap_or("");
                let text = docs.get(uri).map(String::as_str).unwrap_or("");
                let report = analyze(text);
                reply(
                    &mut output,
                    id,
                    code_actions(uri, &report, &params["range"]),
                )?;
            }
            "textDocument/formatting" => {
                let uri = params["textDocument"]["uri"].as_str().unwrap_or("");
                let text = docs.get(uri).map(String::as_str).unwrap_or("");
                match format_source(text) {
                    Ok(formatted) if formatted == text => reply(&mut output, id, json!([]))?,
                    Ok(formatted) => reply(&mut output, id, json!([edit_all(text, &formatted)]))?,
                    Err(e) => error(
                        &mut output,
                        id,
                        -32603,
                        &format!("{}: {}", e.code, e.message),
                    )?,
                }
            }
            other => {
                if id.is_some() {
                    error(
                        &mut output,
                        id,
                        -32601,
                        &format!("method not found: {other}"),
                    )?;
                }
            }
        }
    }
}

fn initialize_result() -> Value {
    json!({
        "capabilities": {
            "textDocumentSync": {
                "openClose": true,
                "change": 1,
                "save": { "includeText": true }
            },
            "documentFormattingProvider": true,
            "codeActionProvider": { "codeActionKinds": ["quickfix"] },
            "semanticTokensProvider": {
                "legend": {
                    "tokenTypes": TOKEN_TYPES,
                    "tokenModifiers": TOKEN_MODIFIERS
                },
                "full": true
            }
        },
        "serverInfo": { "name": "jb-lsp", "version": "0.3.0" }
    })
}

fn publish(output: &mut impl Write, uri: &str, text: &str) -> io::Result<()> {
    let report = analyze(text);
    let diagnostics: Vec<Value> = report.diagnostics.iter().map(diagnostic_json).collect();
    notify(
        output,
        "textDocument/publishDiagnostics",
        json!({ "uri": uri, "diagnostics": diagnostics }),
    )
}

fn diagnostic_json(d: &Diagnostic) -> Value {
    json!({
        "range": span(d.line, d.start, d.end_line, d.end),
        "severity": 1,
        "code": d.code,
        "source": "jb-lsp",
        "message": d.message
    })
}

fn code_actions(uri: &str, report: &Report, range: &Value) -> Value {
    let actions: Vec<Value> = report
        .diagnostics
        .iter()
        .filter(|d| d.fix_text.is_some() && overlaps(d, range))
        .map(|d| {
            json!({
                "title": d.fix_title.clone().unwrap_or_else(|| "Apply fix".into()),
                "kind": "quickfix",
                "edit": {
                    "changes": {
                        uri: [{
                            "range": span(d.line, d.start, d.end_line, d.end),
                            "newText": d.fix_text.clone().unwrap_or_default()
                        }]
                    }
                }
            })
        })
        .collect();
    Value::Array(actions)
}

fn overlaps(d: &Diagnostic, range: &Value) -> bool {
    if range.is_null() || !range.is_object() {
        return true;
    }
    let start = pos_key(range, "start");
    let end = pos_key(range, "end");
    let d0 = (d.line, d.start);
    let d1 = (d.end_line, d.end);
    d0 < end && start < d1
}

fn pos_key(range: &Value, key: &str) -> (u32, u32) {
    let pos = &range[key];
    (
        pos["line"].as_u64().unwrap_or(0) as u32,
        pos["character"].as_u64().unwrap_or(0) as u32,
    )
}

fn encode_tokens(tokens: &[SemToken]) -> Vec<u32> {
    let mut ordered = tokens.to_vec();
    ordered.sort_by_key(|t| (t.line, t.start, t.length));
    let mut out = Vec::new();
    let mut prev_line = 0u32;
    let mut prev_start = 0u32;
    for t in ordered {
        if t.length == 0 {
            continue;
        }
        let delta_line = t.line.saturating_sub(prev_line);
        let delta_start = if delta_line == 0 {
            t.start.saturating_sub(prev_start)
        } else {
            t.start
        };
        out.extend([
            delta_line,
            delta_start,
            t.length,
            class_index(t.class),
            t.modifiers,
        ]);
        prev_line = t.line;
        prev_start = t.start;
    }
    out
}

fn class_index(class: Class) -> u32 {
    match class {
        Class::Stem => 0,
        Class::Value => 1,
        Class::Action => 2,
        Class::Unrecognized => 3,
    }
}

fn edit_all(before: &str, after: &str) -> Value {
    json!({
        "range": full_range(before),
        "newText": after
    })
}

fn full_range(text: &str) -> Value {
    let newline_count = text.bytes().filter(|b| *b == b'\n').count() as u32;
    let last = text.rsplit('\n').next().unwrap_or("");
    let (line, character) = if text.ends_with('\n') {
        (newline_count, 0)
    } else {
        (newline_count, last.encode_utf16().count() as u32)
    };
    span(0, 0, line, character)
}

fn span(line: u32, start: u32, end_line: u32, end: u32) -> Value {
    json!({
        "start": { "line": line, "character": start },
        "end": { "line": end_line, "character": end }
    })
}

fn document_text(params: &Value, key: &str) -> Option<(String, String)> {
    let doc = &params[key];
    Some((
        doc["uri"].as_str()?.to_string(),
        doc["text"].as_str()?.to_string(),
    ))
}

fn apply_change(text: &str, change: &Value) -> String {
    let Some(insert) = change["text"].as_str() else {
        return text.to_string();
    };
    let Some(range) = change.get("range").filter(|r| r.is_object()) else {
        return insert.to_string();
    };
    let start = pos_key(range, "start");
    let end = pos_key(range, "end");
    let a = position_to_byte(text, start.0, start.1);
    let b = position_to_byte(text, end.0, end.1);
    let mut out = String::new();
    out.push_str(&text[..a.min(text.len())]);
    out.push_str(insert);
    out.push_str(&text[b.min(text.len())..]);
    out
}

fn position_to_byte(text: &str, line: u32, character: u32) -> usize {
    let mut rest = text;
    for _ in 0..line {
        if let Some(i) = rest.find('\n') {
            rest = &rest[i + 1..];
        } else {
            return text.len();
        }
    }
    let prefix = text.len() - rest.len();
    let mut utf16 = 0u32;
    for (byte, ch) in rest.char_indices() {
        if utf16 >= character {
            return prefix + byte;
        }
        utf16 += if (ch as u32) > 0xFFFF { 2 } else { 1 };
    }
    prefix + rest.len()
}

fn reply(output: &mut impl Write, id: Option<Value>, result: Value) -> io::Result<()> {
    write_msg(
        output,
        &json!({ "jsonrpc": "2.0", "id": id.unwrap_or(Value::Null), "result": result }),
    )
}

fn error(output: &mut impl Write, id: Option<Value>, code: i32, message: &str) -> io::Result<()> {
    write_msg(
        output,
        &json!({ "jsonrpc": "2.0", "id": id.unwrap_or(Value::Null), "error": { "code": code, "message": message } }),
    )
}

fn notify(output: &mut impl Write, method: &str, params: Value) -> io::Result<()> {
    write_msg(
        output,
        &json!({ "jsonrpc": "2.0", "method": method, "params": params }),
    )
}

fn write_msg(output: &mut impl Write, msg: &Value) -> io::Result<()> {
    let body = serde_json::to_vec(msg)?;
    write!(output, "Content-Length: {}\r\n\r\n", body.len())?;
    output.write_all(&body)?;
    output.flush()
}

fn read_msg(input: &mut impl BufRead) -> io::Result<Value> {
    let mut len = None;
    loop {
        let mut line = String::new();
        let n = input.read_line(&mut line)?;
        if n == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "eof"));
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some(rest) = trimmed.strip_prefix("Content-Length:") {
            len = rest.trim().parse::<usize>().ok();
        }
    }
    let len =
        len.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing Content-Length"))?;
    let mut buf = vec![0u8; len];
    input.read_exact(&mut buf)?;
    serde_json::from_slice(&buf).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}
