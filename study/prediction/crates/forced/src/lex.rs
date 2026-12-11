use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
pub enum Lang {
    Logic,
    View,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tok {
    pub kind: String,
    pub value: String,
}

pub fn keyword_pairs(lang: Lang) -> &'static [(&'static str, &'static str)] {
    match lang {
        Lang::Logic => LOGIC_WORDS,
        Lang::View => VIEW_WORDS,
    }
}

const LOGIC_WORDS: &[(&str, &str)] = &[
            ("a", "A"),
            ("an", "AN"),
            ("the", "THE"),
            ("is", "IS"),
            ("of", "OF"),
            ("one", "ONE"),
            ("with", "WITH"),
            ("or", "OR"),
            ("and", "AND"),
            ("not", "NOT"),
            ("when", "WHEN"),
            ("otherwise", "OTHERWISE"),
            ("whose", "WHOSE"),
            ("contains", "CONTAINS"),
            ("ignoring", "IGNORING"),
            ("case", "CASE"),
            ("by", "BY"),
            ("are", "ARE"),
            ("was", "WAS"),
            ("nothing", "NOTHING"),
            ("blank", "BLANK"),
            ("on", "ON"),
            ("off", "OFF"),
            ("starts", "STARTS"),
            ("from", "FROM"),
            ("keeps", "KEEPS"),
            ("it", "IT"),
            ("that", "THAT"),
            ("as", "AS"),
            ("else", "ELSE"),
            ("for", "FOR"),
            ("some", "SOME"),
            ("at", "AT"),
            ("text", "TEXT"),
            ("yes", "YES"),
            ("no", "NO"),
            ("ok", "OK"),
            ("again", "AGAIN"),
            ("selects", "SELECTS"),
            ("accepted", "ACCEPTED"),
            ("show", "SHOW"),
            ("keep", "KEEP"),
            ("arrives", "ARRIVES"),
            ("fails", "FAILS"),
            ("has", "HAS"),
            ("anything", "ANYTHING"),
            ("fills", "FILLS"),
            ("in", "IN"),
            ("order", "ORDER"),
];

const VIEW_WORDS: &[(&str, &str)] = &[
            ("the", "THE"),
            ("a", "A"),
            ("an", "AN"),
            ("screen", "SCREEN"),
            ("shows", "SHOWS"),
            ("field", "FIELD"),
            ("for", "FOR"),
            ("hinting", "HINTING"),
            ("typing", "TYPING"),
            ("sets", "SETS"),
            ("in", "IN"),
            ("small", "SMALL"),
            ("print", "PRINT"),
            ("as", "AS"),
            ("error", "ERROR"),
            ("label", "LABEL"),
            ("body", "BODY"),
            ("beside", "BESIDE"),
            ("each", "EACH"),
            ("row", "ROW"),
            ("its", "ITS"),
            ("then", "THEN"),
            ("tapping", "TAPPING"),
            ("opens", "OPENS"),
            ("it", "IT"),
            ("button", "BUTTON"),
            ("pressing", "PRESSING"),
            ("submits", "SUBMITS"),
            ("retries", "RETRIES"),
            ("goes", "GOES"),
            ("back", "BACK"),
            ("switch", "SWITCH"),
            ("waiting", "WAITING"),
            ("on", "ON"),
            ("picture", "PICTURE"),
            ("of", "OF"),
            ("described", "DESCRIBED"),
            ("gap", "GAP"),
            ("between", "BETWEEN"),
            ("link", "LINK"),
            ("when", "WHEN"),
            ("otherwise", "OTHERWISE"),
            ("scrolling", "SCROLLING"),
            ("is", "IS"),
            ("rule", "RULE"),
            ("switching", "SWITCHING"),
            ("title", "TITLE"),
            ("line", "LINE"),
];

fn keywords(lang: Lang) -> HashMap<&'static str, &'static str> {
    keyword_pairs(lang).iter().copied().collect()
}

pub fn dictionary(lang: Lang) -> Vec<String> {
    let mut words: Vec<String> = keywords(lang).keys().map(|w| (*w).to_string()).collect();
    words.sort();
    words
}

