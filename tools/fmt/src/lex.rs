//! Line lexer shared by the v0.3 formatter and the sentence analyzer.
//! Strings keep their source spelling. Comments stay attached to their line.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Word,
    Number,
    String,
    Punct,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tok {
    pub kind: Kind,
    pub text: String,
    pub line: u32,
    pub start: u32,
    pub end: u32,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub indent: usize,
    pub tokens: Vec<Tok>,
    pub comment: Option<String>,
    pub blank: bool,
}

#[derive(Clone, Debug)]
pub struct LexError {
    pub message: String,
    pub line: u32,
    pub col: u32,
}

pub fn split(src: &str) -> Result<Vec<Line>, LexError> {
    let mut out = Vec::new();
    for (idx, raw) in src.split('\n').enumerate() {
        let line_no = idx as u32;
        if idx + 1 == src.split('\n').count() && raw.is_empty() && src.ends_with('\n') {
            break;
        }
        out.push(split_line(raw, line_no)?);
    }
    Ok(out)
}

fn split_line(raw: &str, line: u32) -> Result<Line, LexError> {
    let chars: Vec<char> = raw.chars().collect();
    if let Some(pos) = chars.iter().position(|c| *c == '\t') {
        return Err(LexError {
            message: "tabs are not allowed; indent with spaces".into(),
            line,
            col: pos as u32,
        });
    }
    let mut i = 0;
    while i < chars.len() && chars[i] == ' ' {
        i += 1;
    }
    let indent = i;
    if i == chars.len() {
        return Ok(Line {
            indent: 0,
            tokens: Vec::new(),
            comment: None,
            blank: true,
        });
    }
    let mut tokens = Vec::new();
    let mut comment = None;
    let mut col = indent as u32;
    while i < chars.len() {
        let c = chars[i];
        if c == ' ' {
            i += 1;
            col += 1;
            continue;
        }
        if c == '-' && chars.get(i + 1) == Some(&'-') {
            let body: String = chars[i + 2..].iter().collect();
            let body = if let Some(rest) = body.strip_prefix(' ') {
                rest.to_string()
            } else {
                body
            };
            comment = Some(body);
            break;
        }
        let start = col;
        if c == '"' {
            let (text, next, next_col) = take_string(&chars, i, col, line)?;
            tokens.push(Tok {
                kind: Kind::String,
                text,
                line,
                start,
                end: next_col,
            });
            i = next;
            col = next_col;
            continue;
        }
        if c.is_ascii_digit() {
            let (text, next) = take_number(&chars, i);
            let end = start + text.encode_utf16().count() as u32;
            tokens.push(Tok {
                kind: Kind::Number,
                text,
                line,
                start,
                end,
            });
            i = next;
            col = end;
            continue;
        }
        if c.is_ascii_alphabetic() {
            let (text, next) = take_word(&chars, i);
            let end = start + text.encode_utf16().count() as u32;
            tokens.push(Tok {
                kind: Kind::Word,
                text,
                line,
                start,
                end,
            });
            i = next;
            col = end;
            continue;
        }
        if is_punct(c) {
            let text = c.to_string();
            let end = start + 1;
            tokens.push(Tok {
                kind: Kind::Punct,
                text,
                line,
                start,
                end,
            });
            i += 1;
            col = end;
            continue;
        }
        return Err(LexError {
            message: format!("unexpected character {c:?}"),
            line,
            col: start,
        });
    }
    Ok(Line {
        indent,
        tokens,
        comment,
        blank: false,
    })
}

fn take_string(
    chars: &[char],
    mut i: usize,
    mut col: u32,
    line: u32,
) -> Result<(String, usize, u32), LexError> {
    let mut text = String::from("\"");
    i += 1;
    col += 1;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            let nxt = chars.get(i + 1).copied();
            match nxt {
                Some('n' | 't' | '\\' | '"' | '{' | '}') => {
                    text.push('\\');
                    text.push(nxt.unwrap());
                    i += 2;
                    col += 2;
                }
                Some(other) => {
                    return Err(LexError {
                        message: format!("unknown escape \\{other}"),
                        line,
                        col,
                    });
                }
                None => {
                    return Err(LexError {
                        message: "unknown escape \\".into(),
                        line,
                        col,
                    });
                }
            }
            continue;
        }
        text.push(c);
        i += 1;
        col += utf16_width(c);
        if c == '"' {
            return Ok((text, i, col));
        }
    }
    Err(LexError {
        message: "unterminated text".into(),
        line,
        col,
    })
}

fn take_number(chars: &[char], i: usize) -> (String, usize) {
    let mut j = i;
    while j < chars.len() && chars[j].is_ascii_digit() {
        j += 1;
    }
    if j < chars.len() && chars[j] == '.' && chars.get(j + 1).is_some_and(|c| c.is_ascii_digit()) {
        j += 1;
        while j < chars.len() && chars[j].is_ascii_digit() {
            j += 1;
        }
    }
    (chars[i..j].iter().collect(), j)
}

fn take_word(chars: &[char], i: usize) -> (String, usize) {
    let mut j = i + 1;
    while j < chars.len() && chars[j].is_ascii_alphanumeric() {
        j += 1;
    }
    (chars[i..j].iter().collect(), j)
}

fn is_punct(c: char) -> bool {
    matches!(
        c,
        '.' | ','
            | ':'
            | ';'
            | '+'
            | '-'
            | '*'
            | '/'
            | '<'
            | '>'
            | '='
            | '('
            | ')'
            | '['
            | ']'
            | '{'
            | '}'
            | '!'
            | '?'
    )
}

fn utf16_width(c: char) -> u32 {
    if (c as u32) > 0xFFFF {
        2
    } else {
        1
    }
}

pub fn join_tokens(toks: &[Tok]) -> String {
    let mut out = String::new();
    for (i, t) in toks.iter().enumerate() {
        if i > 0 && space_before(toks, i) {
            out.push(' ');
        }
        out.push_str(&t.text);
    }
    out
}

fn space_before(toks: &[Tok], i: usize) -> bool {
    let prev = &toks[i - 1].text;
    let text = &toks[i].text;
    if matches!(text.as_str(), "." | "," | ":" | ";" | ")" | "]" | "}") {
        return false;
    }
    if matches!(prev.as_str(), "(" | "[" | "{") {
        return false;
    }
    true
}

pub fn opens_block(line: &Line) -> bool {
    line.tokens.last().is_some_and(|t| t.text == ":")
}
