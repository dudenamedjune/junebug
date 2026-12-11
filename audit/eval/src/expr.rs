//! Expression parser for the operator chain in grammar/syntax.ebnf.
//! Used to show precedence (`not` versus `is`) as trees, not as a second grammar.

use crate::extract::Op;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    OrElse,
    Or,
    And,
    Is,
    IsNot,
    Lt,
    Le,
    Gt,
    Ge,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Int(i64),
    Bool(bool),
    Nothing,
    Name(String),
    Not(Box<Expr>),
    Neg(Box<Expr>),
    Try(Box<Expr>),
    Fail(Box<Expr>),
    Bin(BinOp, Box<Expr>, Box<Expr>),
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Not,
    Try,
    Fail,
    OrElse,
    Or,
    And,
    IsNot,
    Is,
    Lt,
    Le,
    Gt,
    Ge,
    Plus,
    Minus,
    Star,
    Slash,
    Mod,
    True,
    False,
    Nothing,
    LParen,
    RParen,
    Int(i64),
    Name(String),
}

pub fn parse_expr(src: &str) -> Result<Expr, String> {
    let mut lx = Lexer { s: src, i: 0 };
    let e = parse_expression(&mut lx)?;
    lx.skip();
    if lx.i != src.len() {
        return Err(format!("leftover at {}", lx.i));
    }
    Ok(e)
}

pub fn shape(e: &Expr) -> String {
    match e {
        Expr::Int(n) => n.to_string(),
        Expr::Bool(b) => b.to_string(),
        Expr::Nothing => "nothing".into(),
        Expr::Name(n) => n.clone(),
        Expr::Not(x) => format!("not({})", shape(x)),
        Expr::Neg(x) => format!("neg({})", shape(x)),
        Expr::Try(x) => format!("try({})", shape(x)),
        Expr::Fail(x) => format!("fail({})", shape(x)),
        Expr::Bin(op, l, r) => format!("{op:?}({},{})", shape(l), shape(r)),
    }
}

struct Lexer<'a> {
    s: &'a str,
    i: usize,
}

impl<'a> Lexer<'a> {
    fn skip(&mut self) {
        while let Some(c) = self.rest().chars().next() {
            if c == ' ' || c == '\n' || c == '\t' {
                self.i += c.len_utf8();
            } else {
                break;
            }
        }
    }

    fn rest(&self) -> &'a str {
        &self.s[self.i..]
    }

    fn bump(&mut self, n: usize) {
        self.i += n;
    }

    fn phrase(&mut self, phrase: &str) -> bool {
        self.skip();
        let rest = self.rest();
        if rest.starts_with(phrase) {
            let after = rest[phrase.len()..].chars().next();
            if after.is_none_or(|c| !is_name_char(c)) {
                self.bump(phrase.len());
                return true;
            }
        }
        false
    }

    fn next(&mut self) -> Option<Tok> {
        self.skip();
        if self.i >= self.s.len() {
            return None;
        }
        // Phrases are one token, single space only (§4.3).
        if self.phrase("or else") {
            return Some(Tok::OrElse);
        }
        if self.phrase("is not") {
            return Some(Tok::IsNot);
        }
        let rest = self.rest();
        let words: &[(&str, Tok)] = &[
            ("nothing", Tok::Nothing),
            ("false", Tok::False),
            ("true", Tok::True),
            ("fail", Tok::Fail),
            ("and", Tok::And),
            ("not", Tok::Not),
            ("try", Tok::Try),
            ("mod", Tok::Mod),
            ("or", Tok::Or),
            ("is", Tok::Is),
        ];
        for (w, t) in words {
            if rest.starts_with(w) {
                let after = rest[w.len()..].chars().next();
                if after.is_none_or(|c| !is_name_char(c)) {
                    self.bump(w.len());
                    return Some(t.clone());
                }
            }
        }
        let c = rest.chars().next().unwrap();
        match c {
            '(' => {
                self.bump(1);
                Some(Tok::LParen)
            }
            ')' => {
                self.bump(1);
                Some(Tok::RParen)
            }
            '+' => {
                self.bump(1);
                Some(Tok::Plus)
            }
            '-' => {
                self.bump(1);
                Some(Tok::Minus)
            }
            '*' => {
                self.bump(1);
                Some(Tok::Star)
            }
            '/' => {
                self.bump(1);
                Some(Tok::Slash)
            }
            '<' => {
                if rest.starts_with("<=") {
                    self.bump(2);
                    Some(Tok::Le)
                } else {
                    self.bump(1);
                    Some(Tok::Lt)
                }
            }
            '>' => {
                if rest.starts_with(">=") {
                    self.bump(2);
                    Some(Tok::Ge)
                } else {
                    self.bump(1);
                    Some(Tok::Gt)
                }
            }
            '0'..='9' => {
                let start = self.i;
                while self.rest().chars().next().is_some_and(|c| c.is_ascii_digit()) {
                    self.bump(1);
                }
                if self.rest().starts_with('.')
                    && self.s[self.i + 1..].chars().next().is_some_and(|c| c.is_ascii_digit())
                {
                    return None; // float literals are outside the precedence trees
                }
                let n: i64 = self.s[start..self.i].parse().ok()?;
                Some(Tok::Int(n))
            }
            ch if is_name_start(ch) => {
                let start = self.i;
                self.bump(ch.len_utf8());
                while self.rest().chars().next().is_some_and(is_name_char) {
                    let n = self.rest().chars().next().map(|c| c.len_utf8()).unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    self.bump(n);
                }
                Some(Tok::Name(self.s[start..self.i].to_string()))
            }
            _ => None,
        }
    }
}

