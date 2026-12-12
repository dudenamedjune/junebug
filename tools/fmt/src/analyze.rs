//! Sentence diagnostics, four-class highlights, and the closed synonym table.
//! v0.2 files also run through `jb-check`'s parser and checker.

use crate::lex::{Kind, Line, Tok};
use std::collections::{HashMap, HashSet};

pub const TOKEN_TYPES: &[&str] = &["stem", "value", "action", "unrecognized"];
pub const TOKEN_MODIFIERS: &[&str] = &["literal", "name"];

const MOD_LITERAL: u32 = 1;
const MOD_NAME: u32 = 2;

const LEGAL_STEMS: &str =
    "Start, Show, Say, Remember, Add, Subtract, Change, If, For, To, Look, Answer, Stop, From";

const CATALOG_STEMS: &[&str] = &[
    "Start",
    "Show",
    "When",
    "Add",
    "Subtract",
    "Change",
    "Say",
    "Remember",
    "For",
    "If",
    "Otherwise",
    "To",
    "A",
    "An",
    "It",
    "Its",
    "Look",
    "Answer",
    "Stop",
    "From",
    "Number",
    "Keep",
    "Count",
    "Order",
    "Write",
    "Try",
    "Call",
];

const SYNONYM_STARTS: &[&str] = &["Set", "Print", "Let", "Increment", "Decrement"];

const SECRET_NAMES: &[&str] = &[
    "password",
    "secret",
    "api_key",
    "apikey",
    "apiKey",
    "token",
    "private_key",
    "access_token",
    "passwd",
    "secret_key",
];

const SECRET_TYPES: &[&str] = &["SecretBytes", "SigningKey", "DecapsulationKey"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Stem = 0,
    Value = 1,
    Action = 2,
    Unrecognized = 3,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub line: u32,
    pub start: u32,
    pub end_line: u32,
    pub end: u32,
    pub code: String,
    pub message: String,
    pub fix_title: Option<String>,
    pub fix_text: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemToken {
    pub line: u32,
    pub start: u32,
    pub length: u32,
    pub class: Class,
    pub modifiers: u32,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct Report {
    pub diagnostics: Vec<Diagnostic>,
    pub tokens: Vec<SemToken>,
}

pub fn analyze(src: &str) -> Report {
    let src = src.replace('\r', "");
    let lines = match crate::lex::split(&src) {
        Ok(lines) => lines,
        Err(e) => {
            return Report {
                diagnostics: vec![Diagnostic {
                    line: e.line,
                    start: e.col,
                    end_line: e.line,
                    end: e.col + 1,
                    code: "JB0001".into(),
                    message: e.message,
                    fix_title: None,
                    fix_text: None,
                }],
                tokens: Vec::new(),
            };
        }
    };
    if is_sentence_doc(&lines) {
        return sentence_report(&lines);
    }
    let mut diagnostics = checker_diags(&src);
    diagnostics.extend(scan_overflow(&lines));
    diagnostics.extend(scan_secrets(&lines));
    Report {
        diagnostics,
        tokens: highlight_v2(&src),
    }
}

pub fn is_sentence_doc(lines: &[Line]) -> bool {
    let words: Vec<&Tok> = lines
        .iter()
        .flat_map(|l| l.tokens.iter())
        .filter(|t| t.kind == Kind::Word)
        .collect();
    let Some(first) = words.first() else {
        return false;
    };
    if CATALOG_STEMS.contains(&first.text.as_str()) || SYNONYM_STARTS.contains(&first.text.as_str())
    {
        return true;
    }
    words.get(1).is_some_and(|w| w.text == "screen")
        && first
            .text
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_uppercase())
}

fn sentence_report(lines: &[Line]) -> Report {
    let mut diagnostics = scan_overflow(lines);
    diagnostics.extend(scan_secrets(lines));
    let mut tokens = Vec::new();
    let mut defined = HashSet::new();
    for line in lines {
        if line.tokens.is_empty() {
            continue;
        }
        for sent in split_sentences(&line.tokens) {
            let outcome = classify(sent, &defined);
            defined.extend(outcome.binds);
            tokens.extend(outcome.tokens);
            diagnostics.extend(outcome.diags);
        }
    }
    Report {
        diagnostics,
        tokens,
    }
}

struct Outcome {
    tokens: Vec<SemToken>,
    diags: Vec<Diagnostic>,
    binds: Vec<String>,
}

fn classify(sent: &[Tok], defined: &HashSet<String>) -> Outcome {
    let bare = strip_dot(sent);
    if bare.is_empty() {
        return Outcome {
            tokens: Vec::new(),
            diags: Vec::new(),
            binds: Vec::new(),
        };
    }
    if let Some(hit) = exact_when(sent, bare, defined) {
        return hit;
    }
    if let Some(hit) = exact_patterns(sent, bare, defined, false) {
        return hit;
    }
    if let Some(hit) = synonym(sent, bare, defined) {
        return hit;
    }
    if let Some(hit) = near(sent, bare) {
        return hit;
    }
    if starts_with_stem(bare) {
        return fallback(sent, bare, defined);
    }
    unknown(sent)
}

fn exact_when(sent: &[Tok], bare: &[Tok], defined: &HashSet<String>) -> Option<Outcome> {
    if bare.len() < 2 || !eq_word(&bare[0], "When") || !eq_word(&bare[1], "clicked") {
        return None;
    }
    let mut i = 2;
    while i < bare.len() && bare[i].text == "," {
        i += 1;
    }
    let hit = ACTION_PATTERNS
        .iter()
        .find_map(|parts| try_parts(&bare[i..], parts, true, defined))?;
    let mut paints = vec![None; sent.len()];
    let base = sentence_offset(sent, bare);
    paints[base] = Some((Class::Action, 0));
    paints[base + 1] = Some((Class::Action, 0));
    for (k, paint) in hit.paints.iter().enumerate() {
        paints[base + i + k] = *paint;
    }
    let diags = name_diags(&bare[i..], &hit.name_uses, defined);
    Some(finish(sent, &paints, diags, hit.binds))
}

struct Exact {
    paints: Vec<Option<(Class, u32)>>,
    binds: Vec<String>,
    name_uses: Vec<usize>,
}

fn exact_patterns(
    sent: &[Tok],
    bare: &[Tok],
    defined: &HashSet<String>,
    action: bool,
) -> Option<Outcome> {
    let patterns: &[&[Part]] = if action { ACTION_PATTERNS } else { PATTERNS };
    for parts in patterns {
        if let Some(hit) = try_parts(bare, parts, action, defined) {
            let mut paints = vec![None; sent.len()];
            let base = sentence_offset(sent, bare);
            for (k, paint) in hit.paints.iter().enumerate() {
                paints[base + k] = *paint;
            }
            let diags = name_diags(bare, &hit.name_uses, defined);
            return Some(finish(sent, &paints, diags, hit.binds));
        }
    }
    None
}

fn try_parts(
    bare: &[Tok],
    parts: &[Part],
    action: bool,
    defined: &HashSet<String>,
) -> Option<Exact> {
    let mut i = 0;
    let mut paints = vec![None; bare.len()];
    let mut binds = Vec::new();
    let mut name_uses = Vec::new();
    for (pi, part) in parts.iter().enumerate() {
        i = skip_commas(bare, i);
        match *part {
            Part::W(w) => {
                let t = bare.get(i)?;
                if !eq_word(t, w) {
                    return None;
                }
                paints[i] = Some(paint_frame(w, action));
                i += 1;
            }
            Part::Name { intro } => {
                let end = gap_end(bare, i, parts, pi)?;
                if name_of(&bare[i..end]).is_none() {
                    return None;
                }
                let name = name_of(&bare[i..end]).unwrap();
                paint_span(&mut paints, bare, i, end, defined, true, intro, &binds);
                if intro {
                    binds.push(name);
                } else {
                    name_uses.push(i);
                }
                i = end;
            }
            Part::Expr => {
                let end = gap_end(bare, i, parts, pi)?;
                if end == i {
                    return None;
                }
                paint_span(&mut paints, bare, i, end, defined, false, false, &binds);
                i = end;
            }
        }
    }
    i = skip_commas(bare, i);
    if i != bare.len() {
        return None;
    }
    Some(Exact {
        paints,
        binds,
        name_uses,
    })
}

fn gap_end(bare: &[Tok], from: usize, parts: &[Part], pi: usize) -> Option<usize> {
    if let Some(anchor) = next_anchor(parts, pi) {
        let mut j = from;
        while j < bare.len() {
            if bare[j].kind == Kind::Word && eq_word(&bare[j], anchor) {
                return if j == from { None } else { Some(j) };
            }
            j += 1;
        }
        None
    } else if from < bare.len() {
        Some(bare.len())
    } else {
        None
    }
}

fn next_anchor(parts: &[Part], pi: usize) -> Option<&'static str> {
    parts[pi + 1..].iter().find_map(|p| match p {
        Part::W(w) => Some(*w),
        _ => None,
    })
}

