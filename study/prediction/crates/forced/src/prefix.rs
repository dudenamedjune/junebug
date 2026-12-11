//! Character prefixes of a junebug screen, checked with the indentation lexer
//! and the exported token grammars.
//!
//! A prefix is legal when every lexer token it has already committed is in the
//! Earley allow-set at that point. The final line may end inside a word, a
//! number, or a string. A line `the <name> screen shows` is the view header:
//! once the logic program can end, that line is read by the view grammar.

use std::collections::HashMap;

use crate::earley::{Allow, Chart};
use crate::gbnf::{parse_gbnf, Grammar};
use crate::lex::{keyword_pairs, Lang, Tok};

#[derive(Clone, Debug)]
pub enum Partial {
    None,
    Word(String),
    Number(String),
    String(String),
    /// Leading spaces on an unfinished line. The indent is not committed yet.
    Spaces(usize),
    /// A single `-` that may still become a `--` comment.
    Dash,
    Comment,
}

#[derive(Clone, Debug)]
struct Scan {
    tokens: Vec<Tok>,
    partial: Partial,
    stack: Vec<usize>,
}

#[derive(Clone)]
pub struct Grammars {
    pub logic: Grammar,
    pub view: Grammar,
}

/// Parser state for one legal prefix. `allows` checks a vocabulary piece
/// without reparsing the whole program. Pieces that cross a newline fall
/// back to a full check.
pub struct Cursor {
    grammars: Grammars,
    text: String,
    at_line_start: bool,
    ambiguous: bool,
    stack: Vec<usize>,
    /// Allow-set after the indent tokens of a fresh line, keyed by indent width.
    line_allow: HashMap<usize, Allow>,
    lang: Lang,
    partial: Partial,
    allow: Allow,
    after: HashMap<String, Allow>,
    chart: Chart,
}

impl Cursor {
    pub fn new(grammars: &Grammars, text: &str) -> Result<Self, String> {
        screen_prefix_ok(grammars, text)?;
        let logic_ok = check_committed(grammars, text, false).is_ok();
        let header_ok = header_candidate(text) && check_committed(grammars, text, true).is_ok();
        let force_header = !logic_ok && header_ok;
        let (logic_kinds, view_kinds, partial, view_side) = assemble(text, force_header)?;
        let logic = Chart::parse(grammars.logic.clone(), &logic_kinds)?;
        let (lang, chart, allow) = if view_side {
            let view = Chart::parse(grammars.view.clone(), &view_kinds)?;
            let allow = view.allow_at(view_kinds.len());
            (Lang::View, view, allow)
        } else {
            let allow = logic.allow_at(logic_kinds.len());
            (Lang::Logic, logic, allow)
        };
        let mut after = HashMap::new();
        for term in &allow.terms {
            if let Ok(next) = chart.step(term) {
                after.insert(term.clone(), next.allow_end());
            }
        }
        let at_line_start = text.is_empty() || text.ends_with('\n');
        let stack = stack_of(text);
        let line_allow = line_allows(&chart, &allow, &stack);
        Ok(Cursor {
            grammars: grammars.clone(),
            text: text.to_string(),
            at_line_start,
            ambiguous: logic_ok && header_ok,
            stack,
            line_allow,
            lang,
            partial,
            allow,
            after,
            chart,
        })
    }

    pub fn allows(&self, piece: &str) -> bool {
        if piece.is_empty() {
            return true;
        }
        if self.ambiguous
            || piece.contains('\t')
            || matches!(self.partial, Partial::Spaces(_) | Partial::Dash | Partial::Comment)
        {
            return self.fallback(piece);
        }
        if let Some(answer) = self.allows_structured(piece) {
            return answer;
        }
        self.fallback(piece)
    }

    fn fallback(&self, piece: &str) -> bool {
        screen_prefix_ok(&self.grammars, &(self.text.clone() + piece)).is_ok()
    }

