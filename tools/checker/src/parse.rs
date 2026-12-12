//! Recursive descent over the indentation tokens. The trees match tools/tree.py.
use crate::lex::{self, Kind, LexError, Tok};
use crate::node::{self, Node, Slot};

#[derive(Clone, Debug)]
pub struct Edit {
    pub line: usize,
    pub col: usize,
    pub end_col: usize,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct ParseError {
    pub msg: String,
    pub line: usize,
    pub col: usize,
    pub code: String,
    pub hint: Option<String>,
    pub edit: Option<Edit>,
}

impl ParseError {
    pub fn diagnostic(&self, file: &str) -> serde_json::Value {
        let mut d = serde_json::json!({
            "code": self.code,
            "severity": "error",
            "file": file,
            "line": self.line,
            "end_line": self.line,
            "col": self.col,
            "message": self.msg,
        });
        if let Some(hint) = &self.hint {
            d["because"] = serde_json::Value::String(hint.clone());
        }
        if let Some(edit) = &self.edit {
            d["fix"] = serde_json::json!({
                "title": self.hint.clone().unwrap_or_default(),
                "edits": [{
                    "line": edit.line,
                    "col": edit.col,
                    "end_col": edit.end_col,
                    "text": edit.text,
                }]
            });
        }
        d
    }
}

struct Fail {
    index: usize,
}

struct P<'a> {
    toks: &'a [Tok],
    i: usize,
    hard: Option<ParseError>,
}

pub fn parse(src: &str) -> Result<Node, ParseError> {
    if crate::english::is_controlled(src) {
        let legacy = crate::english::lower_source(src)?;
        return parse_legacy(&legacy);
    }
    parse_legacy(src)
}

fn parse_legacy(src: &str) -> Result<Node, ParseError> {
    let toks = match lex::lex(src) {
        Ok(t) => t,
        Err(e) => return Err(lex_error(src, e)),
    };
    let mut p = P { toks: &toks, i: 0, hard: None };
    let result = match p.module() {
        Ok(n) => {
            if p.i < toks.len() {
                Err(classify(&toks, p.i))
            } else {
                Ok(n)
            }
        }
        Err(Fail { index }) => Err(classify(&toks, index)),
    };
    if let Some(err) = p.hard {
        return Err(err);
    }
    result
}

fn lex_error(src: &str, e: LexError) -> ParseError {
    let line_text = src.split('\n').nth(e.line.saturating_sub(1)).unwrap_or("");
    let rest = line_text.get(e.col.saturating_sub(1)..).unwrap_or("");
    const FOREIGN: &[(&str, &str, Option<&str>)] = &[
        ("==", "`is`", Some("is")),
        ("!=", "`is not`", Some("is not")),
        ("&&", "`and`", Some("and")),
        ("||", "`or`", Some("or")),
        ("!", "`not`", Some("not")),
        ("%", "`mod`", Some("mod")),
        ("??", "`or else`", Some("or else")),
        ("->", "`gives`", Some("gives")),
        ("=", "`be` in `let x be …`, or `is one of` in a type", None),
        ("?", "`if … then … else …`", None),
    ];
    if e.msg.contains("unexpected character") {
        for (sp, words, repl) in FOREIGN {
            if rest.starts_with(sp) {
                return ParseError {
                    msg: format!("`{sp}` is another language's spelling"),
                    line: e.line,
                    col: e.col,
                    code: "JB0002".into(),
                    hint: Some(format!("write {words}")),
                    edit: repl.map(|r| Edit {
                        line: e.line,
                        col: e.col,
                        end_col: e.col + sp.len(),
                        text: r.into(),
                    }),
                };
            }
        }
    }
    ParseError { msg: e.msg, line: e.line, col: e.col, code: "JB0001".into(), hint: None, edit: None }
}

fn py_repr(s: &str) -> String {
    // Python repr of a str that contains no quotes or backslashes. Empty is ''.
    if s.chars().all(|c| c != '\'' && c != '\\' && c != '\n' && (c.is_ascii() && !c.is_control() || c == ' ')) {
        format!("'{s}'")
    } else {
        format!("{s:?}")
    }
}