fn paint_span(
    paints: &mut [Option<(Class, u32)>],
    bare: &[Tok],
    start: usize,
    end: usize,
    defined: &HashSet<String>,
    is_name: bool,
    intro: bool,
    binds: &[String],
) {
    for k in start..end {
        let t = &bare[k];
        paints[k] = match t.kind {
            Kind::Punct => None,
            Kind::String | Kind::Number => Some((Class::Value, MOD_LITERAL)),
            Kind::Word => Some(paint_word(t, defined, binds, is_name, intro, start, bare)),
        };
    }
}

fn paint_word(
    t: &Tok,
    defined: &HashSet<String>,
    binds: &[String],
    is_name: bool,
    intro: bool,
    start: usize,
    bare: &[Tok],
) -> (Class, u32) {
    if matches!(
        t.text.to_ascii_lowercase().as_str(),
        "yes" | "no" | "nothing"
    ) {
        return (Class::Value, MOD_LITERAL);
    }
    if is_article(t) {
        return (Class::Stem, 0);
    }
    if intro
        || binds.iter().any(|b| b == &t.text)
        || defined.iter().any(|d| d == &t.text)
        || t.text == "it"
    {
        return (Class::Value, MOD_NAME);
    }
    if is_name {
        return (Class::Unrecognized, 0);
    }
    if is_frame(&t.text) {
        return (Class::Stem, 0);
    }
    let prev = bare[start..]
        .iter()
        .take_while(|p| p.start < t.start)
        .filter(|p| p.kind == Kind::Word)
        .last();
    if prev.is_some_and(is_article) {
        return (Class::Value, MOD_NAME);
    }
    (Class::Unrecognized, 0)
}

fn paint_frame(w: &str, action: bool) -> (Class, u32) {
    let low = w.to_ascii_lowercase();
    if action && matches!(low.as_str(), "add" | "subtract" | "change") {
        (Class::Action, 0)
    } else {
        (Class::Stem, 0)
    }
}

fn name_diags(bare: &[Tok], uses: &[usize], defined: &HashSet<String>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for idx in uses {
        let Some(name) = bare
            .get(*idx)
            .and_then(|_| name_of(&bare[*idx..bare.len().min(*idx + 3)]))
        else {
            continue;
        };
        // The name token is the non-article word at or just after idx.
        let tok = bare[*idx..]
            .iter()
            .find(|t| t.kind == Kind::Word && !is_article(t) && t.text == name)
            .unwrap_or(&bare[*idx]);
        if defined.iter().any(|d| d.eq_ignore_ascii_case(&name)) {
            continue;
        }
        out.push(undefined_name(tok, &name, defined));
    }
    out
}

fn undefined_name(tok: &Tok, written: &str, defined: &HashSet<String>) -> Diagnostic {
    let mut best: Option<(usize, String)> = None;
    for name in defined {
        let d = char_lev(written, name);
        if best.as_ref().map(|(bd, _)| d < *bd).unwrap_or(true) {
            best = Some((d, name.clone()));
        }
    }
    if let Some((dist, name)) = best {
        if dist == 1 {
            let title = format!("Did you mean: \"{name}\"?");
            return diag_tok(
                tok,
                "JB1001",
                &format!("name is not defined. {title}"),
                Some(title),
                Some(name),
            );
        }
    }
    diag_tok(tok, "JB1001", "name is not defined", None, None)
}

fn synonym(sent: &[Tok], bare: &[Tok], defined: &HashSet<String>) -> Option<Outcome> {
    for row in ROWS {
        let Some(caps) = match_row(bare, row.slots) else {
            continue;
        };
        let fresh = caps
            .name
            .as_ref()
            .is_none_or(|n| !defined.iter().any(|d| d.eq_ignore_ascii_case(n)));
        let ok = match row.when {
            When::Always => true,
            When::Fresh => fresh,
            When::Bound => !fresh,
        };
        if !ok {
            continue;
        }
        let suggestion = row
            .template
            .replace("{name}", caps.name.as_deref().unwrap_or(""))
            .replace("{expr}", &caps.expr);
        let title = format!("Did you mean: \"{suggestion}\"?");
        let message = format!("unknown sentence. {title}");
        let diag = diag_span(sent, "JB1001", &message, Some(title), Some(suggestion));
        return Some(rough(sent, vec![diag], Vec::new()));
    }
    None
}