    /// None means the piece is too irregular (a second line with content) and
    /// the caller should use the full parser.
    fn allows_structured(&self, piece: &str) -> Option<bool> {
        if !self.at_line_start && !piece.contains('\n') {
            return Some(self.allows_midline(piece));
        }
        if !self.at_line_start {
            return None;
        }
        let (line, rest) = match piece.split_once('\n') {
            Some((line, rest)) => (line, Some(rest)),
            None => (piece, None),
        };
        if rest.is_some_and(|more| !more.is_empty()) {
            return None;
        }
        // A newline after content commits the word. That needs a chart step.
        if rest.is_some() && !line.trim().is_empty() {
            return None;
        }
        let indent = line.chars().take_while(|c| *c == ' ').count();
        let content = &line[indent..];
        if content.is_empty() {
            let top = *self.stack.last().unwrap_or(&0);
            return Some(indent <= top + 2);
        }
        if indent % 2 != 0 {
            return Some(false);
        }
        let Some(allow) = self.line_allow.get(&indent) else {
            return Some(false);
        };
        if content.starts_with("--") || content == "-" {
            return Some(true);
        }
        let top = *self.stack.last().unwrap_or(&0);
        if indent == top {
            return Some(self.allows_midline(content));
        }
        let letters = content.chars().next().is_some_and(|c| c.is_ascii_lowercase())
            && content.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
        if letters {
            return Some(partial_ok(self.lang, allow, &Partial::Word(content.to_string())).is_ok());
        }
        if matches!(self.lang, Lang::Logic) && content.chars().all(|c| c.is_ascii_digit()) {
            return Some(partial_ok(self.lang, allow, &Partial::Number(content.to_string())).is_ok());
        }
        None
    }

    pub fn can_end(&self) -> bool {
        screen_can_end(&self.grammars, &self.text)
    }

    /// Spell a forced keyword, comma, or colon to append. Indent, newline,
    /// words, strings, and numbers are left for the model to sample.
    pub fn jump(&self) -> Option<String> {
        if self.ambiguous || self.at_line_start || !matches!(self.partial, Partial::None) {
            return None;
        }
        if self.allow.eof || self.allow.terms.len() != 1 {
            return None;
        }
        let kind = self.allow.terms[0].as_str();
        let spelling = match kind {
            "COMMA" => ",",
            "COLON" => ":",
            other => keyword_pairs(self.lang)
                .iter()
                .find(|(_, token)| *token == other)
                .map(|(spell, _)| *spell)?,
        };
        let needs_space = !matches!(kind, "COMMA" | "COLON")
            && !self.text.is_empty()
            && !self.text.ends_with(|c: char| c.is_whitespace());
        if needs_space {
            Some(format!(" {spelling}"))
        } else {
            Some(spelling.to_string())
        }
    }

    pub fn mask(&self, pieces: &[String]) -> Vec<u8> {
        let mut bytes = vec![0u8; pieces.len().div_ceil(8)];
        for (i, piece) in pieces.iter().enumerate() {
            if self.allows(piece) {
                bytes[i / 8] |= 1 << (i % 8);
            }
        }
        bytes
    }

