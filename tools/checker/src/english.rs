//! Controlled English (v0.3). A capital first word selects the file.
//! Sentences lower to the v0.2 tree by reprinting that tree's source.
#![allow(dead_code)]

use crate::parse::ParseError;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Paint {
    None,
    Stem,
    Lit,
    Name,
    Action,
}

impl Paint {
    fn class(self) -> &'static str {
        match self {
            Paint::Stem => "stem",
            Paint::Lit | Paint::Name => "value",
            Paint::Action => "action",
            Paint::None => "unrecognized",
        }
    }
    fn role(self) -> Option<&'static str> {
        match self {
            Paint::Lit => Some("literal"),
            Paint::Name => Some("name"),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct HiLite {
    pub line: usize,
    pub col: usize,
    pub text: String,
    pub class: &'static str,
    pub role: Option<&'static str>,
}

#[derive(Clone, Debug)]
struct Tok {
    kind: Kind,
    text: String,
    line: usize,
    col: usize,
    paint: Paint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Word,
    Phrase,
    Str,
    Int,
    Float,
    Dot,
    Colon,
    Comma,
}

#[derive(Clone, Debug)]
struct Line {
    no: usize,
    indent: usize,
    toks: Vec<Tok>,
}

fn perr(line: usize, col: usize, code: &str, msg: impl Into<String>) -> ParseError {
    ParseError { msg: msg.into(), line, col, code: code.into(), hint: None, edit: None }
}

fn hint_err(line: usize, col: usize, sentence: &str) -> ParseError {
    let msg = format!("Did you mean: \"{sentence}\"?");
    ParseError { msg: msg.clone(), line, col, code: "JB1001".into(), hint: Some(msg), edit: None }
}

const PHRASES: &[&str] = &[
    "the whole number in",
    "an empty list of",
    "a whole number",
    "an empty table",
    "highest first",
    "lowest first",
    "is less than",
    "is more than",
    "is not empty",
    "as the title",
    "a table of",
    "a group of",
    "is at least",
    "answer with",
    "followed by",
    "joined with",
    "starts with",
    "a new line",
    "is at most",
    "applied to",
    "one by one",
    "changed to",
    "ordered by",
    "yes or no",
    "a list of",
    "a decimal",
    "is one of",
    "is empty",
    "shown to",
    "split on",
    "or else",
    "is not",
];

fn phrase_at(s: &str) -> Option<&'static str> {
    let mut best: Option<&str> = None;
    for p in PHRASES {
        if s.starts_with(p) {
            let rest = &s[p.len()..];
            let ok = rest.chars().next().map(|c| !c.is_ascii_alphanumeric()).unwrap_or(true);
            if ok && best.map(|b| p.len() > b.len()).unwrap_or(true) {
                best = Some(*p);
            }
        }
    }
    best
}

fn secret_literal(s: &str) -> bool {
    if s.chars().any(|c| c.is_whitespace()) {
        return false;
    }
    const PREFIXES: &[&str] = &[
        "sk-ant-", "sk-live-", "sk_live_", "sk_live", "sk_test_", "sk_test", "sk-", "github_pat_",
        "ghp_", "glpat-", "xoxb-", "xoxp-", "xoxa-", "AKIA", "AIza", "-----BEGIN",
    ];
    for p in PREFIXES {
        if let Some(rest) = s.strip_prefix(p) {
            if rest.len() >= 8 {
                return true;
            }
        }
    }
    if s.len() >= 32 && s.chars().all(|c| c.is_ascii_hexdigit()) {
        return true;
    }
    if s.len() >= 32 && entropy(s) >= 3.5 && mixed_classes(s) {
        return true;
    }
    false
}

fn entropy(s: &str) -> f64 {
    if s.is_empty() {
        return 0.0;
    }
    let mut counts = [0u32; 256];
    for b in s.bytes() {
        counts[b as usize] += 1;
    }
    let n = s.len() as f64;
    let mut h = 0.0;
    for c in counts {
        if c > 0 {
            let p = c as f64 / n;
            h -= p * p.log2();
        }
    }
    h
}