fn near(sent: &[Tok], bare: &[Tok]) -> Option<Outcome> {
    let mut best: Option<(u8, u8, String)> = None;
    for pat in NEAR {
        if let Some(dist) = align_cost(bare, pat.parts) {
            if !(1..=2).contains(&dist) {
                continue;
            }
            let Some(holes) = align_holes(bare, pat.parts, dist) else {
                continue;
            };
            if holes.len() != pat.holes {
                continue;
            }
            let suggestion = fill(pat.template, &holes);
            let replace = best
                .as_ref()
                .map(|(d, n, _)| dist < *d || (dist == *d && pat.n < *n))
                .unwrap_or(true);
            if replace {
                best = Some((dist, pat.n, suggestion));
            }
        }
    }
    let (_, _, suggestion) = best?;
    let title = format!("Did you mean: \"{suggestion}\"?");
    let diag = diag_span(
        sent,
        "JB1001",
        &format!("unknown sentence. {title}"),
        Some(title),
        Some(suggestion),
    );
    Some(rough(sent, vec![diag], Vec::new()))
}

fn fallback(sent: &[Tok], bare: &[Tok], defined: &HashSet<String>) -> Outcome {
    let mut paints = vec![None; sent.len()];
    let base = sentence_offset(sent, bare);
    for (k, t) in bare.iter().enumerate() {
        paints[base + k] = Some(fallback_class(t, k == 0, defined));
    }
    finish(sent, &paints, Vec::new(), Vec::new())
}

fn fallback_class(t: &Tok, first: bool, defined: &HashSet<String>) -> (Class, u32) {
    match t.kind {
        Kind::String | Kind::Number => (Class::Value, MOD_LITERAL),
        Kind::Punct => (Class::Stem, 0),
        Kind::Word => {
            if first && (CATALOG_STEMS.contains(&t.text.as_str()) || t.text == "When") {
                return (Class::Stem, 0);
            }
            if matches!(t.text.as_str(), "When" | "clicked") {
                return (Class::Action, 0);
            }
            if defined.iter().any(|d| d == &t.text) || t.text == "it" {
                return (Class::Value, MOD_NAME);
            }
            if is_frame(&t.text) || is_article(t) {
                return (Class::Stem, 0);
            }
            (Class::Value, MOD_NAME)
        }
    }
}

fn unknown(sent: &[Tok]) -> Outcome {
    let message = format!("unknown sentence. legal here: {LEGAL_STEMS}");
    let diag = diag_span(sent, "JB1001", &message, None, None);
    rough(sent, vec![diag], Vec::new())
}

fn rough(sent: &[Tok], diags: Vec<Diagnostic>, binds: Vec<String>) -> Outcome {
    let mut paints = vec![None; sent.len()];
    for (k, t) in sent.iter().enumerate() {
        paints[k] = match t.kind {
            Kind::String | Kind::Number => Some((Class::Value, MOD_LITERAL)),
            Kind::Word => Some((Class::Unrecognized, 0)),
            Kind::Punct => None,
        };
    }
    finish(sent, &paints, diags, binds)
}

fn finish(
    sent: &[Tok],
    paints: &[Option<(Class, u32)>],
    diags: Vec<Diagnostic>,
    binds: Vec<String>,
) -> Outcome {
    let mut tokens = Vec::new();
    for (t, paint) in sent.iter().zip(paints) {
        let Some((class, modifiers)) = paint else {
            continue;
        };
        if t.kind == Kind::Punct && *class == Class::Stem {
            continue;
        }
        tokens.push(SemToken {
            line: t.line,
            start: t.start,
            length: t.end.saturating_sub(t.start),
            class: *class,
            modifiers: *modifiers,
            text: t.text.clone(),
        });
    }
    Outcome {
        tokens,
        diags,
        binds,
    }
}

fn starts_with_stem(bare: &[Tok]) -> bool {
    let Some(first) = bare.iter().find(|t| t.kind == Kind::Word) else {
        return false;
    };
    CATALOG_STEMS.contains(&first.text.as_str())
        || (bare
            .iter()
            .filter(|t| t.kind == Kind::Word)
            .nth(1)
            .is_some_and(|w| w.text == "screen")
            && first
                .text
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_uppercase()))
}

