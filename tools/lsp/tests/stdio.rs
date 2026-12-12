//! End-to-end Language Server Protocol session over the jb-lsp stdio binary.

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};

struct Session {
    child: std::process::Child,
    input: std::process::ChildStdin,
    output: BufReader<std::process::ChildStdout>,
    next_id: i64,
}

impl Session {
    fn open() -> Self {
        let bin = env!("CARGO_BIN_EXE_jb-lsp");
        let mut child = Command::new(bin)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap_or_else(|e| panic!("spawn {bin}: {e}"));
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        Session {
            child,
            input,
            output,
            next_id: 1,
        }
    }

    fn send(&mut self, msg: &Value) {
        let body = serde_json::to_vec(msg).unwrap();
        write!(self.input, "Content-Length: {}\r\n\r\n", body.len()).unwrap();
        self.input.write_all(&body).unwrap();
        self.input.flush().unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        self.recv_id(id)
    }

    fn notify(&mut self, method: &str, params: Value) {
        self.send(&json!({ "jsonrpc": "2.0", "method": method, "params": params }));
    }

    fn recv(&mut self) -> Value {
        let mut len = None;
        loop {
            let mut line = String::new();
            let n = self.output.read_line(&mut line).unwrap();
            assert!(n > 0, "jb-lsp closed stdout");
            let trimmed = line.trim_end_matches(['\r', '\n']);
            if trimmed.is_empty() {
                break;
            }
            if let Some(rest) = trimmed.strip_prefix("Content-Length:") {
                len = rest.trim().parse::<usize>().ok();
            }
        }
        let len = len.expect("Content-Length");
        let mut buf = vec![0u8; len];
        self.output.read_exact(&mut buf).unwrap();
        serde_json::from_slice(&buf).unwrap()
    }