fn mixed_classes(s: &str) -> bool {
    let (mut up, mut lo, mut di) = (false, false, false);
    for c in s.chars() {
        if c.is_ascii_uppercase() {
            up = true;
        } else if c.is_ascii_lowercase() {
            lo = true;
        } else if c.is_ascii_digit() {
            di = true;
        }
    }
    [up, lo, di].iter().filter(|b| **b).count() >= 2
}

fn lex_lines(src: &str) -> Result<Vec<Line>, ParseError> {
    let mut lines = Vec::new();
    for (idx, raw) in src.lines().enumerate() {
        let no = idx + 1;
        if let Some(pos) = raw.find('\t') {
            return Err(perr(no, pos + 1, "JB0001", "tabs are not allowed; indent with spaces"));
        }
        let indent = raw.len() - raw.trim_start_matches(' ').len();
        let body = raw.trim();
        if body.is_empty() {
            continue;
        }
        if body.starts_with("--") {
            let mut text = body[2..].to_string();
            if text.starts_with(' ') {
                text.remove(0);
            }
            lines.push(Line {
                no,
                indent,
                toks: vec![Tok { kind: Kind::Word, text: format!("--{text}"), line: no, col: indent + 1, paint: Paint::None }],
            });
            // comment marker stored as a single word token starting with --
            // rewritten below: use a dedicated comment by kind Word text starting --
            continue;
        }
        if indent % 2 != 0 {
            return Err(perr(no, 1, "JB0001", "indent by 2 spaces"));
        }
        let mut toks = Vec::new();
        let chars: Vec<char> = raw.chars().collect();
        let mut j = indent;
        while j < chars.len() {
            let c = chars[j];
            let col = j + 1;
            if c == ' ' {
                j += 1;
                continue;
            }
            if raw[byte_at(raw, j)..].starts_with("--") {
                break;
            }
            if c == '"' {
                j += 1;
                let mut buf = String::new();
                let mut closed = false;
                while j < chars.len() {
                    let ch = chars[j];
                    if ch == '\\' {
                        let n = chars.get(j + 1).copied();
                        match n {
                            Some('n') => buf.push('\n'),
                            Some('t') => buf.push('\t'),
                            Some('\\') => buf.push('\\'),
                            Some('"') => buf.push('"'),
                            Some(o) => {
                                buf.push('\\');
                                buf.push(o);
                            }
                            None => break,
                        }
                        j += 2;
                        continue;
                    }
                    if ch == '"' {
                        closed = true;
                        j += 1;
                        break;
                    }
                    buf.push(ch);
                    j += 1;
                }
                if !closed {
                    return Err(perr(no, col, "JB0001", "unterminated text"));
                }
                if secret_literal(&buf) {
                    return Err(perr(no, col, "JB4101", "this quoted text is a secret literal"));
                }
                toks.push(Tok { kind: Kind::Str, text: buf, line: no, col, paint: Paint::None });
                continue;
            }
            if c.is_ascii_digit() {
                let start = j;
                while j < chars.len() && chars[j].is_ascii_digit() {
                    j += 1;
                }
                if j < chars.len() && chars[j] == '.' && chars.get(j + 1).is_some_and(|d| d.is_ascii_digit()) {
                    j += 1;
                    while j < chars.len() && chars[j].is_ascii_digit() {
                        j += 1;
                    }
                    let text: String = chars[start..j].iter().collect();
                    toks.push(Tok { kind: Kind::Float, text, line: no, col, paint: Paint::None });
                } else {
                    let text: String = chars[start..j].iter().collect();
                    toks.push(Tok { kind: Kind::Int, text, line: no, col, paint: Paint::None });
                }
                continue;
            }
            if c.is_ascii_alphabetic() {
                let rest: String = chars[j..].iter().collect();
                if let Some(p) = phrase_at(&rest) {
                    toks.push(Tok { kind: Kind::Phrase, text: p.to_string(), line: no, col, paint: Paint::None });
                    j += p.len();
                    continue;
                }
                let start = j;
                while j < chars.len() && chars[j].is_ascii_alphanumeric() {
                    j += 1;
                }
                let text: String = chars[start..j].iter().collect();
                toks.push(Tok { kind: Kind::Word, text, line: no, col, paint: Paint::None });
                continue;
            }
            let kind = match c {
                '.' => Kind::Dot,
                ':' => Kind::Colon,
                ',' => Kind::Comma,
                _ => return Err(perr(no, col, "JB0001", format!("unexpected character {c}"))),
            };
            toks.push(Tok { kind, text: c.to_string(), line: no, col, paint: Paint::None });
            j += 1;
        }
        if !toks.is_empty() {
            lines.push(Line { no, indent, toks });
        }
    }
    // comments were pushed as fake lines then `continue` before indent check.
    // Rebuild comments properly: the loop above `continue`s after pushing a comment line
    // whose token text is `--{text}` but the comment branch pushes and continues
    // BEFORE the indent check. That path is correct. However the comment token
    // uses kind Word. Mark comments by text prefix. Good.
    Ok(lines)
}