fn classify(toks: &[Tok], index: usize) -> ParseError {
    const FOREIGN: &[(&str, &str, &str)] = &[
        ("var", "JB1003", "every binding is `let NAME be VALUE` and never changes"),
        ("const", "JB1005", "write `let NAME be VALUE`"),
        ("return", "JB1004", "a block's last line is its value; exit early with `guard CONDITION else VALUE`"),
        ("fn", "JB1005", "write `to NAME(params) gives Type`"),
        ("function", "JB1005", "write `to NAME(params) gives Type`"),
        ("def", "JB1005", "write `to NAME(params) gives Type`"),
        ("struct", "JB1005", "write `type NAME has` and list the fields below it"),
        ("class", "JB1005", "junebug has no classes; write `type NAME has` for a value type, `protocol NAME` for a shared shape"),
        ("enum", "JB1005", "write `type NAME is one of` and list the cases below it"),
        ("while", "JB1005", "junebug has no while loop; use `for each`, or recursion"),
        ("import", "JB1005", "write `use package.module`"),
        ("switch", "JB1005", "write `match VALUE` with one `pattern => result` arm per line"),
        ("null", "JB1005", "write `nothing`"),
        ("nil", "JB1005", "write `nothing`"),
        ("None", "JB1005", "write `nothing`"),
    ];
    let starts = |i: usize| {
        i == 0 || matches!(toks[i - 1].kind, Kind::Newline | Kind::Indent | Kind::Dedent | Kind::Blank)
    };
    if index < toks.len() {
        let tok = &toks[index];
        if tok.kind == Kind::LName && starts(index) {
            if let Some((_, code, hint)) = FOREIGN.iter().find(|(w, _, _)| *w == tok.value) {
                return ParseError {
                    msg: format!("`{}` is not a junebug word", tok.value),
                    line: tok.line,
                    col: tok.col,
                    code: (*code).into(),
                    hint: Some((*hint).into()),
                    edit: None,
                };
            }
        }
        if index > 0 && toks[index - 1].kind == Kind::LName && starts(index - 1) {
            let first = &toks[index - 1];
            if tok.value == "be" || tok.value == "=" {
                return ParseError {
                    msg: format!("`{} be ...` reassigns a binding", first.value),
                    line: first.line,
                    col: first.col,
                    code: "JB1002".into(),
                    hint: Some("junebug has no reassignment; bindings never change. make a new binding with `let`, or fold with `reduce`".into()),
                    edit: None,
                };
            }
            if let Some((_, code, hint)) = FOREIGN.iter().find(|(w, _, _)| *w == first.value) {
                return ParseError {
                    msg: format!("`{}` is not a junebug word", first.value),
                    line: first.line,
                    col: first.col,
                    code: (*code).into(),
                    hint: Some((*hint).into()),
                    edit: None,
                };
            }
        }
        ParseError {
            msg: format!("unexpected {}", py_repr(&tok.value)),
            line: tok.line,
            col: tok.col,
            code: "JB1001".into(),
            hint: None,
            edit: None,
        }
    } else {
        let line = toks.last().map(|t| t.line).unwrap_or(1);
        ParseError {
            msg: "unexpected 'end of file'".into(),
            line,
            col: 1,
            code: "JB1001".into(),
            hint: None,
            edit: None,
        }
    }
}

