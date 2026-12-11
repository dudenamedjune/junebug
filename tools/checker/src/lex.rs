//! Indentation lexer. Same decisions as tools/lexer.py.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Lit,
    LName,
    UName,
    Int,
    Float,
    Text,
    TextHead,
    TextMid,
    TextTail,
    Comment,
    Newline,
    Indent,
    Dedent,
    Blank,
}

#[derive(Clone, Debug)]
pub struct Tok {
    pub kind: Kind,
    pub value: String,
    pub line: usize,
    pub col: usize,
}

impl Tok {
    fn new(kind: Kind, value: impl Into<String>, line: usize, col: usize) -> Self {
        Tok { kind, value: value.into(), line, col }
    }
}

#[derive(Debug)]
pub struct LexError {
    pub msg: String,
    pub line: usize,
    pub col: usize,
}

const WORDS: &[&str] = &[
    "and", "as", "be", "else", "export", "fail", "false", "gives", "guard", "has", "if", "in", "is",
    "let", "match", "mod", "not", "nothing", "of", "or", "protocol", "self", "test", "then", "to",
    "true", "try", "type", "use", "where", "with",
];

const PHRASES: &[&str] = &["is one of", "for each", "is not", "or else"];

const SYMBOLS: &[&str] = &[
    "=>", "<=", ">=", "(", ")", "*", "+", ",", "-", ".", "/", ":", "<", ">", "[", "]", "_",
];