#[derive(Clone, Copy)]
enum Part {
    W(&'static str),
    Name { intro: bool },
    Expr,
}

const PATTERNS: &[&[Part]] = &[
    &[Part::Name { intro: true }, Part::W("screen")],
    &[
        Part::W("Start"),
        Part::W("with"),
        Part::Name { intro: true },
        Part::W("at"),
        Part::Expr,
    ],
    &[Part::W("Show"), Part::W("a"), Part::Expr, Part::W("button")],
    &[
        Part::W("Show"),
        Part::W("an"),
        Part::Expr,
        Part::W("button"),
    ],
    &[
        Part::W("Show"),
        Part::Expr,
        Part::W("as"),
        Part::W("the"),
        Part::W("title"),
    ],
    &[
        Part::W("Add"),
        Part::Expr,
        Part::W("to"),
        Part::Name { intro: false },
    ],
    &[
        Part::W("Subtract"),
        Part::Expr,
        Part::W("from"),
        Part::Name { intro: false },
    ],
    &[
        Part::W("Change"),
        Part::Name { intro: false },
        Part::W("to"),
        Part::Expr,
    ],
    &[Part::W("Say"), Part::Expr],
    &[
        Part::W("Remember"),
        Part::W("the"),
        Part::Name { intro: true },
        Part::W("as"),
        Part::Expr,
    ],
    &[
        Part::W("Remember"),
        Part::Name { intro: true },
        Part::W("as"),
        Part::Expr,
    ],
    &[
        Part::W("For"),
        Part::W("each"),
        Part::Name { intro: true },
        Part::W("in"),
        Part::Expr,
    ],
    &[Part::W("If"), Part::Expr],
    &[Part::W("Otherwise"), Part::Expr],
    &[Part::W("Answer"), Part::Expr],
    &[Part::W("Stop"), Part::W("because"), Part::Expr],
    &[Part::W("Look"), Part::W("at"), Part::Expr],
    &[Part::W("From"), Part::Expr],
    &[Part::W("To"), Part::Name { intro: true }],
    &[
        Part::W("A"),
        Part::Name { intro: true },
        Part::W("has"),
        Part::Expr,
    ],
    &[
        Part::W("An"),
        Part::Name { intro: true },
        Part::W("has"),
        Part::Expr,
    ],
    &[
        Part::W("A"),
        Part::Name { intro: true },
        Part::W("is"),
        Part::Expr,
    ],
    &[
        Part::W("An"),
        Part::Name { intro: true },
        Part::W("is"),
        Part::Expr,
    ],
    &[
        Part::W("A"),
        Part::Name { intro: true },
        Part::W("can"),
        Part::Expr,
    ],
    &[Part::W("It"), Part::W("can"), Part::Expr],
    &[Part::W("It"), Part::W("has"), Part::Expr],
    &[
        Part::W("Its"),
        Part::Name { intro: true },
        Part::W("is"),
        Part::Expr,
    ],
    &[
        Part::W("Number"),
        Part::W("each"),
        Part::Name { intro: true },
    ],
    &[
        Part::W("Keep"),
        Part::W("each"),
        Part::Name { intro: true },
        Part::W("where"),
        Part::Expr,
    ],
    &[
        Part::W("Count"),
        Part::W("each"),
        Part::Name { intro: true },
        Part::W("into"),
        Part::Expr,
    ],
    &[Part::W("Order"), Part::W("by"), Part::Expr],
    &[
        Part::W("Write"),
        Part::W("each"),
        Part::Name { intro: true },
        Part::W("as"),
        Part::Expr,
    ],
    &[
        Part::W("Call"),
        Part::W("the"),
        Part::W("result"),
        Part::Name { intro: true },
    ],
];

const ACTION_PATTERNS: &[&[Part]] = &[
    &[
        Part::W("add"),
        Part::Expr,
        Part::W("to"),
        Part::Name { intro: false },
    ],
    &[
        Part::W("subtract"),
        Part::Expr,
        Part::W("from"),
        Part::Name { intro: false },
    ],
    &[
        Part::W("change"),
        Part::Name { intro: false },
        Part::W("to"),
        Part::Expr,
    ],
];

#[derive(Clone, Copy)]
enum Slot {
    W(&'static str),
    Name,
    Expr,
}

#[derive(Clone, Copy)]
enum When {
    Always,
    Fresh,
    Bound,
}

struct Row {
    slots: &'static [Slot],
    when: When,
    template: &'static str,
}

const ROWS: &[Row] = &[
    Row {
        slots: &[Slot::W("Set"), Slot::Name, Slot::W("to"), Slot::Expr],
        when: When::Fresh,
        template: "Start with {name} at {expr}.",
    },
    Row {
        slots: &[Slot::W("Set"), Slot::Name, Slot::W("to"), Slot::Expr],
        when: When::Bound,
        template: "Change {name} to {expr}.",
    },
    Row {
        slots: &[Slot::W("Print"), Slot::Expr],
        when: When::Always,
        template: "Say {expr}.",
    },
    Row {
        slots: &[Slot::W("Let"), Slot::Name, Slot::W("be"), Slot::Expr],
        when: When::Always,
        template: "Remember {name} as {expr}.",
    },
    Row {
        slots: &[Slot::W("Increment"), Slot::Name],
        when: When::Always,
        template: "Add 1 to {name}.",
    },
    Row {
        slots: &[Slot::W("Decrement"), Slot::Name],
        when: When::Always,
        template: "Subtract 1 from {name}.",
    },
    Row {
        slots: &[Slot::Name, Slot::W("becomes"), Slot::Expr],
        when: When::Always,
        template: "Change {name} to {expr}.",
    },
    Row {
        slots: &[Slot::W("Show"), Slot::W("title"), Slot::Expr],
        when: When::Always,
        template: "Show {expr} as the title.",
    },
    Row {
        slots: &[Slot::W("true")],
        when: When::Always,
        template: "yes.",
    },
    Row {
        slots: &[Slot::W("false")],
        when: When::Always,
        template: "no.",
    },
    Row {
        slots: &[Slot::Name, Slot::W("+"), Slot::Expr],
        when: When::Always,
        template: "Add {expr} to {name}.",
    },
    Row {
        slots: &[Slot::W("{"), Slot::Name, Slot::W("}")],
        when: When::Bound,
        template: "the {name}.",
    },
    Row {
        slots: &[Slot::W("When"), Slot::Name],
        when: When::Always,
        template: "When clicked,",
    },
    Row {
        slots: &[Slot::W("Int")],
        when: When::Always,
        template: "a whole number.",
    },
    Row {
        slots: &[Slot::W("Whole")],
        when: When::Always,
        template: "a whole number.",
    },
    Row {
        slots: &[Slot::W("Float")],
        when: When::Always,
        template: "a decimal.",
    },
    Row {
        slots: &[Slot::W("Decimal")],
        when: When::Always,
        template: "a decimal.",
    },
    Row {
        slots: &[Slot::W("Bool")],
        when: When::Always,
        template: "yes or no.",
    },
    Row {
        slots: &[Slot::W("Flag")],
        when: When::Always,
        template: "yes or no.",
    },
];

struct Caps {
    name: Option<String>,
    expr: String,
}

fn match_row(bare: &[Tok], slots: &[Slot]) -> Option<Caps> {
    let mut i = 0;
    let mut name = None;
    let mut expr = String::new();
    for slot in slots {
        i = skip_commas(bare, i);
        match *slot {
            Slot::W(w) => {
                let t = bare.get(i)?;
                if t.text != w && !eq_word(t, w) {
                    return None;
                }
                i += 1;
            }
            Slot::Name => {
                let t = bare.get(i)?;
                if t.kind != Kind::Word {
                    return None;
                }
                name = Some(t.text.clone());
                i += 1;
            }
            Slot::Expr => {
                if i >= bare.len() {
                    return None;
                }
                expr = crate::lex::join_tokens(&bare[i..]);
                i = bare.len();
            }
        }
    }
    i = skip_commas(bare, i);
    if i != bare.len() {
        return None;
    }
    Some(Caps { name, expr })
}

struct Near {
    n: u8,
    parts: &'static [NearPart],
    holes: usize,
    template: &'static str,
}

#[derive(Clone, Copy)]
enum NearPart {
    W(&'static str),
    H,
}

const NEAR: &[Near] = &[
    Near {
        n: 2,
        parts: &[
            NearPart::W("Start"),
            NearPart::W("with"),
            NearPart::H,
            NearPart::W("at"),
            NearPart::H,
        ],
        holes: 2,
        template: "Start with {0} at {1}.",
    },
    Near {
        n: 3,
        parts: &[
            NearPart::W("Show"),
            NearPart::H,
            NearPart::W("as"),
            NearPart::W("the"),
            NearPart::W("title"),
        ],
        holes: 1,
        template: "Show {0} as the title.",
    },
    Near {
        n: 4,
        parts: &[
            NearPart::W("Show"),
            NearPart::W("a"),
            NearPart::H,
            NearPart::W("button"),
        ],
        holes: 1,
        template: "Show a {0} button.",
    },
    Near {
        n: 4,
        parts: &[
            NearPart::W("Show"),
            NearPart::W("an"),
            NearPart::H,
            NearPart::W("button"),
        ],
        holes: 1,
        template: "Show an {0} button.",
    },
    Near {
        n: 6,
        parts: &[
            NearPart::W("Add"),
            NearPart::H,
            NearPart::W("to"),
            NearPart::H,
        ],
        holes: 2,
        template: "Add {0} to {1}.",
    },
    Near {
        n: 7,
        parts: &[
            NearPart::W("Subtract"),
            NearPart::H,
            NearPart::W("from"),
            NearPart::H,
        ],
        holes: 2,
        template: "Subtract {0} from {1}.",
    },
    Near {
        n: 8,
        parts: &[
            NearPart::W("Change"),
            NearPart::H,
            NearPart::W("to"),
            NearPart::H,
        ],
        holes: 2,
        template: "Change {0} to {1}.",
    },
    Near {
        n: 9,
        parts: &[NearPart::W("Say"), NearPart::H],
        holes: 1,
        template: "Say {0}.",
    },
    Near {
        n: 10,
        parts: &[
            NearPart::W("Remember"),
            NearPart::W("the"),
            NearPart::H,
            NearPart::W("as"),
            NearPart::H,
        ],
        holes: 2,
        template: "Remember the {0} as {1}.",
    },
    Near {
        n: 10,
        parts: &[
            NearPart::W("Remember"),
            NearPart::H,
            NearPart::W("as"),
            NearPart::H,
        ],
        holes: 2,
        template: "Remember {0} as {1}.",
    },
];

fn align_cost(toks: &[Tok], parts: &[NearPart]) -> Option<u8> {
    let mut memo = HashMap::new();
    let cost = align_rec(toks, parts, 0, 0, &mut memo);
    if cost <= 2 {
        Some(cost)
    } else {
        None
    }
}

fn align_rec(
    toks: &[Tok],
    parts: &[NearPart],
    ti: usize,
    pi: usize,
    memo: &mut HashMap<(usize, usize), u8>,
) -> u8 {
    if let Some(v) = memo.get(&(ti, pi)) {
        return *v;
    }
    let cost = if ti < toks.len() && toks[ti].text == "," {
        align_rec(toks, parts, ti + 1, pi, memo)
    } else if pi == parts.len() {
        toks[ti..]
            .iter()
            .filter(|t| t.text != "," && t.text != ".")
            .count() as u8
    } else if ti == toks.len() {
        parts[pi..]
            .iter()
            .map(|p| match p {
                NearPart::W(_) => 1,
                NearPart::H => 2,
            })
            .sum::<u8>()
    } else {
        let mut best = 9u8;
        match parts[pi] {
            NearPart::W(w) => {
                let d = word_cost(&toks[ti], w);
                best = best.min(d.saturating_add(align_rec(toks, parts, ti + 1, pi + 1, memo)));
            }
            NearPart::H => {
                best = best.min(align_rec(toks, parts, ti + 1, pi + 1, memo));
            }
        }
        best = best.min(1u8.saturating_add(align_rec(toks, parts, ti + 1, pi, memo)));
        let skip: u8 = match parts[pi] {
            NearPart::W(_) => 1,
            NearPart::H => 2,
        };
        best = best.min(skip.saturating_add(align_rec(toks, parts, ti, pi + 1, memo)));
        best
    };
    memo.insert((ti, pi), cost);
    cost
}

fn align_holes(toks: &[Tok], parts: &[NearPart], expect: u8) -> Option<Vec<String>> {
    let mut holes = Vec::new();
    if recon(toks, parts, 0, 0, expect, &mut holes) {
        Some(holes)
    } else {
        None
    }
}

fn recon(
    toks: &[Tok],
    parts: &[NearPart],
    ti: usize,
    pi: usize,
    expect: u8,
    holes: &mut Vec<String>,
) -> bool {
    if ti < toks.len() && toks[ti].text == "," {
        return recon(toks, parts, ti + 1, pi, expect, holes);
    }
    let mut memo = HashMap::new();
    let here = align_rec(toks, parts, ti, pi, &mut memo);
    if here != expect {
        return false;
    }
    if pi == parts.len() {
        return toks[ti..].iter().all(|t| t.text == "," || t.text == ".");
    }
    if ti == toks.len() {
        return false;
    }
    match parts[pi] {
        NearPart::W(w) if word_cost(&toks[ti], w) == 0 => {
            let rest = align_rec(toks, parts, ti + 1, pi + 1, &mut HashMap::new());
            if rest == expect && recon(toks, parts, ti + 1, pi + 1, expect, holes) {
                return true;
            }
        }
        NearPart::H => {
            let rest = align_rec(toks, parts, ti + 1, pi + 1, &mut HashMap::new());
            if rest == expect {
                holes.push(toks[ti].text.clone());
                if recon(toks, parts, ti + 1, pi + 1, expect, holes) {
                    return true;
                }
                holes.pop();
            }
        }
        _ => {}
    }
    if let NearPart::W(w) = parts[pi] {
        let d = word_cost(&toks[ti], w);
        if d > 0 && d <= expect {
            let rest = align_rec(toks, parts, ti + 1, pi + 1, &mut HashMap::new());
            if d.saturating_add(rest) == expect && recon(toks, parts, ti + 1, pi + 1, rest, holes) {
                return true;
            }
        }
    }
    if expect >= 1 {
        let rest = align_rec(toks, parts, ti, pi + 1, &mut HashMap::new());
        let skip: u8 = match parts[pi] {
            NearPart::W(_) => 1,
            NearPart::H => 2,
        };
        if skip <= expect
            && skip.saturating_add(rest) == expect
            && recon(toks, parts, ti, pi + 1, rest, holes)
        {
            return true;
        }
        let rest = align_rec(toks, parts, ti + 1, pi, &mut HashMap::new());
        if 1u8.saturating_add(rest) == expect && recon(toks, parts, ti + 1, pi, rest, holes) {
            return true;
        }
    }
    false
}

fn word_cost(tok: &Tok, w: &str) -> u8 {
    if tok.kind != Kind::Word {
        return 3;
    }
    if eq_word(tok, w) {
        return 0;
    }
    let d = char_lev(&tok.text, w);
    if d > 2 {
        3
    } else {
        d as u8
    }
}

fn fill(template: &str, holes: &[String]) -> String {
    let mut out = template.to_string();
    for (i, hole) in holes.iter().enumerate() {
        out = out.replace(&format!("{{{i}}}"), hole);
    }
    out
}

fn scan_overflow(lines: &[Line]) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for line in lines {
        for (i, t) in line.tokens.iter().enumerate() {
            if t.kind != Kind::Number || t.text.contains('.') || !overflows_i64(&t.text) {
                continue;
            }
            let digits = canonical_digits(&t.text);
            let unary =
                i > 0 && (line.tokens[i - 1].text == "-" || eq_word(&line.tokens[i - 1], "minus"));
            if unary && digits == "9223372036854775808" {
                let prev = &line.tokens[i - 1];
                out.push(Diagnostic {
                    line: prev.line,
                    start: prev.start,
                    end_line: t.line,
                    end: t.end,
                    code: "JB0004".into(),
                    message: "this integer does not fit in Int. the minimum value is Int.min"
                        .into(),
                    fix_title: Some("Write Int.min".into()),
                    fix_text: Some("Int.min".into()),
                });
            } else {
                out.push(diag_tok(
                    t,
                    "JB0004",
                    "this integer does not fit in Int",
                    None,
                    None,
                ));
            }
        }
    }
    out
}

fn overflows_i64(digits: &str) -> bool {
    let d = canonical_digits(digits);
    let max = "9223372036854775807";
    d.len() > max.len() || (d.len() == max.len() && d.as_str() > max)
}

fn canonical_digits(digits: &str) -> String {
    let d = digits.trim_start_matches('0');
    if d.is_empty() {
        "0".into()
    } else {
        d.to_string()
    }
}

fn scan_secrets(lines: &[Line]) -> Vec<Diagnostic> {
    let mut secrets = HashSet::new();
    let mut out = Vec::new();
    for line in lines {
        let toks = &line.tokens;
        let mut reported = false;
        for i in 0..toks.len() {
            if let Some(found) = binding_at(toks, i) {
                if found.literal {
                    push_unique(
                        &mut out,
                        diag_tok(found.lit, "JB4101", "hardcoded secret literal", None, None),
                    );
                }
                secrets.insert(found.name);
            }
            if !reported && (eq_word_at(toks, i, "Say") || eq_word_at(toks, i, "print")) {
                if let Some(tok) = secret_use(&toks[i..sentence_end(toks, i)], &secrets) {
                    push_unique(
                        &mut out,
                        diag_tok(
                            tok,
                            "JB2021",
                            "secret value cannot be described, interpolated, or printed",
                            None,
                            None,
                        ),
                    );
                    reported = true;
                }
            }
            if !reported && description_of_secret(toks, i, &secrets) {
                push_unique(
                    &mut out,
                    diag_tok(
                        &toks[i],
                        "JB2021",
                        "secret value cannot be described, interpolated, or printed",
                        None,
                        None,
                    ),
                );
                reported = true;
            }
            if !reported && toks[i].kind == Kind::String {
                if secrets
                    .iter()
                    .any(|name| toks[i].text.contains(&format!("{{{name}}}")))
                {
                    push_unique(
                        &mut out,
                        diag_tok(
                            &toks[i],
                            "JB2021",
                            "secret value cannot be described, interpolated, or printed",
                            None,
                            None,
                        ),
                    );
                    reported = true;
                }
            }
        }
    }
    out
}

struct Bound<'a> {
    name: String,
    literal: bool,
    lit: &'a Tok,
}

fn binding_at<'a>(toks: &'a [Tok], i: usize) -> Option<Bound<'a>> {
    if eq_word_at(toks, i, "let") {
        let name = word_at(toks, i + 1)?;
        if !eq_word_at(toks, i + 2, "be") {
            return None;
        }
        return secret_value(name, toks, i + 3);
    }
    if eq_word_at(toks, i, "Remember") {
        let mut j = i + 1;
        if eq_word_at(toks, j, "the") {
            j += 1;
        }
        let name = word_at(toks, j)?;
        if !eq_word_at(toks, j + 1, "as") {
            return None;
        }
        return secret_value(name, toks, j + 2);
    }
    if eq_word_at(toks, i, "Start") && eq_word_at(toks, i + 1, "with") {
        let name = word_at(toks, i + 2)?;
        if !eq_word_at(toks, i + 3, "at") {
            return None;
        }
        return secret_value(name, toks, i + 4);
    }
    if toks
        .get(i)
        .is_some_and(|t| SECRET_TYPES.iter().any(|s| t.text == *s))
    {
        let lit = toks[i + 1..].iter().find(|t| t.kind == Kind::String)?;
        if lit.line != toks[i].line {
            return None;
        }
        return Some(Bound {
            name: toks[i].text.clone(),
            literal: true,
            lit,
        });
    }
    None
}