fn fix_comments(src: &str, mut lines: Vec<Line>) -> Vec<Line> {
    // The comment branch already pushed lines. Nothing to fix if text starts with --.
    let _ = src;
    lines.retain(|l| !(l.toks.len() == 1 && l.toks[0].text.starts_with("--") && l.toks[0].text == "--"));
    lines
}

fn byte_at(s: &str, char_idx: usize) -> usize {
    s.char_indices().nth(char_idx).map(|(i, _)| i).unwrap_or(s.len())
}

// The comment path above is messy. Re-lex comments cleanly in lex_lines by
// storing them as lines whose first token text starts with "--" and kind Word.
// parse skips those lines as comments. See take_comment.

fn camel(words: &[String]) -> String {
    let mut it = words.iter();
    let Some(first) = it.next() else { return String::new() };
    let mut s = first.to_ascii_lowercase();
    for w in it {
        s.push_str(&pascal_word(w));
    }
    s
}

fn pascal(words: &[String]) -> String {
    words.iter().map(|w| pascal_word(w)).collect()
}

fn pascal_word(w: &str) -> String {
    let mut c = w.chars();
    match c.next() {
        Some(f) => f.to_ascii_uppercase().to_string() + &c.as_str().to_ascii_lowercase(),
        None => String::new(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Type {
    Named(String),
    List(Box<Type>),
    Or(Box<Type>, Box<Type>),
    Nothing,
    Map(Box<Type>, Box<Type>),
}

#[derive(Clone, Debug)]
enum Expr {
    Str(String),
    Int(String),
    Float(String),
    Yes,
    No,
    Nothing,
    NewLine,
    EmptyTable,
    Name(Vec<String>),
    Field(Box<Expr>, String),
    Call(String, Vec<Expr>),
    TryCall(String, Box<Expr>),
    Bin(String, Box<Expr>, Box<Expr>),
    Cmp(String, Box<Expr>, Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
    Neg(Box<Expr>),
    OrElse(Box<Expr>, Box<Expr>),
    Followed(Vec<Expr>),
    When { yes: Box<Expr>, cond: Box<Expr>, no: Box<Expr> },
    List(Vec<Expr>),
    Construct { name: Vec<String>, fields: Vec<(String, Expr)> },
    With { obj: Box<Expr>, fields: Vec<(String, Expr)> },
    Words(Box<Expr>),
    Lines(Box<Expr>),
    Entries(Box<Expr>),
    CountOf(Box<Expr>),
    Last(Box<Expr>),
    Trimmed(Box<Expr>),
    Item { index: Box<Expr>, of: Box<Expr> },
    ParseInt(Box<Expr>),
    Split(Box<Expr>, Box<Expr>),
    Joined(Box<Expr>, Box<Expr>),
    Shown(Box<Expr>, String),
    Starts(Box<Expr>, Box<Expr>),
    IsEmpty(Box<Expr>, bool),
    Scan { list: Box<Expr>, start: Box<Expr>, verb: String },
    Ordered(Box<Expr>, Box<Expr>),
}

#[derive(Clone, Debug)]
enum Stmt {
    Say(Expr),
    Remember(String, Expr),
    Answer(Expr),
    Stop(Expr),
    Add(Expr, String),
    Sub(Expr, String),
    Change(String, Expr),
    If { cond: Expr, then: Vec<Stmt>, otherwise: Option<Vec<Stmt>> },
    For { name: String, iter: Expr, body: Vec<Stmt> },
    Look { expr: Expr, arms: Vec<Arm> },
    From(Pipe),
    Load { kind: String, vault: String },
    Comment(String),
}

#[derive(Clone, Debug)]
struct Arm {
    pat: Pat,
    body: Vec<Stmt>,
}

#[derive(Clone, Debug)]
enum Pat {
    Case { name: String, fields: Vec<String> },
    Works,
    Fails,
    Nothing,
}

#[derive(Clone, Debug)]
struct Pipe {
    source: Expr,
    steps: Vec<Step>,
    result: Option<String>,
}

#[derive(Clone, Debug)]
enum Step {
    Number(String),
    Keep { name: String, cond: Expr },
    Count { name: String, table: String },
    Order { expr: Expr, highest: bool },
    Write { name: String, expr: Expr },
    Try { verb: String, args: Vec<(String, Expr)> },
    Call(String),
}

#[derive(Clone, Debug)]
struct Field {
    name: String,
    ty: Type,
}

#[derive(Clone, Debug)]
struct Case {
    name: Vec<String>,
    fields: Vec<Field>,
}

#[derive(Clone, Debug)]
struct Func {
    name: String,
    params: Vec<(String, Type)>,
    ret: Option<Type>,
    body: Vec<Stmt>,
}

#[derive(Clone, Debug)]
enum Item {
    Comment(String),
    Enum { name: String, cases: Vec<Case> },
    Struct { name: String, proto: Option<String>, fields: Vec<Field>, derived: Vec<(String, Expr)> },
    Protocol { name: String, fields: Vec<(String, Type)>, methods: Vec<Func> },
    Func(Func),
    Stmt(Stmt),
    Screen(Screen),
}

#[derive(Clone, Debug)]
struct Screen {
    name: String,
    fields: Vec<(String, Expr)>,
    shows: Vec<Show>,
}

#[derive(Clone, Debug)]
enum Show {
    Title(Expr),
    Button { label: String, click: Option<Click> },
}

#[derive(Clone, Debug)]
enum Click {
    Add { amount: Expr, field: String },
    Sub { amount: Expr, field: String },
    Change { field: String, value: Expr },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NKind {
    Struct,
    Case,
}

#[derive(Clone, Debug)]
struct Known {
    parent: String,
    kind: NKind,
    fields: Vec<String>,
    field_tys: HashMap<String, Type>,
}

#[derive(Clone, Debug)]
enum DefKind {
    Struct,
    Enum,
    Protocol,
}

#[derive(Clone, Debug)]
struct OpenDef {
    kind: DefKind,
    name: String,
    key: String,
    proto: Option<String>,
    fields: Vec<Field>,
    derived: Vec<(String, Expr)>,
    cases: Vec<Case>,
    reqs: Vec<(String, Type)>,
    methods: Vec<Func>,
}

const STEMS: &[&str] = &[
    "Say", "Remember", "Start", "Show", "When", "Otherwise", "For", "If", "To", "A", "An", "It",
    "Its", "Look", "Answer", "Stop", "From", "Add", "Subtract", "Change", "Load", "Count", "Keep",
    "Order", "Write", "Try", "Call", "Number",
];

fn is_stem(w: &str) -> bool {
    STEMS.contains(&w)
}

fn secret_name(words: &[String]) -> bool {
    let joined = words.join(" ");
    matches!(joined.as_str(), "release key" | "signing key" | "decapsulation key" | "secret bytes")
}

struct P {
    lines: Vec<Line>,
    li: usize,
    ti: usize,
    defined: HashSet<String>,
    known: HashMap<String, Known>,
    /// Return types of functions seen so far, so "the result of" is `try` only
    /// when that function gives an or-type.
    returns: HashMap<String, Type>,
    here: Option<String>,
    open: Option<OpenDef>,
    items: Vec<Item>,
    stop_and: bool,
    stop_phrase: Option<&'static str>,
    stop_words: &'static [&'static str],
}

impl P {
    fn pos(&self) -> (usize, usize) {
        if let Some(t) = self.cur() {
            (t.line, t.col)
        } else if let Some(l) = self.lines.get(self.li) {
            (l.no, 1)
        } else {
            (self.lines.last().map(|l| l.no).unwrap_or(1), 1)
        }
    }
    fn err(&self, msg: impl Into<String>) -> ParseError {
        let (line, col) = self.pos();
        let got = self.cur().map(|t| t.text.as_str()).unwrap_or("end of file");
        perr(line, col, "JB1001", format!("{}, got {got}", msg.into()))
    }
    fn cur(&self) -> Option<&Tok> {
        self.lines.get(self.li).and_then(|l| l.toks.get(self.ti))
    }
    fn at_kind(&self, k: Kind) -> bool {
        self.cur().is_some_and(|t| t.kind == k)
    }
    fn at_word(&self, w: &str) -> bool {
        self.cur().is_some_and(|t| t.kind == Kind::Word && t.text == w)
    }
    fn at_stem(&self, w: &str) -> bool {
        self.cur().is_some_and(|t| t.kind == Kind::Word && t.text.eq_ignore_ascii_case(w))
    }
    fn at_phrase(&self, p: &str) -> bool {
        self.cur().is_some_and(|t| t.kind == Kind::Phrase && t.text == p)
    }
    fn text_is(&self, s: &str) -> bool {
        self.cur().is_some_and(|t| t.text == s)
    }
    fn bump(&mut self, paint: Paint) -> Result<Tok, ParseError> {
        let (line, col) = self.pos();
        let li = self.li;
        let ti = self.ti;
        if li >= self.lines.len() || ti >= self.lines[li].toks.len() {
            return Err(perr(line, col, "JB1001", "unexpected end"));
        }
        if self.lines[li].toks[ti].paint == Paint::None {
            self.lines[li].toks[ti].paint = paint;
        }
        let out = self.lines[li].toks[ti].clone();
        let n = self.lines[li].toks.len();
        self.ti = ti + 1;
        if self.ti >= n {
            self.li = li + 1;
            self.ti = 0;
        }
        Ok(out)
    }
    fn skip_comments(&mut self) {}
    fn eof(&self) -> bool {
        self.li >= self.lines.len()
    }
    fn eat_word(&mut self, w: &str, paint: Paint) -> Result<bool, ParseError> {
        if self.at_word(w) {
            self.bump(paint)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }
    fn eat_phrase(&mut self, p: &str, paint: Paint) -> Result<bool, ParseError> {
        if self.at_phrase(p) {
            self.bump(paint)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }
    fn eat_dot(&mut self) -> Result<(), ParseError> {
        if self.at_kind(Kind::Dot) {
            self.bump(Paint::None)?;
            Ok(())
        } else {
            Err(self.err("expected `.` at the end of the sentence"))
        }
    }
    fn eat_comma(&mut self) -> Result<bool, ParseError> {
        if self.at_kind(Kind::Comma) {
            self.bump(Paint::None)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }
    fn expect_word(&mut self, paint: Paint) -> Result<String, ParseError> {
        if self.at_kind(Kind::Word) {
            Ok(self.bump(paint)?.text)
        } else {
            Err(self.err("expected a word"))
        }
    }
    fn boundary(&self) -> bool {
        if self.eof() || self.at_kind(Kind::Dot) || self.at_kind(Kind::Colon) || self.at_kind(Kind::Comma) {
            return true;
        }
        if let Some(p) = self.stop_phrase {
            if self.at_phrase(p) {
                return true;
            }
        }
        if let Some(t) = self.cur() {
            if t.kind == Kind::Word && self.stop_words.contains(&t.text.as_str()) {
                return true;
            }
            if t.kind == Kind::Phrase && self.stop_words.iter().any(|w| *w == t.text) {
                return true;
            }
        }
        false
    }
    fn line_indent(&self) -> usize {
        self.lines.get(self.li).map(|l| l.indent).unwrap_or(0)
    }
    fn parse_block(&mut self, base: usize) -> Result<Vec<Stmt>, ParseError> {
        let mut stmts = Vec::new();
        loop {
            self.skip_comments();
            if self.eof() {
                break;
            }
            if self.ti == 0 {
                let ind = self.line_indent();
                if ind <= base {
                    break;
                }
                if ind != base + 2 {
                    return Err(self.err("indent by one more level"));
                }
            }
            if self.comment_here() {
                let c = self.take_comment()?;
                stmts.push(Stmt::Comment(c));
                continue;
            }
            match self.parse_stmt()? {
                Some(s) => stmts.push(s),
                None => {}
            }
        }
        Ok(merge_if_answer(stmts))
    }
    fn comment_here(&self) -> bool {
        self.cur().is_some_and(|t| t.text.starts_with("--"))
    }
    fn take_comment(&mut self) -> Result<String, ParseError> {
        let t = self.bump(Paint::None)?;
        let text = t.text.trim_start_matches('-').trim_start().to_string();
        Ok(text)
    }
    fn parse_stmt(&mut self) -> Result<Option<Stmt>, ParseError> {
        let mark = (self.li, self.ti);
        match self.parse_stmt_inner() {
            Ok(s) => Ok(s),
            Err(e) if keep_err(&e) => Err(e),
            Err(e) => {
                let (start_line, _) = piece_pos(&self.lines, mark);
                if e.line != start_line {
                    return Err(e);
                }
                let pieces = pieces_of(&self.lines, mark);
                if let Some(h) = suggest(&pieces, &self.defined) {
                    let (line, col) = piece_pos(&self.lines, mark);
                    let written = render_pieces(&pieces);
                    if h.trim_end_matches('.') == written.trim_end_matches('.') {
                        Err(e)
                    } else {
                        Err(hint_err(line, col, &h))
                    }
                } else {
                    Err(e)
                }
            }
        }
    }
    fn parse_stmt_inner(&mut self) -> Result<Option<Stmt>, ParseError> {
        if self.at_stem("Say") {
            return Ok(Some(self.parse_say()?));
        }
        if self.at_stem("Remember") {
            return Ok(Some(self.parse_remember()?));
        }
        if self.at_stem("Answer") {
            return Ok(Some(self.parse_answer()?));
        }
        if self.at_stem("Stop") {
            return Ok(Some(self.parse_stop()?));
        }
        if self.at_stem("Add") {
            return Ok(Some(self.parse_add(Paint::Stem, Ctx::Top)?));
        }
        if self.at_stem("Subtract") {
            return Ok(Some(self.parse_sub(Paint::Stem, Ctx::Top)?));
        }
        if self.at_stem("Change") {
            return Ok(Some(self.parse_change(Paint::Stem, Ctx::Top)?));
        }
        if self.at_stem("If") {
            return Ok(Some(self.parse_if()?));
        }
        if self.at_stem("For") {
            return Ok(Some(self.parse_for()?));
        }
        if self.at_stem("Look") {
            return Ok(Some(self.parse_look()?));
        }
        if self.at_stem("From") {
            return Ok(Some(self.parse_from()?));
        }
        if self.at_stem("Load") {
            return Ok(Some(self.parse_load()?));
        }
        if self.at_stem("When") {
            return Err(self.err("`When` is the arm of `Look at`, or `When clicked` after a button"));
        }
        Err(self.err("this sentence is not one of the 21 patterns"))
    }
}

include!("english_body.rs");