    fn recv_id(&mut self, id: i64) -> Value {
        loop {
            let msg = self.recv();
            if msg.get("method").is_some() && msg.get("id").is_none() {
                continue;
            }
            assert_eq!(msg["id"].as_i64(), Some(id), "{msg}");
            return msg;
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

const SAMPLE: &str = "\
Set count to 0.
Show a \"+\" button. When clicked, add 1 to count.
Remember the password as \"hunter2-secret-value\".
Say the password.
Remember the n as 9223372036854775808.
";

#[test]
fn initialize_open_diagnostics_tokens_action_and_format() {
    let mut lsp = Session::open();
    let init = lsp.request(
        "initialize",
        json!({
            "processId": null,
            "rootUri": null,
            "capabilities": {}
        }),
    );
    let legend = &init["result"]["capabilities"]["semanticTokensProvider"]["legend"]["tokenTypes"];
    assert_eq!(legend, &json!(["stem", "value", "action", "unrecognized"]));
    assert_eq!(
        init["result"]["capabilities"]["codeActionProvider"]["codeActionKinds"][0],
        "quickfix"
    );
    assert_eq!(
        init["result"]["capabilities"]["documentFormattingProvider"],
        true
    );

    lsp.notify("initialized", json!({}));
    let uri = "file:///tmp/sample.jb";
    lsp.notify(
        "textDocument/didOpen",
        json!({
            "textDocument": {
                "uri": uri,
                "languageId": "junebug",
                "version": 1,
                "text": SAMPLE
            }
        }),
    );
    let published = lsp.recv();
    assert_eq!(published["method"], "textDocument/publishDiagnostics");
    let diags = published["params"]["diagnostics"].as_array().unwrap();
    let codes: Vec<&str> = diags.iter().filter_map(|d| d["code"].as_str()).collect();
    assert!(
        codes.contains(&"JB1001"),
        "unknown sentence missing: {codes:?}"
    );
    assert!(
        codes.contains(&"JB4101"),
        "hardcoded secret missing: {codes:?}"
    );
    assert!(codes.contains(&"JB2021"), "secret leak missing: {codes:?}");
    assert!(
        codes.contains(&"JB0004"),
        "integer overflow missing: {codes:?}"
    );
    let unknown = diags
        .iter()
        .find(|d| {
            d["message"]
                .as_str()
                .unwrap_or("")
                .contains("Start with count at 0.")
        })
        .unwrap();
    assert!(unknown["message"]
        .as_str()
        .unwrap()
        .contains("unknown sentence"));

    let tokens = lsp.request(
        "textDocument/semanticTokens/full",
        json!({ "textDocument": { "uri": uri } }),
    );
    let data = tokens["result"]["data"].as_array().unwrap();
    let decoded = decode(data);
    assert!(
        decoded.iter().any(|t| t.0 == "Show" && t.1 == 0),
        "stem Show missing: {decoded:?}"
    );
    assert!(
        decoded
            .iter()
            .any(|t| t.0 == "\"+\"" && t.1 == 1 && t.2 == 1),
        "literal + missing: {decoded:?}"
    );
    assert!(
        decoded.iter().any(|t| t.0 == "When" && t.1 == 2),
        "action When missing: {decoded:?}"
    );
    assert!(
        decoded.iter().any(|t| t.0 == "add" && t.1 == 2),
        "action add missing: {decoded:?}"
    );
    assert!(
        decoded.iter().any(|t| t.0 == "1" && t.1 == 1 && t.2 == 1),
        "literal 1 missing: {decoded:?}"
    );
    assert!(
        decoded.iter().any(|t| t.0 == "Set" && t.1 == 3),
        "unrecognized Set missing: {decoded:?}"
    );

    let actions = lsp.request(
        "textDocument/codeAction",
        json!({
            "textDocument": { "uri": uri },
            "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 16 } },
            "context": { "diagnostics": [] }
        }),
    );
    let list = actions["result"].as_array().unwrap();
    let fix = list
        .iter()
        .find(|a| {
            a["title"]
                .as_str()
                .unwrap_or("")
                .contains("Start with count at 0.")
        })
        .unwrap();
    assert_eq!(fix["kind"], "quickfix");
    assert_eq!(
        fix["edit"]["changes"][uri][0]["newText"],
        "Start with count at 0."
    );

    let formatting = lsp.request(
        "textDocument/formatting",
        json!({
            "textDocument": { "uri": uri },
            "options": { "tabSize": 2, "insertSpaces": true }
        }),
    );
    let edits = formatting["result"].as_array().unwrap();
    let formatted = if edits.is_empty() {
        SAMPLE.to_string()
    } else {
        edits[0]["newText"].as_str().unwrap().to_string()
    };
    assert!(formatted.contains("Set count to 0.\n"), "{formatted}");
    assert!(
        formatted.contains("Show a \"+\" button. When clicked, add 1 to count.\n"),
        "{formatted}"
    );
    assert!(formatted.ends_with('\n'));

    lsp.notify(
        "textDocument/didChange",
        json!({
            "textDocument": { "uri": uri, "version": 2 },
            "contentChanges": [{ "text": "Say \"hello\".\n" }]
        }),
    );
    let again = lsp.recv();
    let codes: Vec<&str> = again["params"]["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|d| d["code"].as_str())
        .collect();
    assert!(
        !codes.contains(&"JB4101"),
        "stale secret diagnostic: {codes:?}"
    );
    assert!(
        !codes.contains(&"JB0004"),
        "stale overflow diagnostic: {codes:?}"
    );
}

/// (text, type index, modifier bits) recovered with the source beside the deltas.
fn decode(data: &[Value]) -> Vec<(String, u32, u32)> {
    let mut line = 0usize;
    let mut start = 0usize;
    let lines: Vec<&str> = SAMPLE.split('\n').collect();
    let mut out = Vec::new();
    let nums: Vec<u32> = data.iter().map(|v| v.as_u64().unwrap() as u32).collect();
    for chunk in nums.chunks(5) {
        let (dline, dstart, len, ty, mods) = (chunk[0], chunk[1], chunk[2], chunk[3], chunk[4]);
        if dline == 0 {
            start += dstart as usize;
        } else {
            line += dline as usize;
            start = dstart as usize;
        }
        let units: Vec<u16> = lines[line]
            .encode_utf16()
            .skip(start)
            .take(len as usize)
            .collect();
        let text = String::from_utf16(&units).unwrap();
        out.push((text, ty, mods));
    }
    out
}