fn secret_value<'a>(name: &Tok, toks: &'a [Tok], value: usize) -> Option<Bound<'a>> {
    let name_text = name.text.clone();
    if let Some(lit) = toks.get(value).filter(|t| t.kind == Kind::String) {
        if is_secret_name(&name_text) || hardcoded_literal(&lit.text) {
            return Some(Bound {
                name: name_text,
                literal: true,
                lit,
            });
        }
    }
    if toks
        .get(value)
        .is_some_and(|t| SECRET_TYPES.iter().any(|s| t.text == *s))
    {
        let anchor = toks.get(value).unwrap();
        if let Some(lit) = toks[value..].iter().find(|t| t.kind == Kind::String) {
            return Some(Bound {
                name: name_text,
                literal: true,
                lit,
            });
        }
        return Some(Bound {
            name: name_text,
            literal: false,
            lit: anchor,
        });
    }
    None
}

fn secret_use<'a>(toks: &'a [Tok], secrets: &HashSet<String>) -> Option<&'a Tok> {
    for t in toks {
        if t.kind == Kind::Word
            && secrets.iter().any(|s| s.eq_ignore_ascii_case(&t.text))
            && !eq_word(t, "Say")
            && !eq_word(t, "print")
        {
            return Some(t);
        }
        if t.kind == Kind::String && secrets.iter().any(|s| t.text.contains(&format!("{{{s}}}"))) {
            return Some(t);
        }
    }
    None
}

