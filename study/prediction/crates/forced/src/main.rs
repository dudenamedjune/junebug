mod earley;
mod gbnf;
mod lex;
mod prefix;
mod tsx;

use std::fs;
use std::path::PathBuf;

use earley::load_and_analyze;
use lex::{dictionary, lex_complete, split_screen, Lang};
use prefix::{Cursor, Grammars};

fn main() {
    if let Err(err) = run() {
        eprintln!("forced: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let cmd = args.next().ok_or("usage: forced <gbnf|tsx|words|lex|mask>")?;
    match cmd.as_str() {
        "gbnf" => cmd_gbnf(&mut args),
        "tsx" => cmd_tsx(&mut args),
        "words" => {
            let mut words = dictionary(Lang::Logic);
            for word in dictionary(Lang::View) {
                if !words.contains(&word) {
                    words.push(word);
                }
            }
            words.sort();
            println!("{}", serde_json::to_string_pretty(&words).unwrap());
            Ok(())
        }
        "lex" => cmd_lex(&mut args),
        "mask" => cmd_mask(&mut args),
        other => Err(format!("unknown command {other}")),
    }
}

fn flag(args: &mut impl Iterator<Item = String>, name: &str) -> Result<String, String> {
    let value = args.next().ok_or_else(|| format!("missing value for {name}"))?;
    if value.starts_with("--") {
        return Err(format!("missing value for {name}"));
    }
    Ok(value)
}

fn take_flags(args: &mut impl Iterator<Item = String>) -> Result<(PathBuf, PathBuf, Option<PathBuf>), String> {
    let mut gbnf = None;
    let mut tokens = None;
    let mut out = None;
    let mut pending: Option<String> = None;
    for arg in args {
        if let Some(flag) = pending.take() {
            match flag.as_str() {
                "--gbnf" => gbnf = Some(PathBuf::from(arg)),
                "--tokens" => tokens = Some(PathBuf::from(arg)),
                "--out" => out = Some(PathBuf::from(arg)),
                _ => return Err(flag),
            }
        } else if arg == "--gbnf" || arg == "--tokens" || arg == "--out" {
            pending = Some(arg);
        } else {
            return Err(format!("unexpected {arg}"));
        }
    }
    Ok((
        gbnf.ok_or("--gbnf")?,
        tokens.ok_or("--tokens")?,
        out,
    ))
}

fn cmd_gbnf(args: &mut impl Iterator<Item = String>) -> Result<(), String> {
    let (gbnf_path, tokens_path, out) = take_flags(args)?;
    let gbnf = fs::read_to_string(&gbnf_path).map_err(|e| e.to_string())?;
    let raw = fs::read_to_string(&tokens_path).map_err(|e| e.to_string())?;
    let tokens = parse_token_file(&raw)?;
    let analysis = load_and_analyze(&gbnf, &tokens)?;
    let body = serde_json::json!({
        "grammar": gbnf_path.display().to_string(),
        "parsed": analysis.parsed,
        "tokens": analysis.tokens,
        "forced": analysis.forced,
        "fraction": analysis.fraction,
        "positions": analysis.positions.iter().map(|p| serde_json::json!({
            "token": p.token,
            "n_options": p.n_options,
            "options": p.options,
            "eof": p.eof,
            "forced": p.forced,
        })).collect::<Vec<_>>(),
    });
    write_json(out, &body)
}

fn cmd_tsx(args: &mut impl Iterator<Item = String>) -> Result<(), String> {
    let mut file = None;
    let mut out = None;
    let mut pending: Option<String> = None;
    for arg in args {
        if let Some(flag) = pending.take() {
            match flag.as_str() {
                "--file" => file = Some(arg),
                "--out" => out = Some(PathBuf::from(arg)),
                _ => return Err(flag),
            }
        } else if arg == "--file" || arg == "--out" {
            pending = Some(arg);
        } else {
            return Err(format!("unexpected {arg}"));
        }
    }
    let file = file.ok_or("--file")?;
    let src = fs::read_to_string(&file).map_err(|e| e.to_string())?;
    let analysis = tsx::analyze_tsx(&src)?;
    let body = serde_json::json!({
        "file": file,
        "parser": "tree-sitter-typescript TSX",
        "parsed": analysis.parsed,
        "error": analysis.error,
        "tokens": analysis.tokens,
        "forced": analysis.forced,
        "fraction": analysis.fraction,
        "syntax_forced": analysis.syntax_forced,
        "syntax_fraction": analysis.syntax_fraction,
        "leaves": analysis.leaves.iter().map(|leaf| serde_json::json!({
            "text": leaf.text,
            "kind": leaf.kind,
            "n_options": leaf.n_options,
            "n_syntax": leaf.n_syntax,
            "options": leaf.options,
            "forced": leaf.forced,
            "syntax_forced": leaf.syntax_forced,
            "row": leaf.row,
            "column": leaf.column,
        })).collect::<Vec<_>>(),
    });
    write_json(out, &body)
}

fn cmd_mask(args: &mut impl Iterator<Item = String>) -> Result<(), String> {
    let mut logic = None;
    let mut view = None;
    let mut text_path = None;
    let mut vocab_path = None;
    let mut out = None;
    let mut pending: Option<String> = None;
    for arg in args {
        if let Some(flag) = pending.take() {
            match flag.as_str() {
                "--logic" => logic = Some(arg),
                "--view" => view = Some(arg),
                "--text" => text_path = Some(arg),
                "--vocab" => vocab_path = Some(arg),
                "--out" => out = Some(PathBuf::from(arg)),
                _ => return Err(flag),
            }
        } else if arg == "--logic" || arg == "--view" || arg == "--text" || arg == "--vocab" || arg == "--out" {
            pending = Some(arg);
        } else {
            return Err(format!("unexpected {arg}"));
        }
    }
    let logic = logic.ok_or("--logic")?;
    let view = view.ok_or("--view")?;
    let text_path = text_path.ok_or("--text")?;
    let vocab_path = vocab_path.ok_or("--vocab")?;
    let out = out.ok_or("--out")?;
    let grammars = Grammars::load(
        &fs::read_to_string(&logic).map_err(|e| e.to_string())?,
        &fs::read_to_string(&view).map_err(|e| e.to_string())?,
    )?;
    let text = fs::read_to_string(&text_path).map_err(|e| e.to_string())?;
    let raw = fs::read_to_string(&vocab_path).map_err(|e| e.to_string())?;
    let value: serde_json::Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let list = value
        .get("pieces")
        .and_then(|v| v.as_array())
        .or_else(|| value.as_array())
        .ok_or("vocab must be a JSON array or {pieces: []}")?;
    let pieces: Vec<String> = list
        .iter()
        .map(|item| item.as_str().unwrap_or("").to_string())
        .collect();
    let cursor = Cursor::new(&grammars, &text)?;
    let bytes = cursor.mask(&pieces);
    let allowed = bytes.iter().map(|b| b.count_ones()).sum::<u32>();
    fs::write(&out, bytes).map_err(|e| e.to_string())?;
    println!(
        "{}",
        serde_json::json!({
            "pieces": pieces.len(),
            "allowed": allowed,
            "can_end": cursor.can_end(),
            "jump": cursor.jump(),
        })
    );
    Ok(())
}

fn cmd_lex(args: &mut impl Iterator<Item = String>) -> Result<(), String> {
    let lang = flag(args, "lang")?;
    let file = flag(args, "file")?;
    if args.next().is_some() {
        return Err("lex takes <logic|view|screen> <file>".into());
    }
    // The CLI is `forced lex logic file`. flag() consumed them positionally
    // only if they were passed as the next args. Re-read: we used flag() which
    // just takes the next positional. Good.
    let src = fs::read_to_string(&file).map_err(|e| e.to_string())?;
    let body = match lang.as_str() {
        "logic" => serde_json::to_value(pack(&lex_complete(Lang::Logic, &src)?)).unwrap(),
        "view" => serde_json::to_value(pack(&lex_complete(Lang::View, &src)?)).unwrap(),
        "screen" => {
            let (logic, view) = split_screen(&src)?;
            serde_json::json!({
                "logic": pack(&lex_complete(Lang::Logic, logic)?),
                "view": pack(&lex_complete(Lang::View, view)?),
            })
        }
        other => return Err(format!("unknown lang {other}")),
    };
    println!("{body}");
    Ok(())
}

fn pack(toks: &[lex::Tok]) -> Vec<serde_json::Value> {
    toks.iter()
        .map(|t| serde_json::json!({"t": t.kind, "v": t.value}))
        .collect()
}

fn parse_token_file(raw: &str) -> Result<Vec<String>, String> {
    let value: serde_json::Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let list = value.as_array().ok_or("tokens file must be a JSON array")?;
    let mut out = Vec::new();
    for item in list {
        if let Some(s) = item.as_str() {
            out.push(s.to_string());
        } else if let Some(t) = item.get("t").and_then(|v| v.as_str()) {
            out.push(t.to_string());
        } else if let Some(t) = item.get("type").and_then(|v| v.as_str()) {
            out.push(t.to_string());
        } else {
            return Err("token entry must be a string or an object with t".into());
        }
    }
    Ok(out)
}

fn write_json(out: Option<PathBuf>, body: &serde_json::Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(body).unwrap() + "\n";
    if let Some(path) = out {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }
        fs::write(path, text).map_err(|e| e.to_string())
    } else {
        print!("{text}");
        Ok(())
    }
}