    fn allows_midline(&self, piece: &str) -> bool {
        let mut partial = self.partial.clone();
        let mut chart: Option<Chart> = None;
        let mut first_kind: Option<String> = None;
        let mut owned: Option<Allow> = None;
        for ch in piece.chars() {
            match partial {
                Partial::String(ref so_far) => {
                    if ch == '"' {
                        if !self.note_commit(&mut chart, &mut first_kind, &mut owned, &mut partial, "STRING") {
                            return false;
                        }
                    } else if ch == '\n' {
                        return false;
                    } else {
                        let mut owned_word = so_far.clone();
                        owned_word.push(ch);
                        partial = Partial::String(owned_word);
                    }
                }
                Partial::Number(ref so_far) => {
                    if ch.is_ascii_digit() {
                        let mut owned_word = so_far.clone();
                        owned_word.push(ch);
                        partial = Partial::Number(owned_word);
                    } else if !self.note_commit(&mut chart, &mut first_kind, &mut owned, &mut partial, "NUMBER") {
                        return false;
                    } else {
                        // The terminator still has to be scanned.
                        if !self.scan_fresh(ch, &mut chart, &mut first_kind, &mut owned, &mut partial) {
                            return false;
                        }
                    }
                }
                Partial::Word(ref so_far) => {
                    if ch.is_ascii_lowercase() || ch.is_ascii_digit() {
                        let mut owned_word = so_far.clone();
                        owned_word.push(ch);
                        partial = Partial::Word(owned_word);
                    } else {
                        let kind = word_kind(self.lang, so_far);
                        if !self.note_commit(&mut chart, &mut first_kind, &mut owned, &mut partial, &kind) {
                            return false;
                        }
                        if !self.scan_fresh(ch, &mut chart, &mut first_kind, &mut owned, &mut partial) {
                            return false;
                        }
                    }
                }
                Partial::None => {
                    if !self.scan_fresh(ch, &mut chart, &mut first_kind, &mut owned, &mut partial) {
                        return false;
                    }
                }
                Partial::Spaces(_) | Partial::Dash | Partial::Comment => return false,
            }
        }
        let allow = current_allow(&self.allow, &self.after, &first_kind, &owned);
        partial_ok(self.lang, allow, &partial).is_ok()
    }

    fn scan_fresh(
        &self,
        ch: char,
        chart: &mut Option<Chart>,
        first_kind: &mut Option<String>,
        owned: &mut Option<Allow>,
        partial: &mut Partial,
    ) -> bool {
        if ch == ' ' {
            return true;
        }
        if ch == '"' {
            *partial = Partial::String(String::new());
            return true;
        }
        if ch == ',' {
            return self.note_commit(chart, first_kind, owned, partial, "COMMA");
        }
        if ch == ':' {
            return self.note_commit(chart, first_kind, owned, partial, "COLON");
        }
        if matches!(self.lang, Lang::Logic) && ch.is_ascii_digit() {
            *partial = Partial::Number(ch.to_string());
            return true;
        }
        if ch.is_ascii_lowercase() {
            *partial = Partial::Word(ch.to_string());
            return true;
        }
        false
    }

    fn note_commit(
        &self,
        chart: &mut Option<Chart>,
        first_kind: &mut Option<String>,
        owned: &mut Option<Allow>,
        partial: &mut Partial,
        kind: &str,
    ) -> bool {
        let allow = current_allow(&self.allow, &self.after, first_kind, owned);
        if !allow.terms.iter().any(|t| t == kind) {
            return false;
        }
        if first_kind.is_none() && owned.is_none() {
            if !self.after.contains_key(kind) {
                return false;
            }
            *first_kind = Some(kind.to_string());
            *partial = Partial::None;
            return true;
        }
        let stepped = if owned.is_none() {
            let first = first_kind.as_deref().unwrap();
            let once = match self.chart.step(first) {
                Ok(chart) => chart,
                Err(_) => return false,
            };
            match once.step(kind) {
                Ok(chart) => chart,
                Err(_) => return false,
            }
        } else {
            match chart.as_ref().unwrap().step(kind) {
                Ok(chart) => chart,
                Err(_) => return false,
            }
        };
        *owned = Some(stepped.allow_end());
        *chart = Some(stepped);
        *partial = Partial::None;
        true
    }
}

fn line_allows(chart: &Chart, allow: &Allow, stack: &[usize]) -> HashMap<usize, Allow> {
    let mut out = HashMap::new();
    let top = *stack.last().unwrap_or(&0);
    out.insert(top, allow.clone());
    if allow.terms.iter().any(|term| term == "INDENT") {
        if let Ok(next) = chart.step("INDENT") {
            out.insert(top + 2, next.allow_end());
        }
    }
    let mut current = chart.clone();
    let mut current_allow = allow.clone();
    let mut depth = top;
    while depth >= 2 && current_allow.terms.iter().any(|term| term == "DEDENT") {
        current = match current.step("DEDENT") {
            Ok(next) => next,
            Err(_) => break,
        };
        current_allow = current.allow_end();
        depth -= 2;
        out.insert(depth, current_allow.clone());
    }
    out
}