pub fn lex(src: &str) -> Result<Vec<Tok>, LexError> {
    let mut lines: Vec<&str> = src.split('\n').collect();
    if lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    let mut toks = Vec::new();
    let mut stack = vec![0usize];
    let mut depth: i32 = 0;
    let mut pending_blank = false;
    let mut first_code_seen = false;
    let mut interp: Vec<i32> = Vec::new();
    let unit = 2usize;
    let mut i = 0;
    while i < lines.len() {
        let raw = lines[i];
        let ln = i + 1;
        if let Some(pos) = raw.find('\t') {
            return Err(LexError { msg: "tabs are not allowed; indent with spaces".into(), line: ln, col: pos + 1 });
        }
        let stripped = raw.trim_matches(' ');
        if stripped.is_empty() {
            if depth == 0 && first_code_seen {
                pending_blank = true;
            }
            i += 1;
            continue;
        }
        let ind = raw.len() - raw.trim_start_matches(' ').len();
        let cont = depth > 0
            || (stripped.starts_with('.') && !stripped.starts_with("..")
                && toks.last().is_some_and(|t: &Tok| t.kind == Kind::Newline));
        if cont && depth == 0 {
            toks.pop();
            if toks.last().is_some_and(|t| t.kind == Kind::Comment) {
                return Err(LexError {
                    msg: "a continuation line cannot follow a trailing comment".into(),
                    line: ln,
                    col: 1,
                });
            }
        }
        if !cont {
            if ind % unit != 0 {
                return Err(LexError {
                    msg: format!("indentation must be a multiple of {unit} space(s)"),
                    line: ln,
                    col: 1,
                });
            }
            if ind > *stack.last().unwrap() {
                if ind != stack.last().unwrap() + unit {
                    return Err(LexError { msg: "indent by exactly one level".into(), line: ln, col: 1 });
                }
                stack.push(ind);
                toks.push(Tok::new(Kind::Indent, "", ln, 1));
            }
            while ind < *stack.last().unwrap() {
                stack.pop();
                toks.push(Tok::new(Kind::Dedent, "", ln, 1));
            }
            if ind != *stack.last().unwrap() {
                return Err(LexError { msg: "dedent does not match any outer level".into(), line: ln, col: 1 });
            }
            if pending_blank {
                toks.push(Tok::new(Kind::Blank, "", ln, 1));
            }
            pending_blank = false;
        }
        first_code_seen = true;
        let s: Vec<char> = raw.chars().collect();
        let mut j = ind;
        while j < s.len() {
            let c = s[j];
            let col = j + 1;
            if c == ' ' {
                j += 1;
                continue;
            }
            if raw[byte_at(raw, j)..].starts_with("--") {
                let mut text = raw[byte_at(raw, j) + 2..].to_string();
                if text.starts_with(' ') {
                    text.remove(0);
                }
                toks.push(Tok::new(Kind::Comment, text, ln, col));
                j = s.len();
                break;
            }
            if c == '"' || (c == '}' && interp.last().is_some_and(|d| *d == 0)) {
                let start_open = c == '"';
                if c == '}' {
                    interp.pop();
                }
                j += 1;
                let mut buf = String::new();
                let mut closed = false;
                while !closed {
                    if j >= s.len() {
                        return Err(LexError { msg: "unterminated text".into(), line: ln, col });
                    }
                    let ch = s[j];
                    if ch == '\\' {
                        let nxt = s.get(j + 1).copied();
                        let esc = match nxt {
                            Some('n') => '\n',
                            Some('t') => '\t',
                            Some('\\') => '\\',
                            Some('"') => '"',
                            Some('{') => '{',
                            Some('}') => '}',
                            Some(other) => {
                                return Err(LexError {
                                    msg: format!("unknown escape \\{other}"),
                                    line: ln,
                                    col: j + 1,
                                });
                            }
                            None => {
                                return Err(LexError { msg: "unknown escape \\".into(), line: ln, col: j + 1 });
                            }
                        };
                        buf.push(esc);
                        j += 2;
                        continue;
                    }
                    if ch == '"' {
                        j += 1;
                        let kind = if start_open { Kind::Text } else { Kind::TextTail };
                        toks.push(Tok::new(kind, buf.clone(), ln, col));
                        closed = true;
                        break;
                    }
                    if ch == '{' {
                        j += 1;
                        interp.push(0);
                        let kind = if start_open { Kind::TextHead } else { Kind::TextMid };
                        toks.push(Tok::new(kind, buf.clone(), ln, col));
                        closed = true;
                        break;
                    }
                    if ch == '}' {
                        return Err(LexError {
                            msg: "write \\} for a literal brace in text".into(),
                            line: ln,
                            col: j + 1,
                        });
                    }
                    buf.push(ch);
                    j += 1;
                }
                continue;
            }
            let rest: String = s[j..].iter().collect();
            if let Some(m) = take_float(&rest) {
                toks.push(Tok::new(Kind::Float, m.clone(), ln, col));
                j += m.chars().count();
                continue;
            }
            if let Some(m) = take_int(&rest) {
                toks.push(Tok::new(Kind::Int, m.clone(), ln, col));
                j += m.chars().count();
                continue;
            }
            if let Some(w) = take_word(&rest) {
                let mut hit = None;
                for p in PHRASES {
                    if rest.starts_with(p) {
                        let after = rest[p.len()..].chars().next();
                        if after.is_none_or(|ch| !ch.is_ascii_alphanumeric()) {
                            hit = Some(*p);
                            break;
                        }
                    }
                }
                if let Some(p) = hit {
                    toks.push(Tok::new(Kind::Lit, p, ln, col));
                    j += p.chars().count();
                    continue;
                }
                if WORDS.contains(&w.as_str()) {
                    toks.push(Tok::new(Kind::Lit, w.clone(), ln, col));
                } else if w.chars().next().is_some_and(|ch| ch.is_uppercase()) {
                    toks.push(Tok::new(Kind::UName, w.clone(), ln, col));
                } else {
                    toks.push(Tok::new(Kind::LName, w.clone(), ln, col));
                }
                j += w.chars().count();
                continue;
            }
            let mut matched = false;
            for sym in SYMBOLS {
                if rest.starts_with(sym) {
                    if *sym == "(" || *sym == "[" {
                        depth += 1;
                    } else if *sym == ")" || *sym == "]" {
                        depth -= 1;
                    }
                    toks.push(Tok::new(Kind::Lit, *sym, ln, col));
                    j += sym.chars().count();
                    matched = true;
                    break;
                }
            }
            if matched {
                continue;
            }
            return Err(LexError { msg: format!("unexpected character {c:?}"), line: ln, col });
        }
        if depth == 0 {
            toks.push(Tok::new(Kind::Newline, "", ln, s.len() + 1));
        }
        i += 1;
    }
    if depth != 0 {
        return Err(LexError { msg: "unclosed bracket at end of file".into(), line: lines.len(), col: 1 });
    }
    while stack.len() > 1 {
        stack.pop();
        toks.push(Tok::new(Kind::Dedent, "", lines.len() + 1, 1));
    }
    Ok(toks)
}

fn byte_at(s: &str, char_idx: usize) -> usize {
    s.char_indices().nth(char_idx).map(|(i, _)| i).unwrap_or(s.len())
}

fn take_float(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if i == 0 || i >= b.len() || b[i] != b'.' {
        return None;
    }
    let mut j = i + 1;
    while j < b.len() && b[j].is_ascii_digit() {
        j += 1;
    }
    if j == i + 1 {
        return None;
    }
    Some(s[..j].to_string())
}

fn take_int(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if i == 0 {
        None
    } else {
        Some(s[..i].to_string())
    }
}

fn take_word(s: &str) -> Option<String> {
    let mut chars = s.chars();
    let first = chars.next()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    let mut out = String::new();
    out.push(first);
    for ch in chars {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
        } else {
            break;
        }
    }
    Some(out)
}

/// Python `repr(float(lexeme))` for the lexer's `[0-9]+.[0-9]+` form.
pub fn py_float(lexeme: &str) -> String {
    let v: f64 = lexeme.parse().unwrap_or(0.0);
    let debug = format!("{v:?}");
    if debug.contains('.') || debug.contains('e') || debug.contains('E') {
        debug
    } else {
        format!("{debug}.0")
    }
}