impl<'a> P<'a> {
    fn eof(&self) -> bool {
        self.i >= self.toks.len()
    }
    fn cur(&self) -> Option<&Tok> {
        self.toks.get(self.i)
    }
    fn fail(&self) -> Result<Node, Fail> {
        Err(Fail { index: self.i.min(self.toks.len()) })
    }
    fn reject(&mut self, err: ParseError) -> Fail {
        if self.hard.is_none() {
            self.hard = Some(err);
        }
        Fail { index: self.i.min(self.toks.len()) }
    }
    fn bump(&mut self) -> Tok {
        let t = self.toks[self.i].clone();
        self.i += 1;
        t
    }
    fn at_kind(&self, k: Kind) -> bool {
        self.cur().is_some_and(|t| t.kind == k)
    }
    fn at(&self, lit: &str) -> bool {
        self.cur().is_some_and(|t| t.kind == Kind::Lit && t.value == lit)
    }
    fn col_here(&self) -> i64 {
        self.cur().map(|t| t.col as i64).unwrap_or(1)
    }
    fn eat(&mut self, lit: &str) -> bool {
        if self.at(lit) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn expect(&mut self, lit: &str) -> Result<(), Fail> {
        if self.eat(lit) {
            Ok(())
        } else {
            Err(Fail { index: self.i })
        }
    }
    fn expect_kind(&mut self, k: Kind) -> Result<Tok, Fail> {
        if self.at_kind(k) {
            Ok(self.bump())
        } else {
            Err(Fail { index: self.i })
        }
    }
    fn note_of(&mut self) -> Result<Option<String>, Fail> {
        let note = if self.at_kind(Kind::Comment) { Some(self.bump().value) } else { None };
        self.expect_kind(Kind::Newline)?;
        Ok(note)
    }
    fn apply_note(&self, node: &Node, note: Option<String>) {
        if let Some(n) = note {
            node.set("note", node::s(n));
        }
    }

    fn module(&mut self) -> Result<Node, Fail> {
        let mut items = Vec::new();
        while !self.eof() {
            items.push(self.top_line()?);
        }
        let m = Node::new("module");
        m.set("items", node::ls(items));
        Ok(m)
    }

    fn top_line(&mut self) -> Result<Node, Fail> {
        if self.at_kind(Kind::Blank) {
            self.bump();
            return Ok(Node::new("blank"));
        }
        if self.at_kind(Kind::Comment) {
            let text = self.bump().value;
            self.expect_kind(Kind::Newline)?;
            let n = Node::new("comment");
            n.set("text", node::s(text));
            return Ok(n);
        }
        self.item()
    }

    fn item(&mut self) -> Result<Node, Fail> {
        let export = self.eat("export");
        let node = if self.at("use") {
            self.use_decl()?
        } else if self.at("test") {
            self.test_decl()?
        } else {
            self.decl(false)?
        };
        if export {
            node.set("export", node::b(true));
        }
        Ok(node)
    }

    fn decl(&mut self, in_type: bool) -> Result<Node, Fail> {
        if self.at("to") {
            self.fn_decl(in_type)
        } else if self.at("type") {
            self.type_decl()
        } else if self.at("protocol") {
            self.protocol_decl()
        } else if self.at("let") {
            self.let_decl()
        } else {
            self.fail()
        }
    }

    fn use_decl(&mut self) -> Result<Node, Fail> {
        self.expect("use")?;
        let mut path = vec![self.expect_kind(Kind::LName)?.value];
        while self.eat(".") {
            path.push(self.expect_kind(Kind::LName)?.value);
        }
        let n = Node::new("use");
        n.set("path", node::ss(path));
        if self.eat("as") {
            n.set("alias", node::s(self.expect_kind(Kind::LName)?.value));
        }
        let note = self.note_of()?;
        self.apply_note(&n, note);
        Ok(n)
    }

    fn let_decl(&mut self) -> Result<Node, Fail> {
        self.expect("let")?;
        let name = self.expect_kind(Kind::LName)?.value;
        let n = Node::new("let");
        n.set("name", node::s(name));
        if self.eat(":") {
            n.set("type", node::n(self.ty()?));
        }
        self.expect("be")?;
        n.set("value", node::n(self.expr()?));
        let note = self.note_of()?;
        self.apply_note(&n, note);
        Ok(n)
    }

    fn fn_head(&mut self) -> Result<Node, Fail> {
        self.expect("to")?;
        let name = self.expect_kind(Kind::LName)?.value;
        let n = Node::new("fn");
        n.set("name", node::s(name));
        let mut params = Vec::new();
        if self.eat("(") {
            if !self.at(")") {
                params.push(self.param()?);
                while self.eat(",") {
                    params.push(self.param()?);
                }
            }
            self.expect(")")?;
        }
        n.set("params", node::ls(params));
        if self.eat("gives") {
            n.set("gives", node::n(self.ty()?));
        }
        if self.eat("where") {
            let mut cs = Vec::new();
            loop {
                let var = self.expect_kind(Kind::UName)?.value;
                self.expect(":")?;
                let mut protocols = vec![self.expect_kind(Kind::UName)?.value];
                while self.eat("and") {
                    protocols.push(self.expect_kind(Kind::UName)?.value);
                }
                let c = Node::bare();
                c.set("var", node::s(var));
                c.set("protocols", node::ss(protocols));
                cs.push(c);
                if !self.eat(",") {
                    break;
                }
            }
            n.set("where", node::ls(cs));
        }
        Ok(n)
    }

    fn param(&mut self) -> Result<Node, Fail> {
        let name = self.expect_kind(Kind::LName)?.value;
        self.expect(":")?;
        let ty = self.ty()?;
        let n = Node::bare();
        n.set("name", node::s(name));
        n.set("type", node::n(ty));
        Ok(n)
    }

    fn fn_decl(&mut self, allow_req: bool) -> Result<Node, Fail> {
        let n = self.fn_head()?;
        let note = self.note_of()?;
        self.apply_note(&n, note);
        if self.at_kind(Kind::Indent) {
            n.set("body", node::ls(self.block()?));
        } else if !allow_req {
            return self.fail();
        }
        Ok(n)
    }

    fn type_header(&mut self, kind: &str) -> Result<(Node, Option<String>), Fail> {
        self.expect("type")?;
        let name = self.expect_kind(Kind::UName)?.value;
        let n = Node::new(kind);
        n.set("name", node::s(name));
        if self.eat("of") {
            let mut vars = vec![self.expect_kind(Kind::UName)?.value];
            while self.eat("and") {
                vars.push(self.expect_kind(Kind::UName)?.value);
            }
            n.set("vars", node::ss(vars));
        }
        if self.eat(":") {
            let mut cs = vec![self.expect_kind(Kind::UName)?.value];
            while self.eat(",") {
                cs.push(self.expect_kind(Kind::UName)?.value);
            }
            n.set("conforms", node::ss(cs));
        }
        Ok((n, None))
    }

    fn type_decl(&mut self) -> Result<Node, Fail> {
        self.expect("type")?;
        let name = self.expect_kind(Kind::UName)?.value;
        let mut vars = None;
        if self.eat("of") {
            let mut v = vec![self.expect_kind(Kind::UName)?.value];
            while self.eat("and") {
                v.push(self.expect_kind(Kind::UName)?.value);
            }
            vars = Some(v);
        }
        let mut conforms = None;
        if self.eat(":") {
            let mut c = vec![self.expect_kind(Kind::UName)?.value];
            while self.eat(",") {
                c.push(self.expect_kind(Kind::UName)?.value);
            }
            conforms = Some(c);
        }
        let kind = if self.eat("has") {
            "struct"
        } else if self.eat("is one of") {
            "enum"
        } else {
            return self.fail();
        };
        let n = Node::new(kind);
        n.set("name", node::s(name));
        if let Some(v) = vars {
            n.set("vars", node::ss(v));
        }
        if let Some(c) = conforms {
            n.set("conforms", node::ss(c));
        }
        let note = self.note_of()?;
        self.apply_note(&n, note);
        self.expect_kind(Kind::Indent)?;
        let mut members = Vec::new();
        while !self.at_kind(Kind::Dedent) {
            members.push(self.member_line(kind == "enum")?);
        }
        self.expect_kind(Kind::Dedent)?;
        if kind == "enum" {
            n.set("cases", node::ls(members));
        } else {
            n.set("members", node::ls(members));
        }
        Ok(n)
    }

    fn protocol_decl(&mut self) -> Result<Node, Fail> {
        self.expect("protocol")?;
        let name = self.expect_kind(Kind::UName)?.value;
        let n = Node::new("protocol");
        n.set("name", node::s(name));
        if self.eat(":") {
            let mut c = vec![self.expect_kind(Kind::UName)?.value];
            while self.eat(",") {
                c.push(self.expect_kind(Kind::UName)?.value);
            }
            n.set("conforms", node::ss(c));
        }
        let note = self.note_of()?;
        self.apply_note(&n, note);
        self.expect_kind(Kind::Indent)?;
        let mut members = Vec::new();
        while !self.at_kind(Kind::Dedent) {
            members.push(self.member_line(false)?);
        }
        self.expect_kind(Kind::Dedent)?;
        n.set("members", node::ls(members));
        Ok(n)
    }

    fn member_line(&mut self, case: bool) -> Result<Node, Fail> {
        if self.at_kind(Kind::Blank) {
            self.bump();
            return Ok(Node::new("blank"));
        }
        if self.at_kind(Kind::Comment) {
            let text = self.bump().value;
            self.expect_kind(Kind::Newline)?;
            let n = Node::new("comment");
            n.set("text", node::s(text));
            return Ok(n);
        }
        if case {
            self.case_decl()
        } else if self.at("let") {
            self.let_decl()
        } else if self.at("to") {
            self.fn_decl(true)
        } else if self.at_kind(Kind::LName) {
            self.field_decl()
        } else {
            self.fail()
        }
    }

    fn field_decl(&mut self) -> Result<Node, Fail> {
        let name = self.expect_kind(Kind::LName)?.value;
        self.expect(":")?;
        let ty = self.ty()?;
        let n = Node::new("field");
        n.set("name", node::s(name));
        n.set("type", node::n(ty));
        let note = self.note_of()?;
        self.apply_note(&n, note);
        Ok(n)
    }

    fn case_decl(&mut self) -> Result<Node, Fail> {
        let name = self.expect_kind(Kind::LName)?.value;
        let n = Node::new("case");
        n.set("name", node::s(name));
        if self.eat("(") {
            let mut params = Vec::new();
            if !self.at(")") {
                params.push(self.param()?);
                while self.eat(",") {
                    params.push(self.param()?);
                }
            }
            self.expect(")")?;
            n.set("params", node::ls(params));
        }
        let note = self.note_of()?;
        self.apply_note(&n, note);
        Ok(n)
    }

    fn test_decl(&mut self) -> Result<Node, Fail> {
        self.expect("test")?;
        let name = self.expect_kind(Kind::Text)?.value;
        let n = Node::new("test");
        n.set("name", node::s(name));
        let note = self.note_of()?;
        self.apply_note(&n, note);
        n.set("body", node::ls(self.block()?));
        Ok(n)
    }

    fn block(&mut self) -> Result<Vec<Node>, Fail> {
        self.expect_kind(Kind::Indent)?;
        let mut stmts = Vec::new();
        while !self.at_kind(Kind::Dedent) {
            if self.eof() {
                return Err(Fail { index: self.i });
            }
            stmts.push(self.stmt_line()?);
        }
        self.expect_kind(Kind::Dedent)?;
        if stmts.is_empty() {
            return Err(Fail { index: self.i });
        }
        Ok(stmts)
    }

    fn stmt_line(&mut self) -> Result<Node, Fail> {
        if self.at_kind(Kind::Blank) {
            self.bump();
            return Ok(Node::new("blank"));
        }
        if self.at_kind(Kind::Comment) {
            let text = self.bump().value;
            self.expect_kind(Kind::Newline)?;
            let n = Node::new("comment");
            n.set("text", node::s(text));
            return Ok(n);
        }
        self.stmt()
    }

    fn stmt(&mut self) -> Result<Node, Fail> {
        if self.at("let") {
            self.let_decl()
        } else if self.at("guard") {
            self.guard_stmt()
        } else if self.at("for each") {
            self.for_stmt()
        } else if self.at("if") {
            self.bump();
            let cond = self.expr()?;
            if self.at("then") {
                let e = self.inline_after(cond)?;
                let note = self.note_of()?;
                let n = Node::new("do");
                n.set("expr", node::n(e));
                self.apply_note(&n, note);
                Ok(n)
            } else {
                self.if_after(cond)
            }
        } else if self.at("match") {
            self.match_stmt()
        } else {
            let e = self.expr()?;
            let note = self.note_of()?;
            let n = Node::new("do");
            n.set("expr", node::n(e));
            self.apply_note(&n, note);
            Ok(n)
        }
    }

    fn guard_stmt(&mut self) -> Result<Node, Fail> {
        self.expect("guard")?;
        let cond = self.expr()?;
        self.expect("else")?;
        let els = self.expr()?;
        let n = Node::new("guard");
        n.set("cond", node::n(cond));
        n.set("else", node::n(els));
        let note = self.note_of()?;
        self.apply_note(&n, note);
        Ok(n)
    }

    fn for_stmt(&mut self) -> Result<Node, Fail> {
        self.expect("for each")?;
        let var = self.expect_kind(Kind::LName)?.value;
        self.expect("in")?;
        let iter = self.expr()?;
        let n = Node::new("for");
        n.set("var", node::s(var));
        n.set("iter", node::n(iter));
        let note = self.note_of()?;
        self.apply_note(&n, note);
        n.set("body", node::ls(self.block()?));
        Ok(n)
    }

    fn if_after(&mut self, cond: Node) -> Result<Node, Fail> {
        let note = self.note_of()?;
        let body = self.block()?;
        let br = Node::bare();
        br.set("cond", node::n(cond));
        br.set("body", node::ls(body));
        self.apply_note(&br, note);
        let n = Node::new("if");
        let mut branches = vec![br];
        while self.at("else") && self.toks.get(self.i + 1).is_some_and(|t| t.kind == Kind::Lit && t.value == "if") {
            self.bump();
            self.bump();
            let c = self.expr()?;
            let note = self.note_of()?;
            let body = self.block()?;
            let b = Node::bare();
            b.set("cond", node::n(c));
            b.set("body", node::ls(body));
            self.apply_note(&b, note);
            branches.push(b);
        }
        n.set("branches", node::ls(branches));
        if self.eat("else") {
            let note = self.note_of()?;
            n.set("else", node::ls(self.block()?));
            if let Some(note) = note {
                n.set("else_note", node::s(note));
            }
        }
        Ok(n)
    }

    fn match_stmt(&mut self) -> Result<Node, Fail> {
        self.expect("match")?;
        let subject = self.expr()?;
        let n = Node::new("match");
        n.set("subject", node::n(subject));
        let note = self.note_of()?;
        self.apply_note(&n, note);
        self.expect_kind(Kind::Indent)?;
        let mut arms = Vec::new();
        while !self.at_kind(Kind::Dedent) {
            arms.push(self.arm_line()?);
        }
        self.expect_kind(Kind::Dedent)?;
        n.set("arms", node::ls(arms));
        Ok(n)
    }

    fn arm_line(&mut self) -> Result<Node, Fail> {
        if self.at_kind(Kind::Blank) {
            self.bump();
            return Ok(Node::new("blank"));
        }
        if self.at_kind(Kind::Comment) {
            let text = self.bump().value;
            self.expect_kind(Kind::Newline)?;
            let n = Node::new("comment");
            n.set("text", node::s(text));
            return Ok(n);
        }
        let pattern = self.pattern()?;
        let guard = if self.at("if") {
            self.bump();
            Some(self.expr()?)
        } else {
            None
        };
        self.expect("=>")?;
        let n = Node::new("arm");
        n.set("pattern", node::n(pattern));
        if let Some(g) = guard {
            n.set("guard", node::n(g));
        }
        if self.at_kind(Kind::Comment) || self.at_kind(Kind::Newline) {
            let note = self.note_of()?;
            self.apply_note(&n, note);
            n.set("block", node::ls(self.block()?));
        } else {
            n.set("value", node::n(self.expr()?));
            let note = self.note_of()?;
            self.apply_note(&n, note);
        }
        Ok(n)
    }

    fn pattern(&mut self) -> Result<Node, Fail> {
        if self.at("_") {
            self.bump();
            return Ok(Node::new("pwild"));
        }
        if self.at("nothing") {
            self.bump();
            return Ok(Node::new("pnothing"));
        }
        if self.at("true") || self.at("false") {
            let v = self.bump().value == "true";
            let lit = Node::new("bool");
            lit.set("v", node::b(v));
            let n = Node::new("plit");
            n.set("value", node::n(lit));
            return Ok(n);
        }
        if self.at_kind(Kind::Text) {
            let v = self.bump().value;
            let lit = Node::new("text");
            let part = if v.is_empty() { vec![] } else { vec![text_part(&v)] };
            lit.set("parts", node::ls(part));
            let n = Node::new("plit");
            n.set("value", node::n(lit));
            return Ok(n);
        }
        if self.at("-") || self.at_kind(Kind::Int) {
            if self.at("-") {
                if let Some(nxt) = self.toks.get(self.i + 1) {
                    if nxt.kind == Kind::Int && nxt.value == "9223372036854775808" {
                        let line = self.cur().unwrap().line;
                        let col = self.cur().unwrap().col;
                        let end = nxt.col + nxt.value.len();
                        return Err(self.reject(ParseError {
                            msg: "this integer does not fit in Int. the minimum value is Int.min".into(),
                            line,
                            col,
                            code: "JB0004".into(),
                            hint: Some("write Int.min".into()),
                            edit: Some(Edit { line, col, end_col: end, text: "Int.min".into() }),
                        }));
                    }
                }
            }
            let neg = self.eat("-");
            let raw_tok = self.expect_kind(Kind::Int)?;
            let v: i64 = match raw_tok.value.parse::<i64>() {
                Ok(v) => v,
                Err(_) => {
                    return Err(self.reject(ParseError {
                        msg: "this integer does not fit in Int".into(),
                        line: raw_tok.line,
                        col: raw_tok.col,
                        code: "JB0004".into(),
                        hint: None,
                        edit: None,
                    }))
                }
            };
            let v = if neg { -v } else { v };
            let lit = Node::new("int");
            lit.set("v", node::i(v));
            let n = Node::new("plit");
            n.set("value", node::n(lit));
            return Ok(n);
        }
        let name = self.expect_kind(Kind::LName)?.value;
        let n = Node::new("pcase");
        n.set("name", node::s(name));
        if self.eat("(") {
            let mut binders = Vec::new();
            if !self.at(")") {
                binders.push(self.binder()?);
                while self.eat(",") {
                    binders.push(self.binder()?);
                }
            }
            self.expect(")")?;
            n.set("binders", node::ss(binders));
        }
        Ok(n)
    }

    fn binder(&mut self) -> Result<String, Fail> {
        if self.eat("_") {
            Ok("_".into())
        } else {
            Ok(self.expect_kind(Kind::LName)?.value)
        }
    }

    // ----- types -----
    fn ty(&mut self) -> Result<Node, Fail> {
        if self.at("(") {
            let save = self.i;
            self.bump();
            if self.eat(")") {
                self.expect("gives")?;
                let g = self.ty()?;
                let n = Node::new("tfn");
                n.set("params", node::ls(vec![]));
                n.set("gives", node::n(g));
                return Ok(n);
            }
            let first = self.ty()?;
            let fn_like = self.at(",") || (self.at(")") && self.toks.get(self.i + 1).is_some_and(|t| t.value == "gives"));
            if fn_like {
                let mut params = vec![first];
                while self.eat(",") {
                    params.push(self.ty()?);
                }
                self.expect(")")?;
                self.expect("gives")?;
                let g = self.ty()?;
                let n = Node::new("tfn");
                n.set("params", node::ls(params));
                n.set("gives", node::n(g));
                return Ok(n);
            }
            // grouped base. If we did not see `)`, rewind is unnecessary: first was a full type
            // and `)` should be next. If the lookahead was wrong, fail at the current token.
            if !self.at(")") && save > 0 {
                // keep going; expect handles it
            }
            self.expect(")")?;
            return self.maybe_or(first);
        }
        let base = self.base_type()?;
        self.maybe_or(base)
    }

    fn maybe_or(&mut self, base: Node) -> Result<Node, Fail> {
        if !self.eat("or") {
            return Ok(base);
        }
        if self.eat("nothing") {
            let n = Node::new("tmaybe");
            n.set("of", node::n(base));
            return Ok(n);
        }
        let err = self.base_type()?;
        let n = Node::new("tresult");
        n.set("ok", node::n(base));
        n.set("err", node::n(err));
        Ok(n)
    }

    fn base_type(&mut self) -> Result<Node, Fail> {
        if self.eat("(") {
            let t = self.ty()?;
            self.expect(")")?;
            return Ok(t);
        }
        let mut n = self.type_name()?;
        if self.eat("of") {
            let mut args = vec![self.type_arg()?];
            while self.eat("and") {
                args.push(self.type_arg()?);
            }
            n.set("args", node::ls(args));
        }
        Ok(n)
    }

    fn type_name(&mut self) -> Result<Node, Fail> {
        let mut module = None;
        if self.at_kind(Kind::LName) && self.toks.get(self.i + 1).is_some_and(|t| t.kind == Kind::Lit && t.value == ".") {
            module = Some(self.bump().value);
            self.bump();
        }
        let name = self.expect_kind(Kind::UName)?.value;
        let n = Node::new("tname");
        n.set("name", node::s(name));
        if let Some(m) = module {
            // Python inserts module before name? type_name sets name first then module.
            // JSON key order: k, name, module. We set name then module. Good.
            // Wait we already set name. Setting module after is correct.
            n.set("module", node::s(m));
        }
        Ok(n)
    }

    fn type_arg(&mut self) -> Result<Node, Fail> {
        if self.eat("(") {
            let t = self.ty()?;
            self.expect(")")?;
            Ok(t)
        } else {
            self.type_name()
        }
    }

    // ----- expressions -----
    fn expr(&mut self) -> Result<Node, Fail> {
        if self.eat("fail") {
            let x = self.expr()?;
            let n = Node::new("fail");
            n.set("x", node::n(x));
            return Ok(n);
        }
        if self.eat("if") {
            let cond = self.expr()?;
            return self.inline_after(cond);
        }
        self.orelse()
    }

    fn inline_after(&mut self, cond: Node) -> Result<Node, Fail> {
        self.expect("then")?;
        let a = self.expr()?;
        self.expect("else")?;
        let b = self.expr()?;
        let then_do = Node::new("do");
        then_do.set("expr", node::n(a));
        let br = Node::bare();
        br.set("cond", node::n(cond));
        br.set("body", node::ls(vec![then_do]));
        let n = Node::new("if");
        if b.k() == "if" {
            let mut branches = vec![br];
            branches.extend(b.list("branches"));
            n.set("branches", node::ls(branches));
            if b.has("else") {
                n.set("else", node::ls(b.list("else")));
            }
        } else {
            let else_do = Node::new("do");
            else_do.set("expr", node::n(b));
            n.set("branches", node::ls(vec![br]));
            n.set("else", node::ls(vec![else_do]));
        }
        Ok(n)
    }

    fn orelse(&mut self) -> Result<Node, Fail> {
        let left = self.or_expr()?;
        let col = self.col_here();
        if self.eat("or else") {
            let right = self.expr()?;
            Ok(bin("orelse", left, right, col))
        } else {
            Ok(left)
        }
    }

    fn or_expr(&mut self) -> Result<Node, Fail> {
        let mut acc = self.and_expr()?;
        loop {
            let col = self.col_here();
            if !self.eat("or") {
                break;
            }
            let r = self.and_expr()?;
            acc = bin("or", acc, r, col);
        }
        Ok(acc)
    }

    fn and_expr(&mut self) -> Result<Node, Fail> {
        let mut acc = self.not_expr()?;
        loop {
            let col = self.col_here();
            if !self.eat("and") {
                break;
            }
            let r = self.not_expr()?;
            acc = bin("and", acc, r, col);
        }
        Ok(acc)
    }

    fn not_expr(&mut self) -> Result<Node, Fail> {
        if self.eat("not") {
            let x = self.not_expr()?;
            let n = Node::new("not");
            n.set("x", node::n(x));
            Ok(n)
        } else {
            self.cmp()
        }
    }

    fn cmp(&mut self) -> Result<Node, Fail> {
        let left = self.add()?;
        let col = self.col_here();
        let op = if self.eat("is not") {
            Some("ne")
        } else if self.eat("is") {
            Some("eq")
        } else if self.eat("<=") {
            Some("le")
        } else if self.eat(">=") {
            Some("ge")
        } else if self.eat("<") {
            Some("lt")
        } else if self.eat(">") {
            Some("gt")
        } else {
            None
        };
        if let Some(op) = op {
            let right = self.add()?;
            Ok(bin(op, left, right, col))
        } else {
            Ok(left)
        }
    }

    fn add(&mut self) -> Result<Node, Fail> {
        let mut acc = self.mul()?;
        loop {
            let col = self.col_here();
            let op = if self.eat("+") {
                "add"
            } else if self.at("-") {
                self.bump();
                "sub"
            } else {
                break;
            };
            let r = self.mul()?;
            acc = bin(op, acc, r, col);
        }
        Ok(acc)
    }

    fn mul(&mut self) -> Result<Node, Fail> {
        let mut acc = self.unary()?;
        loop {
            let col = self.col_here();
            let op = if self.eat("*") {
                "mul"
            } else if self.eat("/") {
                "div"
            } else if self.eat("mod") {
                "mod"
            } else {
                break;
            };
            let r = self.unary()?;
            acc = bin(op, acc, r, col);
        }
        Ok(acc)
    }

    fn unary(&mut self) -> Result<Node, Fail> {
        if self.at("-") {
            if let Some(nxt) = self.toks.get(self.i + 1) {
                if nxt.kind == Kind::Int && nxt.value == "9223372036854775808" {
                    let line = self.cur().unwrap().line;
                    let col = self.cur().unwrap().col;
                    let end = nxt.col + nxt.value.len();
                    return Err(self.reject(ParseError {
                        msg: "this integer does not fit in Int. the minimum value is Int.min".into(),
                        line,
                        col,
                        code: "JB0004".into(),
                        hint: Some("write Int.min".into()),
                        edit: Some(Edit { line, col, end_col: end, text: "Int.min".into() }),
                    }));
                }
            }
            let col = self.col_here();
            self.bump();
            let x = self.unary()?;
            let n = Node::new("neg");
            n.set("x", node::n(x));
            n.set("_col", node::i(col));
            Ok(n)
        } else if self.eat("try") {
            let x = self.unary()?;
            let n = Node::new("try");
            n.set("x", node::n(x));
            Ok(n)
        } else {
            self.postfix()
        }
    }

    fn postfix(&mut self) -> Result<Node, Fail> {
        let mut acc = self.primary()?;
        loop {
            if self.eat(".") {
                let name = if self.at_kind(Kind::LName) || self.at_kind(Kind::UName) {
                    self.bump().value
                } else {
                    return self.fail();
                };
                let n = Node::new("member");
                n.set("obj", node::n(acc));
                n.set("name", node::s(name));
                acc = n;
            } else if self.eat("(") {
                let mut args = Vec::new();
                if !self.at(")") {
                    args.push(self.arg()?);
                    while self.eat(",") {
                        args.push(self.arg()?);
                    }
                }
                self.expect(")")?;
                let n = Node::new("call");
                n.set("fn", node::n(acc));
                n.set("args", node::ls(args));
                acc = n;
            } else if self.at("[") {
                let col = self.col_here();
                self.bump();
                let idx = self.expr()?;
                self.expect("]")?;
                let n = Node::new("index");
                n.set("obj", node::n(acc));
                n.set("idx", node::n(idx));
                n.set("_col", node::i(col));
                acc = n;
            } else if self.eat("with") {
                self.expect("(")?;
                let mut fields = Vec::new();
                if !self.at(")") {
                    fields.push(self.field_arg()?);
                    while self.eat(",") {
                        fields.push(self.field_arg()?);
                    }
                }
                self.expect(")")?;
                let n = Node::new("with");
                n.set("obj", node::n(acc));
                n.set("fields", node::ls(fields));
                acc = n;
            } else {
                break;
            }
        }
        Ok(acc)
    }

    fn arg(&mut self) -> Result<Node, Fail> {
        let n = Node::bare();
        if self.at_kind(Kind::LName) && self.toks.get(self.i + 1).is_some_and(|t| t.kind == Kind::Lit && t.value == ":") {
            // a label, unless this is `name =>` which has no colon. colon means label.
            n.set("label", node::s(self.bump().value));
            self.bump();
        }
        n.set("value", node::n(self.arg_value()?));
        Ok(n)
    }

    fn arg_value(&mut self) -> Result<Node, Fail> {
        if self.looks_like_lambda() {
            self.lambda()
        } else {
            self.expr()
        }
    }

    fn looks_like_lambda(&self) -> bool {
        let t = match self.cur() { Some(t) => t, None => return false };
        if t.kind == Kind::LName {
            return self.toks.get(self.i + 1).is_some_and(|n| n.kind == Kind::Lit && n.value == "=>");
        }
        if t.kind == Kind::Lit && t.value == "(" {
            // (name, name) =>
            let mut j = self.i + 1;
            if self.toks.get(j).is_some_and(|t| t.kind != Kind::LName) {
                return false;
            }
            j += 1;
            while self.toks.get(j).is_some_and(|t| t.kind == Kind::Lit && t.value == ",") {
                j += 1;
                if self.toks.get(j).is_none_or(|t| t.kind != Kind::LName) {
                    return false;
                }
                j += 1;
            }
            self.toks.get(j).is_some_and(|t| t.kind == Kind::Lit && t.value == ")")
                && self.toks.get(j + 1).is_some_and(|t| t.kind == Kind::Lit && t.value == "=>")
        } else {
            false
        }
    }

    fn lambda(&mut self) -> Result<Node, Fail> {
        let mut params = Vec::new();
        if self.eat("(") {
            params.push(self.expect_kind(Kind::LName)?.value);
            while self.eat(",") {
                params.push(self.expect_kind(Kind::LName)?.value);
            }
            self.expect(")")?;
        } else {
            params.push(self.expect_kind(Kind::LName)?.value);
        }
        self.expect("=>")?;
        let body = self.expr()?;
        let n = Node::new("lambda");
        n.set("params", node::ss(params));
        n.set("body", node::n(body));
        Ok(n)
    }

    fn field_arg(&mut self) -> Result<Node, Fail> {
        let name = self.expect_kind(Kind::LName)?.value;
        self.expect(":")?;
        let value = self.expr()?;
        let n = Node::bare();
        n.set("name", node::s(name));
        n.set("value", node::n(value));
        Ok(n)
    }

    fn primary(&mut self) -> Result<Node, Fail> {
        if self.at_kind(Kind::Int) {
            let raw_tok = self.bump();
            let v: i64 = match raw_tok.value.parse::<i64>() {
                Ok(v) => v,
                Err(_) => {
                    return Err(self.reject(ParseError {
                        msg: "this integer does not fit in Int".into(),
                        line: raw_tok.line,
                        col: raw_tok.col,
                        code: "JB0004".into(),
                        hint: None,
                        edit: None,
                    }))
                }
            };
            let n = Node::new("int");
            n.set("v", node::i(v));
            return Ok(n);
        }
        if self.at_kind(Kind::Float) {
            let lexeme = self.bump().value;
            let n = Node::new("float");
            n.set("v", node::fl(lex::py_float(&lexeme)));
            return Ok(n);
        }
        if self.at_kind(Kind::Text) || self.at_kind(Kind::TextHead) {
            return self.text();
        }
        if self.at("true") || self.at("false") {
            let v = self.bump().value == "true";
            let n = Node::new("bool");
            n.set("v", node::b(v));
            return Ok(n);
        }
        if self.eat("nothing") {
            return Ok(Node::new("nothing"));
        }
        if self.eat("self") {
            return Ok(Node::new("self"));
        }
        if self.at_kind(Kind::LName) {
            let col = self.col_here();
            let v = self.bump().value;
            let n = Node::new("name");
            n.set("v", node::s(v));
            n.set("_col", node::i(col));
            return Ok(n);
        }
        if self.at_kind(Kind::UName) {
            let v = self.bump().value;
            let n = Node::new("tref");
            n.set("v", node::s(v));
            return Ok(n);
        }
        if self.eat("[") {
            let mut items = Vec::new();
            if !self.at("]") {
                items.push(self.expr()?);
                while self.eat(",") {
                    items.push(self.expr()?);
                }
            }
            self.expect("]")?;
            let n = Node::new("list");
            n.set("items", node::ls(items));
            return Ok(n);
        }
        if self.eat("(") {
            let e = self.expr()?;
            self.expect(")")?;
            return Ok(e);
        }
        self.fail()
    }

    fn text(&mut self) -> Result<Node, Fail> {
        let mut parts: Vec<Node> = Vec::new();
        let first = self.bump();
        push_text(&mut parts, &first.value);
        if first.kind == Kind::Text {
            let n = Node::new("text");
            n.set("parts", node::ls(parts));
            return Ok(n);
        }
        loop {
            parts.push(self.expr()?);
            let seg = self.bump();
            if seg.kind == Kind::TextMid {
                push_text(&mut parts, &seg.value);
                continue;
            }
            if seg.kind == Kind::TextTail {
                push_text(&mut parts, &seg.value);
                break;
            }
            return self.fail();
        }
        let n = Node::new("text");
        n.set("parts", node::ls(parts));
        Ok(n)
    }
}

fn push_text(parts: &mut Vec<Node>, value: &str) {
    if value.is_empty() {
        return;
    }
    parts.push(text_part(value));
}

fn text_part(value: &str) -> Node {
    // A string part is a JSON string, not a node. Store it as a float-like? 
    // The parts array mixes strings and expr nodes. Slot::List is only nodes.
    // Encode a string part as a node of kind `_text` and teach to_json? 
    // Better: parts is not a homogeneous node list.
    // We'll special-case in a dedicated representation: kind `_lit` with field `s`,
    // and to_json of a list will not know. 
    // Fix: use Slot that can be mixed. For now mark with k `_str` and a custom
    // serializer is wrong for parity.
    //
    // The JSON must be `"parts": ["hello", {expr}]`.
    // I'll store string parts as Node with a private flag read by a custom list.
    // See `PartList` — implemented by giving the node kind "" and field via Slot::Str
    // stored under key "" which to_json skips? No.
    //
    // Practical fix: Node::to_json for k == "_str" returns the string itself when
    // the parent asks. Change slot_json for List to unwrap `_str` nodes.
    let n = Node::new("_str");
    n.set("s", node::s(value));
    n
}

fn bin(op: &str, l: Node, r: Node, col: i64) -> Node {
    let n = Node::new("bin");
    n.set("op", node::s(op));
    n.set("l", node::n(l));
    n.set("r", node::n(r));
    n.set("_col", node::i(col));
    n
}

impl Node {
    fn bare() -> Self {
        Node::bare_new()
    }
}