fn current_allow<'a>(
    base: &'a Allow,
    after: &'a HashMap<String, Allow>,
    first_kind: &Option<String>,
    owned: &'a Option<Allow>,
) -> &'a Allow {
    if let Some(allow) = owned {
        return allow;
    }
    if let Some(kind) = first_kind {
        return &after[kind];
    }
    base
}

fn word_kind(lang: Lang, word: &str) -> String {
    keyword_pairs(lang)
        .iter()
        .find(|(spell, _)| *spell == word)
        .map(|(_, kind)| (*kind).to_string())
        .unwrap_or_else(|| "WORD".to_string())
}

impl Grammars {
    pub fn load(logic_gbnf: &str, view_gbnf: &str) -> Result<Self, String> {
        Ok(Grammars {
            logic: parse_gbnf(logic_gbnf)?,
            view: parse_gbnf(view_gbnf)?,
        })
    }
}

pub fn screen_prefix_ok(grammars: &Grammars, text: &str) -> Result<(), String> {
    let logic_try = check_committed(grammars, text, false);
    if logic_try.is_ok() {
        return Ok(());
    }
    if header_candidate(text) {
        if let Ok(()) = check_committed(grammars, text, true) {
            return Ok(());
        }
    }
    logic_try
}

fn check_committed(grammars: &Grammars, text: &str, force_header: bool) -> Result<(), String> {
    let (logic_kinds, view_kinds, partial, view_side) = assemble(text, force_header)?;
    let logic = Chart::parse(grammars.logic.clone(), &logic_kinds)?;
    if view_side {
        if !logic.accepted_at(logic_kinds.len()) {
            return Err("view header starts before the logic program can end".into());
        }
        let view = Chart::parse(grammars.view.clone(), &view_kinds)?;
        partial_ok(Lang::View, &view.allow_at(view_kinds.len()), &partial)?;
    } else {
        partial_ok(Lang::Logic, &logic.allow_at(logic_kinds.len()), &partial)?;
    }
    Ok(())
}

/// True when the program can end here: closing dedents are inserted the way
/// the lexer inserts them at end of file, and both grammars accept.
pub fn screen_can_end(grammars: &Grammars, text: &str) -> bool {
    // The lexer treats the last line as finished, matching lex_complete.
    let finished;
    let text = if text.is_empty() || text.ends_with('\n') {
        text
    } else {
        finished = format!("{text}\n");
        finished.as_str()
    };
    let Ok((mut logic_kinds, mut view_kinds, partial, view_side)) = committed(text) else {
        return false;
    };
    if !matches!(partial, Partial::None) {
        return false;
    }
    let stack = stack_of(text);
    let mut dedents = Vec::new();
    for _ in 1..stack.len() {
        dedents.push("DEDENT".to_string());
    }
    if view_side {
        view_kinds.extend(dedents);
    } else {
        logic_kinds.extend(dedents);
    }
    let Ok(logic) = Chart::parse(grammars.logic.clone(), &logic_kinds) else {
        return false;
    };
    if !logic.accepted_at(logic_kinds.len()) {
        return false;
    }
    if !view_side {
        return true;
    }
    Chart::parse(grammars.view.clone(), &view_kinds)
        .map(|view| view.accepted_at(view_kinds.len()))
        .unwrap_or(false)
}

fn partial_ok(lang: Lang, allow: &Allow, partial: &Partial) -> Result<(), String> {
    match partial {
        Partial::None | Partial::Spaces(_) | Partial::Dash | Partial::Comment => Ok(()),
        Partial::Number(_) => {
            if allow.terms.iter().any(|t| t == "NUMBER") {
                Ok(())
            } else {
                Err("number is not allowed here".into())
            }
        }
        Partial::String(_) => {
            if allow.terms.iter().any(|t| t == "STRING") {
                Ok(())
            } else {
                Err("text is not allowed here".into())
            }
        }
        Partial::Word(word) => {
            if allow.terms.iter().any(|t| t == "WORD") {
                return Ok(());
            }
            let ok = keyword_pairs(lang).iter().any(|(spell, kind)| {
                spell.starts_with(word.as_str()) && allow.terms.iter().any(|t| t == kind)
            });
            if ok {
                Ok(())
            } else {
                Err(format!("word {word:?} matches no allowed token"))
            }
        }
    }
}

