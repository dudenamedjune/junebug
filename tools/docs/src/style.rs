//! Style gate for generated pages.
//! One thought per sentence, plain words, no filler.

const BANNED: &[&str] = &[
    "host plugin",
    "delve",
    "leverage",
    "robust",
    "seamless",
    "comprehensive",
    "landscape",
    "unlock",
    "elevate",
    "foster",
    "crucial",
    "pivotal",
    "tapestry",
    "utilize",
    "streamline",
    "furthermore",
    "moreover",
    "noteworthy",
    "holistic",
    "paradigm",
    "synergy",
    "unpack",
    "realm",
    "multifaceted",
    "it's worth",
    "in order to",
    "not only",
    "but also",
    "piece of cake",
    "at the end of the day",
    "bottom line",
    "on the same page",
    "don't",
    "can't",
    "won't",
    "it's",
    "isn't",
    "doesn't",
    "didn't",
    "aren't",
    "weren't",
    "wasn't",
    "haven't",
    "hasn't",
    "wouldn't",
    "shouldn't",
    "couldn't",
    "easily",
    "simply",
    "actually",
    "basically",
];

pub fn lint(path: &str, md: &str) -> Vec<String> {
    let mut problems = Vec::new();
    if !md.contains("spec: 0.2.0") {
        problems.push(format!("{path}: missing spec: 0.2.0"));
    }
    if !md.contains("sources:") {
        problems.push(format!("{path}: missing sources"));
    }
    if md.to_lowercase().contains("host plugin") {
        problems.push(format!("{path}: banned wording `host plugin`"));
    }
    let prose = prose_lines(md);
    for line in prose {
        let lower = line.to_lowercase();
        for word in BANNED {
            if lower.contains(word) {
                problems.push(format!("{path}: banned wording `{word}`"));
            }
        }
        if line.contains('—') {
            problems.push(format!("{path}: em dash"));
        }
        if line.contains(" but ") {
            problems.push(format!("{path}: contrast word: {line}"));
        }
        for sentence in sentences(&line) {
            let words = sentence.split_whitespace().count();
            if words > 25 {
                problems.push(format!("{path}: {words} words: {sentence}"));
            }
            if words == 0 {
                continue;
            }
            if sentence.contains(';') {
                problems.push(format!("{path}: semicolon: {sentence}"));
            }
        }
    }
    problems
}

fn prose_lines(md: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut fence = false;
    for line in md.lines() {
        let trim = line.trim();
        if trim.starts_with("```") {
            fence = !fence;
            continue;
        }
        if fence || trim.is_empty() {
            continue;
        }
        if trim.starts_with('#')
            || trim.starts_with('|')
            || trim.starts_with('>')
            || trim.starts_with('!')
            || trim.starts_with("spec:")
            || trim.starts_with("sources:")
            || trim.starts_with("<!--")
        {
            continue;
        }
        if is_link_item(trim) {
            continue;
        }
        out.push(trim.to_string());
    }
    out
}

fn is_link_item(trim: &str) -> bool {
    let body = trim.trim_start_matches(['-', '*']).trim();
    body.starts_with('[') && body.contains("](") && body.ends_with(')')
}

fn sentences(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        cur.push(chars[i]);
        let boundary = matches!(chars[i], '.' | '?' | '!')
            && chars.get(i + 1) == Some(&' ')
            && chars
                .get(i.wrapping_sub(1))
                .is_none_or(|c| !c.is_ascii_digit());
        if boundary {
            out.push(cur.trim().to_string());
            cur.clear();
            i += 1;
        }
        i += 1;
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}