fn description_of_secret(toks: &[Tok], i: usize, secrets: &HashSet<String>) -> bool {
    if !eq_word_at(toks, i, "description") {
        return false;
    }
    if i >= 2
        && toks[i - 1].text == "."
        && secrets
            .iter()
            .any(|s| s.eq_ignore_ascii_case(&toks[i - 2].text))
    {
        return true;
    }
    if eq_word_at(toks, i.saturating_sub(1), "the")
        || i == 0
        || eq_word_at(toks, i.saturating_sub(1), "the")
    {
        let mut j = i + 1;
        if eq_word_at(toks, j, "of") {
            j += 1;
            if eq_word_at(toks, j, "the") {
                j += 1;
            }
            if let Some(name) = word_at(toks, j) {
                return secrets.iter().any(|s| s.eq_ignore_ascii_case(&name.text));
            }
        }
    }
    false
}

fn is_secret_name(name: &str) -> bool {
    SECRET_NAMES.iter().any(|s| s.eq_ignore_ascii_case(name))
}

fn hardcoded_literal(raw: &str) -> bool {
    let inner = raw.trim_matches('"');
    inner.starts_with("sk-") || inner.starts_with("sk_live_") || inner.starts_with("sk_test_")
}

fn word_at(toks: &[Tok], i: usize) -> Option<&Tok> {
    toks.get(i).filter(|t| t.kind == Kind::Word)
}

fn eq_word_at(toks: &[Tok], i: usize, w: &str) -> bool {
    toks.get(i).is_some_and(|t| eq_word(t, w))
}

fn sentence_end(toks: &[Tok], i: usize) -> usize {
    toks.iter()
        .enumerate()
        .skip(i)
        .find(|(_, t)| t.text == ".")
        .map(|(n, _)| n)
        .unwrap_or(toks.len())
}