fn is_name_start(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_uppercase()
}

fn is_name_char(c: char) -> bool {
    is_name_start(c) || c.is_ascii_digit()
}

struct Parser<'a> {
    lx: Lexer<'a>,
    cur: Option<Tok>,
}

impl<'a> Parser<'a> {
    fn bump(&mut self) -> Result<(), String> {
        self.cur = match self.lx.next() {
            Some(t) => Some(t),
            None
                if self.lx.i < self.lx.s.len()
                    && self
                        .lx
                        .rest()
                        .chars()
                        .next()
                        .is_some_and(|c| !c.is_whitespace()) =>
            {
                return Err(format!("bad token at {}", self.lx.i));
            }
            None => None,
        };
        Ok(())
    }
}

fn parse_expression(lx: &mut Lexer) -> Result<Expr, String> {
    let mut p = Parser {
        cur: None,
        lx: Lexer { s: lx.s, i: lx.i },
    };
    p.bump()?;
    let e = parse_expr_p(&mut p)?;
    lx.i = p.lx.i;
    if p.cur.is_some() {
        return Err("unparsed tail".into());
    }
    Ok(e)
}

fn parse_expr_p(p: &mut Parser) -> Result<Expr, String> {
    if eat_tok(p, &Tok::Fail)? {
        let x = parse_expr_p(p)?;
        return Ok(Expr::Fail(Box::new(x)));
    }
    parse_orelse(p)
}

fn parse_orelse(p: &mut Parser) -> Result<Expr, String> {
    let left = parse_or(p)?;
    if eat_tok(p, &Tok::OrElse)? {
        let right = parse_expr_p(p)?;
        Ok(Expr::Bin(BinOp::OrElse, Box::new(left), Box::new(right)))
    } else {
        Ok(left)
    }
}

fn parse_or(p: &mut Parser) -> Result<Expr, String> {
    let mut left = parse_and(p)?;
    while eat_tok(p, &Tok::Or)? {
        let right = parse_and(p)?;
        left = Expr::Bin(BinOp::Or, Box::new(left), Box::new(right));
    }
    Ok(left)
}

fn parse_and(p: &mut Parser) -> Result<Expr, String> {
    let mut left = parse_not(p)?;
    while eat_tok(p, &Tok::And)? {
        let right = parse_not(p)?;
        left = Expr::Bin(BinOp::And, Box::new(left), Box::new(right));
    }
    Ok(left)
}

fn parse_not(p: &mut Parser) -> Result<Expr, String> {
    if eat_tok(p, &Tok::Not)? {
        Ok(Expr::Not(Box::new(parse_not(p)?)))
    } else {
        parse_cmp(p)
    }
}

fn parse_cmp(p: &mut Parser) -> Result<Expr, String> {
    let left = parse_add(p)?;
    let op = match &p.cur {
        Some(Tok::Is) => Some(BinOp::Is),
        Some(Tok::IsNot) => Some(BinOp::IsNot),
        Some(Tok::Lt) => Some(BinOp::Lt),
        Some(Tok::Le) => Some(BinOp::Le),
        Some(Tok::Gt) => Some(BinOp::Gt),
        Some(Tok::Ge) => Some(BinOp::Ge),
        _ => None,
    };
    if let Some(op) = op {
        p.bump()?;
        let right = parse_add(p)?;
        if matches!(
            p.cur,
            Some(Tok::Is | Tok::IsNot | Tok::Lt | Tok::Le | Tok::Gt | Tok::Ge)
        ) {
            return Err("JB1001 comparison does not chain".into());
        }
        Ok(Expr::Bin(op, Box::new(left), Box::new(right)))
    } else {
        Ok(left)
    }
}

fn parse_add(p: &mut Parser) -> Result<Expr, String> {
    let mut left = parse_mul(p)?;
    loop {
        let op = match &p.cur {
            Some(Tok::Plus) => Some(BinOp::Add),
            Some(Tok::Minus) => Some(BinOp::Sub),
            _ => None,
        };
        let Some(op) = op else { break };
        p.bump()?;
        let right = parse_mul(p)?;
        left = Expr::Bin(op, Box::new(left), Box::new(right));
    }
    Ok(left)
}