pub fn lex_complete(lang: Lang, src: &str) -> Result<Vec<Tok>, String> {
    let kw = keywords(lang);
    let numbers = matches!(lang, Lang::Logic);
    let mut lines: Vec<&str> = src.split('\n').collect();
    if lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    let mut stack = vec![0usize];
    let mut out = Vec::new();
    for (index, raw) in lines.iter().enumerate() {
        let line_no = index + 1;
        if raw.contains('\t') {
            return Err(format!("line {line_no}: tabs are not allowed"));
        }
        let stripped = raw.trim();
        if stripped.is_empty() || stripped.starts_with("--") {
            continue;
        }
        let indent = raw.len() - raw.trim_start_matches(' ').len();
        if indent % 2 != 0 {
            return Err(format!("line {line_no}: indentation must be a multiple of 2 spaces"));
        }
        if indent > *stack.last().unwrap() {
            if indent != stack.last().unwrap() + 2 {
                return Err(format!("line {line_no}: indent by exactly one level"));
            }
            stack.push(indent);
            out.push(Tok { kind: "INDENT".into(), value: String::new() });
        }
        while indent < *stack.last().unwrap() {
            stack.pop();
            out.push(Tok { kind: "DEDENT".into(), value: String::new() });
        }
        if indent != *stack.last().unwrap() {
            return Err(format!("line {line_no}: dedent does not match an outer level"));
        }
        let bytes = raw.as_bytes();
        let mut i = indent;
        while i < bytes.len() {
            let ch = bytes[i] as char;
            if ch == ' ' {
                i += 1;
                continue;
            }
            if raw[i..].starts_with("--") {
                break;
            }
            if ch == '"' {
                let rest = &raw[i + 1..];
                let Some(end) = rest.find('"') else {
                    return Err(format!("line {line_no}: unterminated text"));
                };
                out.push(Tok {
                    kind: "STRING".into(),
                    value: rest[..end].to_string(),
                });
                i += end + 2;
                continue;
            }
            if ch == ',' {
                out.push(Tok { kind: "COMMA".into(), value: ",".into() });
                i += 1;
                continue;
            }
            if ch == ':' {
                out.push(Tok { kind: "COLON".into(), value: ":".into() });
                i += 1;
                continue;
            }
            if numbers && ch.is_ascii_digit() {
                let start = i;
                i += 1;
                while i < bytes.len() && (bytes[i] as char).is_ascii_digit() {
                    i += 1;
                }
                out.push(Tok {
                    kind: "NUMBER".into(),
                    value: raw[start..i].to_string(),
                });
                continue;
            }
            if ch.is_ascii_lowercase() {
                let start = i;
                i += 1;
                while i < bytes.len() {
                    let c = bytes[i] as char;
                    if c.is_ascii_lowercase() || c.is_ascii_digit() {
                        i += 1;
                    } else {
                        break;
                    }
                }
                let word = &raw[start..i];
                let kind = kw.get(word).copied().unwrap_or("WORD");
                out.push(Tok { kind: kind.into(), value: word.into() });
                continue;
            }
            return Err(format!("line {line_no}: unexpected {ch:?}"));
        }
        out.push(Tok { kind: "NEWLINE".into(), value: "\n".into() });
    }
    while stack.len() > 1 {
        stack.pop();
        out.push(Tok { kind: "DEDENT".into(), value: String::new() });
    }
    Ok(out)
}

/// Same split as viewlang.split_screen: the view begins at the line
/// `the <name> screen shows`.
pub fn split_screen(src: &str) -> Result<(&str, &str), String> {
    let mut offset = 0;
    for line in src.split_inclusive('\n') {
        let bare = line.trim_end_matches(['\n', '\r']);
        if bare.starts_with("the ") && bare.ends_with(" screen shows") {
            return Ok((&src[..offset], &src[offset..]));
        }
        offset += line.len();
    }
    Err("a screen file needs `the <name> screen shows`".into())
}