fn checker_diags(src: &str) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    match jb_check::parse(src) {
        Err(e) => out.push(from_parse(&e)),
        Ok(_) => {
            if let Ok(analysis) = jb_check::total::analyze(src, "buffer") {
                for err in analysis.errors {
                    out.push(from_value(&err, src));
                }
            }
            if let Ok(core) = jb_check::check::core_check(src, "buffer") {
                for err in core {
                    out.push(from_value(&err, src));
                }
            }
        }
    }
    out
}

fn from_parse(e: &jb_check::ParseError) -> Diagnostic {
    let line = e.line.saturating_sub(1) as u32;
    let start = e.col.saturating_sub(1) as u32;
    let (end, fix_title, fix_text) = if let Some(edit) = &e.edit {
        (
            edit.end_col.saturating_sub(1) as u32,
            Some(
                e.hint
                    .clone()
                    .unwrap_or_else(|| format!("Write {}", edit.text)),
            ),
            Some(edit.text.clone()),
        )
    } else {
        (start + 1, None, None)
    };
    let mut message = e.msg.clone();
    if let Some(hint) = &e.hint {
        if !message.contains(hint.as_str()) {
            message = format!("{message}. {hint}");
        }
    }
    Diagnostic {
        line,
        start,
        end_line: line,
        end,
        code: e.code.clone(),
        message,
        fix_title,
        fix_text,
    }
}

fn from_value(v: &serde_json::Value, src: &str) -> Diagnostic {
    let line = v["line"].as_u64().unwrap_or(1).saturating_sub(1) as u32;
    let end_line = v["end_line"]
        .as_u64()
        .map(|n| n.saturating_sub(1) as u32)
        .unwrap_or(line);
    let start = v["col"]
        .as_u64()
        .map(|n| n.saturating_sub(1) as u32)
        .unwrap_or(0);
    let end = v["end_col"]
        .as_u64()
        .map(|n| n.saturating_sub(1) as u32)
        .unwrap_or_else(|| line_len(src, end_line));
    Diagnostic {
        line,
        start,
        end_line,
        end,
        code: v["code"].as_str().unwrap_or("JB1001").to_string(),
        message: v["message"].as_str().unwrap_or("").to_string(),
        fix_title: None,
        fix_text: None,
    }
}

fn highlight_v2(src: &str) -> Vec<SemToken> {
    let Ok(toks) = jb_check::lex::lex(src) else {
        return Vec::new();
    };
    let lines: Vec<&str> = src.split('\n').collect();
    let mut out = Vec::new();
    for t in toks {
        let (class, modifiers) = match t.kind {
            jb_check::lex::Kind::Int
            | jb_check::lex::Kind::Float
            | jb_check::lex::Kind::Text
            | jb_check::lex::Kind::TextHead
            | jb_check::lex::Kind::TextMid
            | jb_check::lex::Kind::TextTail => (Class::Value, MOD_LITERAL),
            jb_check::lex::Kind::LName | jb_check::lex::Kind::UName => (Class::Value, MOD_NAME),
            jb_check::lex::Kind::Lit if t.value.chars().any(|c| c.is_ascii_alphabetic()) => {
                (Class::Stem, 0)
            }
            _ => continue,
        };
        let line = t.line.saturating_sub(1) as u32;
        let text = lines.get(line as usize).copied().unwrap_or("");
        let start = utf16_at(text, t.col.saturating_sub(1));
        out.push(SemToken {
            line,
            start,
            length: t.value.encode_utf16().count() as u32,
            class,
            modifiers,
            text: t.value,
        });
    }
    out
}

fn line_len(src: &str, line: u32) -> u32 {
    src.split('\n')
        .nth(line as usize)
        .map(|l| l.encode_utf16().count() as u32)
        .unwrap_or(0)
}

fn utf16_at(line: &str, char_idx: usize) -> u32 {
    line.chars()
        .take(char_idx)
        .map(|c| if (c as u32) > 0xFFFF { 2 } else { 1 })
        .sum()
}

fn split_sentences(toks: &[Tok]) -> Vec<&[Tok]> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, t) in toks.iter().enumerate() {
        if t.text == "." {
            out.push(&toks[start..=i]);
            start = i + 1;
        }
    }
    if start < toks.len() {
        out.push(&toks[start..]);
    }
    out
}

fn strip_dot(sent: &[Tok]) -> &[Tok] {
    if sent.last().is_some_and(|t| t.text == ".") {
        &sent[..sent.len() - 1]
    } else {
        sent
    }
}

fn sentence_offset(sent: &[Tok], bare: &[Tok]) -> usize {
    if bare.is_empty() {
        return 0;
    }
    sent.iter()
        .position(|t| t.start == bare[0].start && t.line == bare[0].line)
        .unwrap_or(0)
}

fn skip_commas(toks: &[Tok], mut i: usize) -> usize {
    while i < toks.len() && toks[i].text == "," {
        i += 1;
    }
    i
}

fn eq_word(t: &Tok, w: &str) -> bool {
    t.kind == Kind::Word && t.text.eq_ignore_ascii_case(w)
}

fn is_article(t: &Tok) -> bool {
    matches!(t.text.to_ascii_lowercase().as_str(), "a" | "an" | "the")
}

fn name_of(toks: &[Tok]) -> Option<String> {
    let words: Vec<&Tok> = toks
        .iter()
        .filter(|t| t.kind == Kind::Word && !is_article(t))
        .collect();
    if words.len() == 1 {
        Some(words[0].text.clone())
    } else {
        None
    }
}

fn is_frame(word: &str) -> bool {
    matches!(
        word.to_ascii_lowercase().as_str(),
        "start"
            | "with"
            | "at"
            | "show"
            | "as"
            | "title"
            | "button"
            | "say"
            | "remember"
            | "for"
            | "each"
            | "in"
            | "if"
            | "otherwise"
            | "to"
            | "given"
            | "answer"
            | "look"
            | "from"
            | "number"
            | "keep"
            | "where"
            | "order"
            | "by"
            | "highest"
            | "first"
            | "lowest"
            | "write"
            | "try"
            | "call"
            | "result"
            | "stop"
            | "because"
            | "add"
            | "subtract"
            | "change"
            | "plus"
            | "minus"
            | "times"
            | "divided"
            | "and"
            | "or"
            | "not"
            | "is"
            | "of"
            | "has"
            | "can"
            | "do"
            | "these"
            | "one"
            | "be"
            | "it"
            | "its"
            | "when"
            | "clicked"
            | "works"
            | "fails"
            | "followed"
            | "new"
            | "line"
            | "list"
            | "table"
            | "empty"
            | "whole"
            | "yes"
            | "no"
            | "nothing"
            | "item"
            | "applied"
            | "through"
            | "places"
            | "shown"
            | "changed"
            | "words"
            | "lines"
            | "entries"
            | "trimmed"
            | "last"
            | "split"
            | "on"
            | "joined"
            | "starts"
            | "into"
            | "called"
            | "than"
            | "less"
            | "more"
            | "least"
            | "most"
            | "else"
            | "text"
            | "decimal"
            | "group"
            | "screen"
            | "index"
    )
}