fn parse_mul(p: &mut Parser) -> Result<Expr, String> {
    let mut left = parse_unary(p)?;
    loop {
        let op = match &p.cur {
            Some(Tok::Star) => Some(BinOp::Mul),
            Some(Tok::Slash) => Some(BinOp::Div),
            Some(Tok::Mod) => Some(BinOp::Mod),
            _ => None,
        };
        let Some(op) = op else { break };
        p.bump()?;
        let right = parse_unary(p)?;
        left = Expr::Bin(op, Box::new(left), Box::new(right));
    }
    Ok(left)
}

fn parse_unary(p: &mut Parser) -> Result<Expr, String> {
    if eat_tok(p, &Tok::Minus)? {
        Ok(Expr::Neg(Box::new(parse_unary(p)?)))
    } else if eat_tok(p, &Tok::Try)? {
        Ok(Expr::Try(Box::new(parse_unary(p)?)))
    } else {
        parse_primary(p)
    }
}

fn parse_primary(p: &mut Parser) -> Result<Expr, String> {
    match p.cur.clone() {
        Some(Tok::Int(n)) => {
            p.bump()?;
            Ok(Expr::Int(n))
        }
        Some(Tok::True) => {
            p.bump()?;
            Ok(Expr::Bool(true))
        }
        Some(Tok::False) => {
            p.bump()?;
            Ok(Expr::Bool(false))
        }
        Some(Tok::Nothing) => {
            p.bump()?;
            Ok(Expr::Nothing)
        }
        Some(Tok::Name(n)) => {
            p.bump()?;
            Ok(Expr::Name(n))
        }
        Some(Tok::LParen) => {
            p.bump()?;
            let e = parse_expr_p(p)?;
            if !eat_tok(p, &Tok::RParen)? {
                return Err("missing )".into());
            }
            Ok(e)
        }
        _ => Err("expected a primary".into()),
    }
}

fn eat_tok(p: &mut Parser, t: &Tok) -> Result<bool, String> {
    if p.cur.as_ref() == Some(t) {
        p.bump()?;
        Ok(true)
    } else {
        Ok(false)
    }
}

/// The parser's binary operators are the grammar's, minus the unary nodes.
pub fn parser_covers(ops: &[Op]) -> Vec<String> {
    let mut missing = Vec::new();
    for op in ops {
        let ok = match op.spec_name.as_str() {
            "fail" | "not" | "neg" | "try" | "orelse" | "or" | "and" | "is" | "isnot" | "lt"
            | "le" | "gt" | "ge" | "add" | "sub" | "mul" | "div" | "mod" => true,
            _ => false,
        };
        if !ok {
            missing.push(op.spec_name.clone());
        }
    }
    missing
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(src: &str) -> String {
        shape(&parse_expr(src).unwrap_or_else(|e| panic!("{src}: {e}")))
    }

    #[test]
    fn not_binds_looser_than_is() {
        // §5.4 level 5 is `not`, level 6 is `is`. Higher binds tighter.
        assert_eq!(tree("not a is b"), "not(Is(a,b))");
        assert_eq!(tree("not a is not b"), "not(IsNot(a,b))");
        assert_eq!(tree("not a < b"), "not(Lt(a,b))");
        assert_eq!(tree("(not a) is b"), "Is(not(a),b)");
        assert_eq!(tree("not not a"), "not(not(a))");
    }

    #[test]
    fn arithmetic_and_logic_follow_the_table() {
        assert_eq!(tree("a + b * c"), "Add(a,Mul(b,c))");
        assert_eq!(tree("a - b - c"), "Sub(Sub(a,b),c)");
        assert_eq!(tree("-a * b"), "Mul(neg(a),b)");
        assert_eq!(tree("a or b and c"), "Or(a,And(b,c))");
        assert_eq!(tree("not a and b"), "And(not(a),b)");
        assert_eq!(tree("a or else b or else c"), "OrElse(a,OrElse(b,c))");
        assert_eq!(tree("a or b or else c"), "OrElse(Or(a,b),c)");
        assert_eq!(tree("a or else b or c"), "OrElse(a,Or(b,c))");
        assert_eq!(tree("fail a or b"), "fail(Or(a,b))");
        assert_eq!(tree("a or else fail b"), "OrElse(a,fail(b))");
        assert_eq!(tree("try - a"), "try(neg(a))");
        assert_eq!(tree("- try a"), "neg(try(a))");
    }

    #[test]
    fn comparison_does_not_chain() {
        let err = parse_expr("a is b is c").unwrap_err();
        assert!(err.contains("JB1001"), "{err}");
    }
}