fn header_candidate(text: &str) -> bool {
    let line = text.rsplit('\n').next().unwrap_or(text);
    let indent = line.len() - line.trim_start_matches(' ').len();
    indent == 0 && is_header_prefix(line.trim())
}

fn is_header_line(trimmed: &str) -> bool {
    let Some(rest) = trimmed.strip_prefix("the ") else {
        return false;
    };
    let Some((word, after)) = rest.split_once(' ') else {
        return false;
    };
    is_name(word) && after == "screen shows"
}

fn is_header_prefix(trimmed: &str) -> bool {
    // An empty line is not the start of a header. `starts_with("")` is true
    // for every string, and that was making every fresh line ambiguous.
    if trimmed.is_empty() {
        return false;
    }
    if is_header_line(trimmed) || "the ".starts_with(trimmed) {
        return true;
    }
    let Some(rest) = trimmed.strip_prefix("the ") else {
        return false;
    };
    if !rest.contains(' ') {
        return rest.is_empty() || is_name(rest) || is_name_prefix(rest);
    }
    let Some((word, after)) = rest.split_once(' ') else {
        return false;
    };
    is_name(word) && "screen shows".starts_with(after)
}

fn is_name(word: &str) -> bool {
    let mut chars = word.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

fn is_name_prefix(word: &str) -> bool {
    is_name(word)
}

fn committed(text: &str) -> Result<(Vec<String>, Vec<String>, Partial, bool), String> {
    assemble(text, false)
}

fn committed_as_header(text: &str) -> Result<(Vec<String>, Vec<String>, Partial, bool), String> {
    assemble(text, true)
}

/// `force_header` treats an unfinished column-0 header prefix as the view line.
fn assemble(text: &str, force_header: bool) -> Result<(Vec<String>, Vec<String>, Partial, bool), String> {
    let (lines, partial_line) = split_lines(text);
    let mut stack = vec![0usize];
    let mut logic: Vec<String> = Vec::new();
    let mut view: Vec<String> = Vec::new();
    let mut view_side = false;
    for line in lines {
        let header = !view_side && is_header_line(line.trim()) && leading_spaces(line) == 0;
        let scan = scan_line(if view_side || header { Lang::View } else { Lang::Logic }, line, &stack, true)?;
        if header {
            let words_at = scan.tokens.iter().position(|t| t.kind != "DEDENT").unwrap_or(scan.tokens.len());
            logic.extend(scan.tokens[..words_at].iter().map(|t| t.kind.clone()));
            view.extend(scan.tokens[words_at..].iter().map(|t| t.kind.clone()));
            view_side = true;
        } else if view_side {
            view.extend(scan.tokens.iter().map(|t| t.kind.clone()));
        } else {
            logic.extend(scan.tokens.iter().map(|t| t.kind.clone()));
        }
        stack = scan.stack;
    }
    let mut partial = Partial::None;
    if !partial_line.is_empty() || !text.ends_with('\n') && !text.is_empty() {
        let as_view = view_side || (force_header && header_candidate(partial_line));
        let lang = if as_view { Lang::View } else { Lang::Logic };
        let scan = scan_line(lang, partial_line, &stack, false)?;
        partial = scan.partial;
        if as_view && !view_side {
            let words_at = scan.tokens.iter().position(|t| t.kind != "DEDENT").unwrap_or(scan.tokens.len());
            logic.extend(scan.tokens[..words_at].iter().map(|t| t.kind.clone()));
            view.extend(scan.tokens[words_at..].iter().map(|t| t.kind.clone()));
            view_side = true;
        } else if as_view {
            view.extend(scan.tokens.iter().map(|t| t.kind.clone()));
        } else {
            logic.extend(scan.tokens.iter().map(|t| t.kind.clone()));
        }
    }
    Ok((logic, view, partial, view_side))
}

fn stack_of(text: &str) -> Vec<usize> {
    let (lines, _) = split_lines(text);
    let mut stack = vec![0usize];
    let mut view_side = false;
    for line in lines {
        let lang = if view_side { Lang::View } else { Lang::Logic };
        if let Ok(scan) = scan_line(lang, line, &stack, true) {
            if !view_side && is_header_line(line.trim()) && leading_spaces(line) == 0 {
                view_side = true;
            }
            stack = scan.stack;
        }
    }
    stack
}

fn split_lines(text: &str) -> (Vec<&str>, &str) {
    if text.is_empty() {
        return (Vec::new(), "");
    }
    if let Some(complete) = text.strip_suffix('\n') {
        let lines = if complete.is_empty() {
            Vec::new()
        } else {
            complete.split('\n').collect()
        };
        return (lines, "");
    }
    match text.rfind('\n') {
        Some(i) => {
            let complete = &text[..i];
            let lines = if complete.is_empty() {
                Vec::new()
            } else {
                complete.split('\n').collect()
            };
            (lines, &text[i + 1..])
        }
        None => (Vec::new(), text),
    }
}

fn leading_spaces(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn scan_line(lang: Lang, raw: &str, stack: &[usize], finish: bool) -> Result<Scan, String> {
    if raw.contains('\t') {
        return Err("tabs are not allowed".into());
    }
    let kw = keyword_pairs(lang);
    let numbers = matches!(lang, Lang::Logic);
    let trimmed = raw.trim();
    if finish && (trimmed.is_empty() || trimmed.starts_with("--")) {
        return Ok(Scan {
            tokens: Vec::new(),
            partial: Partial::None,
            stack: stack.to_vec(),
        });
    }
    if !finish && raw.chars().all(|c| c == ' ') {
        let n = raw.len();
        if let Some(&top) = stack.last() {
            if n > top + 2 {
                return Err("indent grows by more than one level".into());
            }
        }
        return Ok(Scan {
            tokens: Vec::new(),
            partial: if n == 0 { Partial::None } else { Partial::Spaces(n) },
            stack: stack.to_vec(),
        });
    }
    if !finish && is_comment_prefix(raw) {
        return Ok(Scan {
            tokens: Vec::new(),
            partial: if raw.trim() == "-" { Partial::Dash } else { Partial::Comment },
            stack: stack.to_vec(),
        });
    }
    let indent = leading_spaces(raw);
    if indent % 2 != 0 {
        return Err("indentation must be a multiple of 2 spaces".into());
    }
    let top = *stack.last().unwrap();
    if indent > top + 2 {
        return Err("indent by exactly one level".into());
    }
    if indent > top && indent != top + 2 {
        return Err("indent by exactly one level".into());
    }
    let mut stack = stack.to_vec();
    let mut tokens = Vec::new();
    if indent > *stack.last().unwrap() {
        stack.push(indent);
        tokens.push(Tok { kind: "INDENT".into(), value: String::new() });
    }
    while indent < *stack.last().unwrap() {
        stack.pop();
        tokens.push(Tok { kind: "DEDENT".into(), value: String::new() });
    }
    if indent != *stack.last().unwrap() {
        return Err("dedent does not match an outer level".into());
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
            return Ok(Scan { tokens, partial: Partial::None, stack });
        }
        if !finish && &raw[i..] == "-" {
            return Ok(Scan { tokens, partial: Partial::Dash, stack });
        }
        if ch == '"' {
            let rest = &raw[i + 1..];
            match rest.find('"') {
                Some(end) => {
                    tokens.push(Tok { kind: "STRING".into(), value: rest[..end].to_string() });
                    i += end + 2;
                }
                None if !finish => {
                    return Ok(Scan {
                        tokens,
                        partial: Partial::String(rest.to_string()),
                        stack,
                    });
                }
                None => return Err("unterminated text".into()),
            }
            continue;
        }
        if ch == ',' {
            tokens.push(Tok { kind: "COMMA".into(), value: ",".into() });
            i += 1;
            continue;
        }
        if ch == ':' {
            tokens.push(Tok { kind: "COLON".into(), value: ":".into() });
            i += 1;
            continue;
        }
        if numbers && ch.is_ascii_digit() {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i] as char).is_ascii_digit() {
                i += 1;
            }
            let at_end = i == bytes.len();
            if !finish && at_end {
                return Ok(Scan {
                    tokens,
                    partial: Partial::Number(raw[start..i].to_string()),
                    stack,
                });
            }
            tokens.push(Tok { kind: "NUMBER".into(), value: raw[start..i].to_string() });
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
            let at_end = i == bytes.len();
            if !finish && at_end {
                return Ok(Scan {
                    tokens,
                    partial: Partial::Word(raw[start..i].to_string()),
                    stack,
                });
            }
            let word = &raw[start..i];
            let kind = kw.iter().find(|(spell, _)| *spell == word).map(|(_, k)| *k).unwrap_or("WORD");
            tokens.push(Tok { kind: kind.into(), value: word.into() });
            continue;
        }
        return Err(format!("unexpected {ch:?}"));
    }
    if finish {
        tokens.push(Tok { kind: "NEWLINE".into(), value: "\n".into() });
    }
    Ok(Scan { tokens, partial: Partial::None, stack })
}