fn char_lev(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().flat_map(|c| c.to_lowercase()).collect();
    let b: Vec<char> = b.chars().flat_map(|c| c.to_lowercase()).collect();
    let n = a.len();
    let m = b.len();
    let mut prev: Vec<usize> = (0..=m).collect();
    let mut cur = vec![0; m + 1];
    for i in 1..=n {
        cur[0] = i;
        for j in 1..=m {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[m]
}

fn diag_tok(
    t: &Tok,
    code: &str,
    message: &str,
    title: Option<String>,
    fix: Option<String>,
) -> Diagnostic {
    Diagnostic {
        line: t.line,
        start: t.start,
        end_line: t.line,
        end: t.end,
        code: code.into(),
        message: message.into(),
        fix_title: title,
        fix_text: fix,
    }
}

fn diag_span(
    sent: &[Tok],
    code: &str,
    message: &str,
    title: Option<String>,
    fix: Option<String>,
) -> Diagnostic {
    let first = &sent[0];
    let last = sent.last().unwrap_or(first);
    Diagnostic {
        line: first.line,
        start: first.start,
        end_line: last.line,
        end: last.end,
        code: code.into(),
        message: message.into(),
        fix_title: title,
        fix_text: fix,
    }
}

fn push_unique(out: &mut Vec<Diagnostic>, diag: Diagnostic) {
    if out
        .iter()
        .any(|e| e.code == diag.code && e.line == diag.line && e.start == diag.start)
    {
        return;
    }
    out.push(diag);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format_source;

    fn classes(src: &str) -> Vec<(String, Class, u32)> {
        analyze(src)
            .tokens
            .into_iter()
            .map(|t| (t.text, t.class, t.modifiers))
            .collect()
    }

    #[test]
    fn screen_button_classes() {
        let src = "\
Start with count at 0.
Show a \"+\" button. When clicked, add 1 to count.
";
        let got = classes(src);
        let want = [
            ("Start".to_string(), Class::Stem, 0),
            ("with".to_string(), Class::Stem, 0),
            ("count".to_string(), Class::Value, MOD_NAME),
            ("at".to_string(), Class::Stem, 0),
            ("0".to_string(), Class::Value, MOD_LITERAL),
            ("Show".to_string(), Class::Stem, 0),
            ("a".to_string(), Class::Stem, 0),
            ("\"+\"".to_string(), Class::Value, MOD_LITERAL),
            ("button".to_string(), Class::Stem, 0),
            ("When".to_string(), Class::Action, 0),
            ("clicked".to_string(), Class::Action, 0),
            ("add".to_string(), Class::Action, 0),
            ("1".to_string(), Class::Value, MOD_LITERAL),
            ("to".to_string(), Class::Stem, 0),
            ("count".to_string(), Class::Value, MOD_NAME),
        ];
        assert_eq!(got, want);
    }

    #[test]
    fn set_count_quick_fix_when_undefined() {
        let report = analyze("Set count to 0.\n");
        let d = report
            .diagnostics
            .iter()
            .find(|d| d.message.contains("unknown sentence"))
            .unwrap();
        assert_eq!(d.fix_text.as_deref(), Some("Start with count at 0."));
        assert_eq!(
            d.fix_title.as_deref(),
            Some("Did you mean: \"Start with count at 0.\"?")
        );
    }

    #[test]
    fn set_count_changes_a_defined_name() {
        let report = analyze("Start with count at 0.\nSet count to 1.\n");
        let d = report.diagnostics.iter().find(|d| d.line == 1).unwrap();
        assert_eq!(d.fix_text.as_deref(), Some("Change count to 1."));
    }

    #[test]
    fn missing_with_is_distance_one() {
        let report = analyze("Start count at 0.\n");
        let d = report
            .diagnostics
            .iter()
            .find(|d| d.message.contains("Did you mean"))
            .unwrap();
        assert_eq!(d.fix_text.as_deref(), Some("Start with count at 0."));
    }

    #[test]
    fn secret_and_overflow_codes() {
        let src = "\
Remember the password as \"hunter2-secret-value\".
Say the password.
Remember the n as 9223372036854775808.
Remember the low as -9223372036854775808.
";
        let report = analyze(src);
        let codes: Vec<_> = report.diagnostics.iter().map(|d| d.code.clone()).collect();
        assert!(codes.iter().any(|c| c == "JB4101"), "{codes:?}");
        assert!(codes.iter().any(|c| c == "JB2021"), "{codes:?}");
        assert!(
            codes.iter().filter(|c| c.as_str() == "JB0004").count() >= 2,
            "{codes:?}"
        );
        let min = analyze(src)
            .diagnostics
            .into_iter()
            .find(|d| d.fix_text.as_deref() == Some("Int.min"))
            .unwrap();
        assert!(min.message.contains("Int.min"));
    }

    #[test]
    fn v2_checker_reports_bool_and() {
        let src = "to main\n  1 and true\n";
        let report = analyze(src);
        assert!(
            report.diagnostics.iter().any(|d| d.code == "JB2016"),
            "{:?}",
            report.diagnostics
        );
    }

    #[test]
    fn v2_format_does_not_rewrite_lowercase() {
        let src = "-- the smallest program\nto main\n  print(\"hello, world\")\n";
        let once = format_source(src).unwrap();
        assert!(once.contains("to main"), "{once}");
        assert!(once.contains("print(\"hello, world\")"), "{once}");
        assert!(!once.contains("Say "), "{once}");
        assert_eq!(format_source(&once).unwrap(), once);
        let messy = "-- the smallest program\n\n\nto main\n  print(\"hello, world\")   \n";
        let cleaned = format_source(messy).unwrap();
        assert_eq!(format_source(&cleaned).unwrap(), cleaned);
        assert!(cleaned.contains("to main\n"));
        assert!(!cleaned.contains("   \n"));
    }

    #[test]
    fn prose_indent_and_idempotency() {
        let messy = "\
Counter   screen.
Start  with   count    at   0.

To greet:
    Say \"hi\".
Show a \"+\" button.   When clicked, add 1 to count.
";
        let once = format_source(messy).unwrap();
        assert!(once.contains("Counter screen.\n"), "{once}");
        assert!(once.contains("Start with count at 0.\n"), "{once}");
        assert!(once.contains("  Say \"hi\".\n"), "{once}");
        assert!(
            once.contains("Show a \"+\" button. When clicked, add 1 to count.\n"),
            "{once}"
        );
        assert!(!once.contains("    Say"), "{once}");
        assert_eq!(format_source(&once).unwrap(), once);
    }
}