fn is_comment_prefix(raw: &str) -> bool {
    let trimmed = raw.trim_start_matches(' ');
    trimmed == "-" || trimmed.starts_with("--")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn grammars() -> Grammars {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../spikes/jcp-0003/grammar");
        Grammars::load(
            &std::fs::read_to_string(root.join("phrase-logic.gbnf")).unwrap(),
            &std::fs::read_to_string(root.join("phrase-view.gbnf")).unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn gold_character_prefixes_parse() {
        let g = grammars();
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../spikes/jcp-0001/screens");
        for name in ["search.jb", "join.jb", "detail.jb"] {
            let text = std::fs::read_to_string(dir.join(name)).unwrap();
            for i in 0..=text.len() {
                if !text.is_char_boundary(i) {
                    continue;
                }
                if let Err(err) = screen_prefix_ok(&g, &text[..i]) {
                    let tail: String = text[..i].chars().rev().take(40).collect::<String>().chars().rev().collect();
                    panic!("{name} prefix {i} rejected ({err}): ...{tail:?}");
                }
            }
            assert!(
                screen_can_end(&g, &text),
                "{name} should be a complete screen"
            );
            let pieces = [
                "a", " the", " book", ",", ":", "\"hi\"", " ", "\n", "x", " is", "ing", "{", " screen", "1",
                " the query",
            ];
            for i in 0..=text.len() {
                if !text.is_char_boundary(i) {
                    continue;
                }
                let prefix = &text[..i];
                let Ok(cursor) = Cursor::new(&g, prefix) else {
                    continue;
                };
                for piece in pieces {
                    let full = screen_prefix_ok(&g, &(prefix.to_string() + piece)).is_ok();
                    let fast = cursor.allows(piece);
                    assert_eq!(fast, full, "{name} at {i} piece {piece:?} fast {fast} full {full}");
                }
            }
        }
    }

    #[test]
    fn a_program_cannot_start_with_a_brace_or_a_number() {
        let g = grammars();
        // opening starts with a word, so "class" is a legal prefix.
        assert!(screen_prefix_ok(&g, "class").is_ok());
        assert!(screen_prefix_ok(&g, "{").is_err());
        assert!(screen_prefix_ok(&g, "1").is_err());
        assert!(screen_prefix_ok(&g, "While").is_err());
        assert!(screen_prefix_ok(&g, "a ").is_ok());
    }
}
