const STOP_TO: &[&str] = &["to"];
const STOP_FROM: &[&str] = &["from"];

fn keep_err(e: &ParseError) -> bool {
    matches!(e.code.as_str(), "JB4101" | "JB2021" | "JB0001" | "JB0004") || e.msg.starts_with("This pipeline")
}

fn blank_open(kind: DefKind, name: String, key: String, proto: Option<String>) -> OpenDef {
    OpenDef { kind, name, key, proto, fields: vec![], derived: vec![], cases: vec![], reqs: vec![], methods: vec![] }
}

fn new_p(lines: Vec<Line>) -> P {
    P {
        lines,
        li: 0,
        ti: 0,
        defined: HashSet::new(),
        known: HashMap::new(),
        returns: HashMap::new(),
        here: None,
        open: None,
        items: Vec::new(),
        stop_and: false,
        stop_phrase: None,
        stop_words: &[],
    }
}

impl P {
    fn eat_article(&mut self) -> Result<bool, ParseError> {
        if self.at_word("the") || self.at_word("a") || self.at_word("an") {
            self.bump(Paint::Stem)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }
    fn peek(&self, n: usize) -> Option<&Tok> {
        self.lines.get(self.li).and_then(|l| l.toks.get(self.ti + n))
    }
    fn peek_word(&self, n: usize, w: &str) -> bool {
        self.peek(n).is_some_and(|t| t.kind == Kind::Word && t.text == w)
    }
    fn header_indent(&self) -> usize {
        self.lines.get(self.li).map(|l| l.indent).unwrap_or(0)
    }
    fn define(&mut self, name: &str) {
        self.defined.insert(name.to_string());
    }
    fn note_struct(&mut self, key: &str, parent: &str) {
        self.known.entry(key.to_string()).or_insert_with(|| Known {
            parent: parent.to_string(),
            kind: NKind::Struct,
            fields: vec![],
            field_tys: HashMap::new(),
        });
    }
    fn note_field(&mut self, key: &str, field: &str, ty: &Type) {
        if let Some(k) = self.known.get_mut(key) {
            if !k.fields.iter().any(|f| f == field) {
                k.fields.push(field.to_string());
            }
            k.field_tys.insert(field.to_string(), ty.clone());
        }
    }
    fn note_case(&mut self, key: &str, parent: &str, fields: &[Field]) {
        self.known.insert(
            key.to_string(),
            Known {
                parent: parent.to_string(),
                kind: NKind::Case,
                fields: fields.iter().map(|f| f.name.clone()).collect(),
                field_tys: fields.iter().map(|f| (f.name.clone(), f.ty.clone())).collect(),
            },
        );
    }
    fn flush(&mut self) {
        if let Some(open) = self.open.take() {
            self.items.push(open_item(open));
        }
    }
    fn expr_stop_and(&mut self) -> Result<Expr, ParseError> {
        let prev = self.stop_and;
        self.stop_and = true;
        let r = self.parse_expr();
        self.stop_and = prev;
        r
    }
    fn expr_until(&mut self, words: &'static [&'static str]) -> Result<Expr, ParseError> {
        let prev = self.stop_words;
        self.stop_words = words;
        let r = self.parse_expr();
        self.stop_words = prev;
        r
    }
    fn expr_until_phrase(&mut self, p: &'static str) -> Result<Expr, ParseError> {
        let prev = self.stop_phrase;
        self.stop_phrase = Some(p);
        let r = self.parse_expr();
        self.stop_phrase = prev;
        r
    }
    fn colon_block(&mut self) -> Result<Vec<Stmt>, ParseError> {
        let base = self.header_indent();
        if !self.at_kind(Kind::Colon) {
            return Err(self.err("expected `:`"));
        }
        self.bump(Paint::None)?;
        self.parse_block(base)
    }
    fn comma_or_block(&mut self) -> Result<Vec<Stmt>, ParseError> {
        if self.at_kind(Kind::Comma) {
            self.bump(Paint::None)?;
            match self.parse_stmt()? {
                Some(s) => Ok(vec![s]),
                None => Err(self.err("expected a sentence")),
            }
        } else {
            self.colon_block()
        }
    }
    fn parse_top(&mut self) -> Result<(), ParseError> {
        while !self.eof() {
            if self.comment_here() {
                let c = self.take_comment()?;
                self.items.push(Item::Comment(c));
                continue;
            }
            if self.ti == 0 && self.line_indent() != 0 {
                return Err(self.err("indent by one more level"));
            }
            if self.opens_screen() && !self.screen_may_open() {
                return Err(Span::of(self).err("JB1001", "a screen stands alone"));
            }
            if self.opens_screen() {
                let screen = self.parse_screen()?;
                self.items.push(Item::Screen(screen));
                continue;
            }
            if self.at_word("A") || self.at_word("An") {
                self.parse_decl()?;
                continue;
            }
            if self.at_word("It") {
                self.parse_it()?;
                continue;
            }
            if self.at_word("Its") {
                self.parse_its()?;
                continue;
            }
            if self.at_word("To") {
                self.parse_to()?;
                continue;
            }
            self.flush();
            if let Some(s) = self.parse_stmt()? {
                self.items.push(Item::Stmt(s));
            }
        }
        self.flush();
        Ok(())
    }
    fn opens_screen(&self) -> bool {
        self.at_kind(Kind::Word) && self.peek_word(1, "screen")
    }
    fn screen_may_open(&self) -> bool {
        self.open.is_none() && self.items.iter().all(|i| matches!(i, Item::Comment(_)))
    }
    fn parse_screen(&mut self) -> Result<Screen, ParseError> {
        let name = self.expect_word(Paint::Name)?;
        self.eat_word("screen", Paint::Stem)?;
        self.eat_dot()?;
        let mut fields = Vec::new();
        let mut shown: Vec<(Show, Span)> = Vec::new();
        while !self.eof() {
            if self.comment_here() {
                self.bump(Paint::None)?;
                continue;
            }
            if self.at_word("Start") {
                let (n, e) = self.parse_start()?;
                self.define(&n);
                fields.push((n, e));
            } else if self.at_word("Show") {
                let span = Span::of(self);
                let mark = (self.li, self.ti);
                match self.parse_show() {
                    Ok(mut show) => {
                        if self.at_word("When") {
                            let click = self.parse_click()?;
                            if let Show::Button { click: slot, .. } = &mut show {
                                *slot = Some(click);
                            }
                        }
                        shown.push((show, span));
                    }
                    Err(e) if keep_err(&e) => return Err(e),
                    Err(e) => {
                        let pieces = pieces_of(&self.lines, mark);
                        if let Some(h) = suggest(&pieces, &self.defined) {
                            let (line, col) = piece_pos(&self.lines, mark);
                            return Err(hint_err(line, col, &h));
                        }
                        return Err(e);
                    }
                }
            } else if self.at_word("To") || self.at_word("A") || self.at_word("An") || self.at_word("It") || self.at_word("Its") {
                return Err(Span::of(self).err("JB1001", "a screen stands alone"));
            } else {
                let mark = (self.li, self.ti);
                let pieces = pieces_of(&self.lines, mark);
                if let Some(h) = suggest(&pieces, &self.defined) {
                    let (line, col) = piece_pos(&self.lines, mark);
                    return Err(hint_err(line, col, &h));
                }
                return Err(self.err("expected Start or Show"));
            }
        }
        let typed = field_types(&fields);
        let titles: Vec<(&Expr, Span)> = shown.iter().filter_map(|(show, span)| match show {
            Show::Title(e) => Some((e, *span)),
            _ => None,
        }).collect();
        for (e, span) in titles {
            check_title(e, &typed, span)?;
        }
        Ok(Screen { name, fields, shows: shown.into_iter().map(|(show, _)| show).collect() })
    }
    fn parse_start(&mut self) -> Result<(String, Expr), ParseError> {
        self.bump(Paint::Stem)?;
        if !self.eat_word("with", Paint::Stem)? {
            return Err(self.err("expected `with`"));
        }
        let _ = self.eat_article()?;
        let name = self.expect_word(Paint::Name)?;
        if !self.eat_word("at", Paint::Stem)? {
            return Err(self.err("expected `at`"));
        }
        let e = self.parse_expr()?;
        self.eat_dot()?;
        Ok((name, e))
    }
    fn parse_show(&mut self) -> Result<Show, ParseError> {
        self.bump(Paint::Stem)?;
        if self.at_word("a") || self.at_word("an") {
            self.bump(Paint::Stem)?;
            if !self.at_kind(Kind::Str) {
                return Err(self.err("expected a button label"));
            }
            let label = self.bump(Paint::Lit)?.text;
            if !self.eat_word("button", Paint::Stem)? {
                return Err(self.err("expected `button`"));
            }
            if !self.at_kind(Kind::Dot) {
                return Err(self.err("expected `.`"));
            }
            self.eat_dot()?;
            Ok(Show::Button { label, click: None })
        } else {
            let e = self.expr_until_phrase("as the title")?;
            if !self.eat_phrase("as the title", Paint::Stem)? {
                return Err(self.err("expected `as the title`"));
            }
            self.eat_dot()?;
            Ok(Show::Title(e))
        }
    }
    fn parse_click(&mut self) -> Result<Click, ParseError> {
        self.bump(Paint::Action)?;
        if !self.eat_word("clicked", Paint::Action)? {
            return Err(self.err("expected `clicked`"));
        }
        let _ = self.eat_comma()?;
        if self.at_word("Add") || self.at_word("add") {
            let Stmt::Add(amount, field) = self.parse_add(Paint::Action, Ctx::Click)? else { unreachable!() };
            Ok(Click::Add { amount, field })
        } else if self.at_word("Subtract") || self.at_word("subtract") {
            let Stmt::Sub(amount, field) = self.parse_sub(Paint::Action, Ctx::Click)? else { unreachable!() };
            Ok(Click::Sub { amount, field })
        } else if self.at_word("Change") || self.at_word("change") {
            let Stmt::Change(field, value) = self.parse_change(Paint::Action, Ctx::Click)? else { unreachable!() };
            Ok(Click::Change { field, value })
        } else if self.at_kind(Kind::Colon) {
            let body = self.colon_block()?;
            Err(self.err(format!("a click block is not lowered yet ({body:?})")))
        } else {
            let mark = (self.li, self.ti);
            let pieces = pieces_of(&self.lines, mark);
            if let Some(h) = suggest(&pieces, &self.defined) {
                let (line, col) = piece_pos(&self.lines, mark);
                return Err(hint_err(line, col, &h));
            }
            Err(self.err("expected add, subtract, or change"))
        }
    }
    fn parse_decl(&mut self) -> Result<(), ParseError> {
        self.flush();
        self.bump(Paint::Stem)?;
        let mut words = Vec::new();
        while self.at_kind(Kind::Word) && !self.at_word("has") && !self.at_word("can") && !self.at_word("is") && !self.at_phrase("is one of") {
            words.push(self.bump(Paint::Name)?.text);
        }
        if words.is_empty() {
            return Err(self.err("expected a type name"));
        }
        let key = words.join(" ");
        let name = pascal(&words);
        if self.eat_word("has", Paint::Stem)? {
            let fields = self.parse_field_types()?;
            self.eat_dot()?;
            self.note_struct(&key, &name);
            for f in &fields {
                self.note_field(&key, &f.name, &f.ty);
            }
            let mut open = blank_open(DefKind::Struct, name, key, None);
            open.fields = fields;
            self.open = Some(open);
        } else if self.eat_word("can", Paint::Stem)? {
            if !self.eat_word("do", Paint::Stem)? || !self.eat_word("these", Paint::Stem)? {
                return Err(self.err("expected `do these`"));
            }
            self.eat_dot()?;
            self.open = Some(blank_open(DefKind::Protocol, name, key, None));
        } else if self.eat_phrase("is one of", Paint::Stem)? {
            if !self.eat_word("these", Paint::Stem)? {
                return Err(self.err("expected `these`"));
            }
            self.eat_dot()?;
            self.open = Some(blank_open(DefKind::Enum, name, key, None));
        } else if self.eat_word("is", Paint::Stem)? {
            let _ = self.eat_article()?;
            let proto_words = self.words_until_end()?;
            let proto = pascal(&proto_words);
            self.eat_dot()?;
            self.note_struct(&key, &name);
            self.open = Some(blank_open(DefKind::Struct, name, key, Some(proto)));
        } else {
            return Err(self.err("expected `has`, `can`, or `is`"));
        }
        Ok(())
    }
    fn words_until_end(&mut self) -> Result<Vec<String>, ParseError> {
        let mut words = Vec::new();
        while self.at_kind(Kind::Word) && !self.at_kind(Kind::Dot) && !self.at_kind(Kind::Colon) && !self.at_kind(Kind::Comma) && !self.at_word("with") {
            words.push(self.bump(Paint::Name)?.text);
        }
        if words.is_empty() {
            return Err(self.err("expected a name"));
        }
        Ok(words)
    }
    fn parse_field_types(&mut self) -> Result<Vec<Field>, ParseError> {
        let mut fields = Vec::new();
        loop {
            let _ = self.eat_article()?;
            let mut nw = Vec::new();
            while self.at_kind(Kind::Word) && !self.at_word("as") {
                nw.push(self.bump(Paint::Name)?.text);
            }
            if nw.is_empty() || !self.eat_word("as", Paint::Stem)? {
                return Err(self.err("expected a field"));
            }
            let ty = self.parse_type()?;
            let fname = if nw.len() == 1 { nw[0].clone() } else { camel(&nw) };
            fields.push(Field { name: fname, ty });
            if self.at_word("and") {
                self.bump(Paint::Stem)?;
                continue;
            }
            break;
        }
        Ok(fields)
    }
    fn parse_it(&mut self) -> Result<(), ParseError> {
        self.bump(Paint::Stem)?;
        if self.open.is_none() {
            return Err(self.err("`It` follows a type"));
        }
        if self.eat_word("has", Paint::Stem)? {
            let fields = self.parse_field_types()?;
            self.eat_dot()?;
            let key = self.open.as_ref().unwrap().key.clone();
            for f in &fields {
                self.note_field(&key, &f.name, &f.ty);
            }
            self.open.as_mut().unwrap().fields.extend(fields);
        } else if self.eat_word("can", Paint::Stem)? {
            if !self.eat_word("be", Paint::Stem)? {
                return Err(self.err("expected `be`"));
            }
            let _ = self.eat_article()?;
            let mut words = Vec::new();
            while self.at_kind(Kind::Word) && !self.at_word("with") && !self.at_kind(Kind::Comma) && !self.at_kind(Kind::Dot) {
                words.push(self.bump(Paint::Name)?.text);
            }
            if words.is_empty() {
                return Err(self.err("expected a case name"));
            }
            let _ = self.eat_comma()?;
            let fields = if self.at_word("with") {
                self.bump(Paint::Stem)?;
                self.parse_field_types()?
            } else {
                vec![]
            };
            self.eat_dot()?;
            let parent = self.open.as_ref().unwrap().name.clone();
            let key = words.join(" ");
            self.note_case(&key, &parent, &fields);
            self.open.as_mut().unwrap().cases.push(Case { name: words, fields });
        } else {
            return Err(self.err("expected `It has` or `It can be`"));
        }
        Ok(())
    }
    fn parse_its(&mut self) -> Result<(), ParseError> {
        self.bump(Paint::Stem)?;
        let Some(kind) = self.open.as_ref().map(|o| o.kind.clone()) else {
            return Err(self.err("`Its` follows a type"));
        };
        let field = self.expect_word(Paint::Name)?;
        if !self.eat_word("is", Paint::Stem)? {
            return Err(self.err("expected `is`"));
        }
        if matches!(kind, DefKind::Protocol) {
            let ty = self.parse_type()?;
            self.eat_dot()?;
            self.open.as_mut().unwrap().reqs.push((field, ty));
            return Ok(());
        }
        let e = self.parse_expr()?;
        self.eat_dot()?;
        self.note_derived(&field, &e);
        self.open.as_mut().unwrap().derived.push((field, e));
        Ok(())
    }
    fn note_derived(&mut self, field: &str, expr: &Expr) {
        let Some((key, ty)) = self.derived_type(expr) else {
            return;
        };
        self.note_field(&key, field, &ty);
    }
    fn looks_like_method(&self) -> bool {
        self.at_word("To") && self.peek_word(2, "it") && self.open.is_some()
    }
    fn parse_to(&mut self) -> Result<(), ParseError> {
        let span = Span::of(self);
        let method = self.looks_like_method();
        self.bump(Paint::Stem)?;
        let name = self.expect_word(Paint::Name)?;
        if method {
            if !self.eat_word("it", Paint::Stem)? {
                return Err(self.err("expected `it`"));
            }
            let _ = self.eat_comma()?;
            let written = if self.eat_phrase("answer with", Paint::Stem)? { Some(self.parse_type()?) } else { None };
            if let Some(t) = &written {
                self.returns.insert(name.clone(), t.clone());
            }
            let body = self.parse_body_here(&name)?;
            let call = Callable { name: &name, params: &[], written };
            let ret = self.finish_ret(span, &call, &body)?;
            if let Some(t) = &ret {
                self.returns.insert(name.clone(), t.clone());
            }
            self.open.as_mut().unwrap().methods.push(Func { name, params: vec![], ret, body });
        } else {
            self.flush();
            let mut params = Vec::new();
            if self.eat_comma()? {
                if !self.eat_word("given", Paint::Stem)? {
                    return Err(self.err("expected `given`"));
                }
                params = self.parse_params()?;
                let _ = self.eat_comma()?;
            }
            let written = if self.eat_phrase("answer with", Paint::Stem)? { Some(self.parse_type()?) } else { None };
            if let Some(t) = &written {
                self.returns.insert(name.clone(), t.clone());
            }
            for (n, _) in &params {
                self.define(n);
            }
            let body = self.parse_body_here(&name)?;
            let call = Callable { name: &name, params: &params, written };
            let ret = self.finish_ret(span, &call, &body)?;
            if let Some(t) = &ret {
                self.returns.insert(name.clone(), t.clone());
            }
            self.items.push(Item::Func(Func { name, params, ret, body }));
        }
        Ok(())
    }
    fn parse_body_here(&mut self, name: &str) -> Result<Vec<Stmt>, ParseError> {
        let saved = self.here.clone();
        self.here = Some(name.to_string());
        let body = self.colon_block();
        self.here = saved;
        body
    }
    fn derived_type(&self, expr: &Expr) -> Option<(String, Type)> {
        let key = self.open.as_ref().map(|o| o.key.clone())?;
        let scope = self.known.get(&key).map(|k| k.field_tys.clone()).unwrap_or_default();
        let env = Env { known: &self.known, returns: &self.returns, here: None };
        infer(expr, &scope, &env).ok().map(|ty| (key, ty))
    }
    fn finish_ret(&self, span: Span, call: &Callable, body: &[Stmt]) -> Result<Option<Type>, ParseError> {
        if let Some(t) = call.written.clone() {
            return Ok(Some(t));
        }
        let scope: HashMap<String, Type> = call.params.iter().cloned().collect();
        let first = self.answered(call.name, &scope, body, &self.returns).map_err(|e| span.ret_err(call.name, &e))?;
        if first.types.is_empty() && first.recursive {
            return Err(span.err("JB2004", format!("To {} calls itself before its type is known. Add `answer with <type>`.", call.name)));
        }
        let t = span.settle(call.name, agree(&first.types), None)?;
        if !first.recursive {
            return Ok(Some(t));
        }
        let returns = extend(self.returns.clone(), call.name.to_string(), t.clone());
        let second = self.answered(call.name, &scope, body, &returns).map_err(|e| span.ret_err(call.name, &e))?;
        span.settle(call.name, agree(&second.types), Some(t)).map(Some)
    }
    fn answered(
        &self,
        name: &str,
        scope: &HashMap<String, Type>,
        body: &[Stmt],
        returns: &HashMap<String, Type>,
    ) -> Result<Answered, InferErr> {
        let env = Env { known: &self.known, returns, here: Some(name) };
        answer_types(body, scope, &env)
    }
    fn parse_params(&mut self) -> Result<Vec<(String, Type)>, ParseError> {
        let mut params = Vec::new();
        loop {
            let _ = self.eat_article()?;
            let name = self.expect_word(Paint::Name)?;
            if !self.eat_word("as", Paint::Stem)? {
                return Err(self.err("expected `as`"));
            }
            let ty = self.parse_type()?;
            params.push((name, ty));
            if self.at_word("and") {
                self.bump(Paint::Stem)?;
                continue;
            }
            break;
        }
        Ok(params)
    }
    fn parse_say(&mut self) -> Result<Stmt, ParseError> {
        self.bump(Paint::Stem)?;
        let e = self.parse_expr()?;
        if let Expr::Name(w) = &e {
            if secret_name(w) {
                let (line, col) = self.pos();
                return Err(perr(line, col, "JB2021", "a signing key has no text"));
            }
        }
        self.eat_dot()?;
        Ok(Stmt::Say(e))
    }
    fn parse_remember(&mut self) -> Result<Stmt, ParseError> {
        self.bump(Paint::Stem)?;
        let _ = self.eat_article()?;
        let name = self.expect_word(Paint::Name)?;
        self.define(&name);
        if !self.eat_word("as", Paint::Stem)? {
            return Err(self.err("expected `as`"));
        }
        let e = self.parse_expr()?;
        self.eat_dot()?;
        Ok(Stmt::Remember(name, e))
    }
    fn parse_answer(&mut self) -> Result<Stmt, ParseError> {
        self.bump(Paint::Stem)?;
        let e = self.parse_expr()?;
        self.eat_dot()?;
        Ok(Stmt::Answer(e))
    }
    fn parse_stop(&mut self) -> Result<Stmt, ParseError> {
        self.bump(Paint::Stem)?;
        let _ = self.eat_comma()?;
        if !self.eat_word("because", Paint::Stem)? {
            return Err(self.err("expected `because`"));
        }
        let e = self.parse_expr()?;
        self.eat_dot()?;
        Ok(Stmt::Stop(e))
    }
    fn parse_add(&mut self, paint: Paint, ctx: Ctx) -> Result<Stmt, ParseError> {
        self.refuse_mutation(ctx)?;
        self.bump(paint)?;
        let amount = self.expr_until(STOP_TO)?;
        if !self.eat_word("to", Paint::Stem)? {
            return Err(self.err("expected `to`"));
        }
        let _ = self.eat_article()?;
        let field = self.expect_word(Paint::Name)?;
        self.eat_dot()?;
        Ok(Stmt::Add(amount, field))
    }
    fn parse_sub(&mut self, paint: Paint, ctx: Ctx) -> Result<Stmt, ParseError> {
        self.refuse_mutation(ctx)?;
        self.bump(paint)?;
        let amount = self.expr_until(STOP_FROM)?;
        if !self.eat_word("from", Paint::Stem)? {
            return Err(self.err("expected `from`"));
        }
        let _ = self.eat_article()?;
        let field = self.expect_word(Paint::Name)?;
        self.eat_dot()?;
        Ok(Stmt::Sub(amount, field))
    }
    fn parse_change(&mut self, paint: Paint, ctx: Ctx) -> Result<Stmt, ParseError> {
        self.refuse_mutation(ctx)?;
        self.bump(paint)?;
        let _ = self.eat_article()?;
        let name = self.expect_word(Paint::Name)?;
        if !self.eat_word("to", Paint::Stem)? {
            return Err(self.err("expected `to`"));
        }
        let e = self.parse_expr()?;
        self.eat_dot()?;
        Ok(Stmt::Change(name, e))
    }
    fn refuse_mutation(&self, ctx: Ctx) -> Result<(), ParseError> {
        if ctx == Ctx::Top {
            return Err(Span::of(self).err("JB1001", "Add, Subtract, and Change belong on When clicked"));
        }
        Ok(())
    }
    fn parse_if(&mut self) -> Result<Stmt, ParseError> {
        self.bump(Paint::Stem)?;
        let cond = self.parse_expr()?;
        let then = self.comma_or_block()?;
        let otherwise = if self.at_word("Otherwise") {
            self.bump(Paint::Stem)?;
            Some(self.comma_or_block()?)
        } else {
            None
        };
        Ok(Stmt::If { cond, then, otherwise })
    }
    fn parse_for(&mut self) -> Result<Stmt, ParseError> {
        self.bump(Paint::Stem)?;
        if !self.eat_word("each", Paint::Stem)? {
            return Err(self.err("expected `each`"));
        }
        let name = self.expect_word(Paint::Name)?;
        self.define(&name);
        if !self.eat_word("in", Paint::Stem)? {
            return Err(self.err("expected `in`"));
        }
        let iter = self.parse_expr()?;
        let body = self.comma_or_block()?;
        Ok(Stmt::For { name, iter, body })
    }
    fn parse_look(&mut self) -> Result<Stmt, ParseError> {
        self.bump(Paint::Stem)?;
        if !self.eat_word("at", Paint::Stem)? {
            return Err(self.err("expected `at`"));
        }
        let expr = self.parse_expr()?;
        // "Look at the result of f applied to x" matches the or-value.
        // `try` would demand that the enclosing function itself gives an or-type.
        let expr = match expr {
            Expr::TryCall(verb, arg) => Expr::Call(verb, vec![*arg]),
            other => other,
        };
        self.eat_dot()?;
        let mut arms = Vec::new();
        while self.at_word("When") && self.peek_word(1, "it") {
            arms.push(self.parse_when_arm()?);
        }
        Ok(Stmt::Look { expr, arms })
    }
    fn parse_when_arm(&mut self) -> Result<Arm, ParseError> {
        self.bump(Paint::Action)?;
        if !self.eat_word("it", Paint::Action)? {
            return Err(self.err("expected `it`"));
        }
        let pat = if self.eat_word("works", Paint::Action)? {
            Pat::Works
        } else if self.eat_word("fails", Paint::Action)? {
            Pat::Fails
        } else if self.eat_word("is", Paint::Action)? {
            if self.eat_word("nothing", Paint::Action)? {
                Pat::Nothing
            } else {
                let _ = self.eat_article()?;
                let name = self.words_until_end()?;
                let key = name.join(" ");
                let fields = self.known.get(&key).map(|k| k.fields.clone()).unwrap_or_default();
                Pat::Case { name: camel(&name), fields }
            }
        } else {
            return Err(self.err("expected `it is`, `it works`, or `it fails`"));
        };
        let body = self.comma_or_block()?;
        Ok(Arm { pat, body })
    }
    fn parse_from(&mut self) -> Result<Stmt, ParseError> {
        self.bump(Paint::Stem)?;
        let source = self.parse_expr()?;
        let base = self.header_indent();
        if !self.at_kind(Kind::Colon) {
            return Err(self.err("expected `:`"));
        }
        self.bump(Paint::None)?;
        let steps = self.parse_steps(base)?;
        let result = steps.iter().rev().find_map(|s| match s {
            Step::Call(n) => Some(n.clone()),
            Step::Count { table, .. } => Some(table.clone()),
            _ => None,
        });
        if result.is_none() {
            return Err(perr(self.pos().0, self.pos().1, "JB1001", "This pipeline names a result."));
        }
        if let Some(n) = &result {
            self.define(n);
        }
        Ok(Stmt::From(Pipe { source, steps, result }))
    }
    fn parse_steps(&mut self, base: usize) -> Result<Vec<Step>, ParseError> {
        let mut steps = Vec::new();
        loop {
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
                self.bump(Paint::None)?;
                continue;
            }
            steps.push(self.parse_step()?);
        }
        Ok(steps)
    }
    fn parse_step(&mut self) -> Result<Step, ParseError> {
        if self.at_word("Number") {
            self.bump(Paint::Stem)?;
            self.eat_word("each", Paint::Stem)?;
            let name = self.expect_word(Paint::Name)?;
            self.define(&name);
            self.eat_dot()?;
            Ok(Step::Number(name))
        } else if self.at_word("Keep") {
            self.bump(Paint::Stem)?;
            self.eat_word("each", Paint::Stem)?;
            let name = self.expect_word(Paint::Name)?;
            self.define(&name);
            if !self.eat_word("where", Paint::Stem)? {
                return Err(self.err("expected `where`"));
            }
            let cond = self.parse_expr()?;
            self.eat_dot()?;
            Ok(Step::Keep { name, cond })
        } else if self.at_word("Count") {
            self.bump(Paint::Stem)?;
            self.eat_word("each", Paint::Stem)?;
            let name = self.expect_word(Paint::Name)?;
            self.eat_word("into", Paint::Stem)?;
            let _ = self.eat_article()?;
            self.eat_word("table", Paint::Stem)?;
            self.eat_word("called", Paint::Stem)?;
            let table = self.expect_word(Paint::Name)?;
            self.define(&table);
            self.eat_dot()?;
            Ok(Step::Count { name, table })
        } else if self.at_word("Order") {
            self.bump(Paint::Stem)?;
            self.eat_word("by", Paint::Stem)?;
            let expr = self.parse_expr()?;
            let _ = self.eat_comma()?;
            let highest = if self.eat_phrase("highest first", Paint::Stem)? {
                true
            } else if self.eat_phrase("lowest first", Paint::Stem)? {
                false
            } else {
                return Err(self.err("expected `highest first` or `lowest first`"));
            };
            self.eat_dot()?;
            Ok(Step::Order { expr, highest })
        } else if self.at_word("Write") {
            self.bump(Paint::Stem)?;
            self.eat_word("each", Paint::Stem)?;
            let name = self.expect_word(Paint::Name)?;
            if !self.eat_word("as", Paint::Stem)? {
                return Err(self.err("expected `as`"));
            }
            let expr = self.parse_expr()?;
            self.eat_dot()?;
            Ok(Step::Write { name, expr })
        } else if self.at_word("Try") {
            self.bump(Paint::Stem)?;
            let verb = self.expect_word(Paint::Name)?;
            let _ = self.eat_comma()?;
            if !self.eat_word("given", Paint::Stem)? {
                return Err(self.err("expected `given`"));
            }
            let args = self.parse_given_exprs()?;
            self.eat_dot()?;
            Ok(Step::Try { verb, args })
        } else if self.at_word("Call") {
            self.bump(Paint::Stem)?;
            self.eat_word("the", Paint::Stem)?;
            self.eat_word("result", Paint::Stem)?;
            let name = self.expect_word(Paint::Name)?;
            self.define(&name);
            self.eat_dot()?;
            Ok(Step::Call(name))
        } else {
            Err(self.err("expected a pipeline step"))
        }
    }
    fn parse_given_exprs(&mut self) -> Result<Vec<(String, Expr)>, ParseError> {
        let mut args = Vec::new();
        loop {
            let _ = self.eat_article()?;
            let name = self.expect_word(Paint::Name)?;
            if !self.eat_word("as", Paint::Stem)? {
                return Err(self.err("expected `as`"));
            }
            let e = self.expr_stop_and()?;
            args.push((name, e));
            if self.at_word("and") {
                self.bump(Paint::Stem)?;
                continue;
            }
            break;
        }
        Ok(args)
    }
    fn parse_load(&mut self) -> Result<Stmt, ParseError> {
        self.bump(Paint::Stem)?;
        self.eat_word("the", Paint::Stem)?;
        let mut kind = Vec::new();
        while self.at_kind(Kind::Word) && !self.at_word("named") {
            kind.push(self.bump(Paint::Stem)?.text);
        }
        if !self.eat_word("named", Paint::Stem)? || !self.at_kind(Kind::Str) {
            return Err(self.err("expected `named` and a vault name"));
        }
        let vault = self.bump(Paint::Lit)?.text;
        self.eat_word("from", Paint::Stem)?;
        self.eat_word("the", Paint::Stem)?;
        self.eat_word("vault", Paint::Stem)?;
        self.eat_dot()?;
        self.defined.insert(vault.clone());
        Ok(Stmt::Load { kind: kind.join(" ").to_ascii_lowercase(), vault })
    }
    fn parse_type(&mut self) -> Result<Type, ParseError> {
        let left = self.parse_type_atom()?;
        if self.at_word("or") {
            self.bump(Paint::Stem)?;
            let right = self.parse_type()?;
            Ok(Type::Or(Box::new(left), Box::new(right)))
        } else {
            Ok(left)
        }
    }
    fn type_stop(&self) -> bool {
        self.eof()
            || self.at_kind(Kind::Dot)
            || self.at_kind(Kind::Colon)
            || self.at_kind(Kind::Comma)
            || self.at_word("and")
            || self.at_word("or")
            || self.at_word("as")
            || self.at_word("with")
            || self.at_word("is")
            || self.at_word("has")
    }
    fn parse_type_atom(&mut self) -> Result<Type, ParseError> {
        if self.eat_phrase("a whole number", Paint::Stem)? {
            return Ok(Type::Named("Int".into()));
        }
        if self.eat_phrase("a decimal", Paint::Stem)? {
            return Ok(Type::Named("Float".into()));
        }
        if self.eat_phrase("yes or no", Paint::Stem)? {
            return Ok(Type::Named("Bool".into()));
        }
        if self.eat_phrase("a list of", Paint::Stem)? {
            return Ok(Type::List(Box::new(self.parse_type_atom()?)));
        }
        if self.eat_phrase("a table of", Paint::Stem)? {
            let k = self.parse_type_atom()?;
            if !self.eat_word("to", Paint::Stem)? {
                return Err(self.err("expected `to`"));
            }
            let v = self.parse_type_atom()?;
            return Ok(Type::Map(Box::new(k), Box::new(v)));
        }
        if self.eat_word("text", Paint::Stem)? {
            return Ok(Type::Named("Text".into()));
        }
        if self.eat_word("nothing", Paint::Stem)? {
            return Ok(Type::Nothing);
        }
        let _ = self.eat_article()?;
        let mut words = Vec::new();
        while self.at_kind(Kind::Word) && !self.type_stop() {
            words.push(self.bump(Paint::Name)?.text);
        }
        if words.is_empty() {
            return Err(self.err("expected a type"));
        }
        Ok(Type::Named(pascal(&words)))
    }
    fn parse_expr(&mut self) -> Result<Expr, ParseError> {
        self.parse_followed()
    }
    fn see_phrase_after_comma(&self, phrase: &str) -> bool {
        if self.at_phrase(phrase) {
            return true;
        }
        self.at_kind(Kind::Comma) && self.peek(1).is_some_and(|t| t.kind == Kind::Phrase && t.text == phrase)
    }
    fn parse_followed(&mut self) -> Result<Expr, ParseError> {
        let mut e = self.parse_or_else()?;
        while self.see_phrase_after_comma("followed by") {
            let _ = self.eat_comma()?;
            self.eat_phrase("followed by", Paint::Stem)?;
            let r = self.parse_or_else()?;
            e = push_followed(e, r);
        }
        Ok(e)
    }
    fn parse_or_else(&mut self) -> Result<Expr, ParseError> {
        let left = self.parse_when_expr()?;
        if self.see_phrase_after_comma("or else") {
            let _ = self.eat_comma()?;
            self.eat_phrase("or else", Paint::Stem)?;
            let right = self.parse_or_else()?;
            Ok(Expr::OrElse(Box::new(left), Box::new(right)))
        } else {
            Ok(left)
        }
    }
    fn parse_when_expr(&mut self) -> Result<Expr, ParseError> {
        let yes = self.parse_or()?;
        if self.at_word("when") && !self.at_kind(Kind::Dot) && !self.at_kind(Kind::Colon) {
            self.bump(Paint::Stem)?;
            let cond = self.parse_or()?;
            let _ = self.eat_comma()?;
            if !self.eat_word("and", Paint::Stem)? {
                return Err(self.err("expected `and`"));
            }
            let no = self.parse_or()?;
            if !self.eat_word("otherwise", Paint::Stem)? {
                return Err(self.err("expected `otherwise`"));
            }
            Ok(Expr::When { yes: Box::new(yes), cond: Box::new(cond), no: Box::new(no) })
        } else {
            Ok(yes)
        }
    }
    fn parse_or(&mut self) -> Result<Expr, ParseError> {
        let mut e = self.parse_and()?;
        while !self.boundary() && self.at_word("or") {
            self.bump(Paint::Stem)?;
            let r = self.parse_and()?;
            e = Expr::Or(Box::new(e), Box::new(r));
        }
        Ok(e)
    }
    fn parse_and(&mut self) -> Result<Expr, ParseError> {
        let mut e = self.parse_cmp()?;
        if self.stop_and {
            return Ok(e);
        }
        while !self.boundary() && self.at_word("and") {
            self.bump(Paint::Stem)?;
            let r = self.parse_cmp()?;
            e = Expr::And(Box::new(e), Box::new(r));
        }
        Ok(e)
    }
    fn parse_cmp(&mut self) -> Result<Expr, ParseError> {
        let left = self.parse_sum()?;
        if self.boundary() {
            return Ok(left);
        }
        let op = if self.eat_phrase("is less than", Paint::Stem)? {
            Some("<")
        } else if self.eat_phrase("is more than", Paint::Stem)? {
            Some(">")
        } else if self.eat_phrase("is at least", Paint::Stem)? {
            Some(">=")
        } else if self.eat_phrase("is at most", Paint::Stem)? {
            Some("<=")
        } else if self.eat_phrase("is not", Paint::Stem)? {
            Some("is not")
        } else if self.eat_word("is", Paint::Stem)? {
            Some("is")
        } else {
            None
        };
        if let Some(op) = op {
            let right = self.parse_sum()?;
            Ok(Expr::Cmp(op.into(), Box::new(left), Box::new(right)))
        } else {
            Ok(left)
        }
    }
    fn parse_sum(&mut self) -> Result<Expr, ParseError> {
        let mut e = self.parse_mul()?;
        loop {
            if self.boundary() {
                break;
            }
            let op = if self.eat_word("plus", Paint::Stem)? {
                "+"
            } else if self.eat_word("minus", Paint::Stem)? {
                "-"
            } else {
                break;
            };
            let r = self.parse_mul()?;
            e = Expr::Bin(op.into(), Box::new(e), Box::new(r));
        }
        Ok(e)
    }
    fn parse_mul(&mut self) -> Result<Expr, ParseError> {
        let mut e = self.parse_unary()?;
        loop {
            if self.boundary() {
                break;
            }
            let op = if self.eat_word("times", Paint::Stem)? {
                "*"
            } else if self.at_word("divided") && self.peek_word(1, "by") {
                self.bump(Paint::Stem)?;
                self.bump(Paint::Stem)?;
                "/"
            } else {
                break;
            };
            let r = self.parse_unary()?;
            e = Expr::Bin(op.into(), Box::new(e), Box::new(r));
        }
        Ok(e)
    }
    fn parse_unary(&mut self) -> Result<Expr, ParseError> {
        if self.boundary() {
            return Err(self.err("expected an expression"));
        }
        if self.eat_word("minus", Paint::Stem)? {
            let x = self.parse_unary()?;
            return Ok(Expr::Neg(Box::new(x)));
        }
        if self.eat_word("not", Paint::Stem)? {
            let x = self.parse_unary()?;
            return Ok(Expr::Not(Box::new(x)));
        }
        let mut e = self.parse_atom()?;
        self.postfix(&mut e)?;
        Ok(e)
    }
    fn postfix(&mut self, e: &mut Expr) -> Result<(), ParseError> {
        loop {
            if self.boundary() {
                break;
            }
            if self.eat_phrase("shown to", Paint::Stem)? {
                let n = if self.at_kind(Kind::Int) { self.bump(Paint::Lit)?.text } else { return Err(self.err("expected a number of places")) };
                let _ = self.eat_word("places", Paint::Stem)?;
                *e = Expr::Shown(Box::new(e.clone()), n);
            } else if self.eat_phrase("split on", Paint::Stem)? {
                let s = self.parse_atom()?;
                *e = Expr::Split(Box::new(e.clone()), Box::new(s));
            } else if self.eat_phrase("joined with", Paint::Stem)? {
                let s = self.parse_atom()?;
                *e = Expr::Joined(Box::new(e.clone()), Box::new(s));
            } else if self.eat_phrase("starts with", Paint::Stem)? {
                let s = self.parse_atom()?;
                *e = Expr::Starts(Box::new(e.clone()), Box::new(s));
            } else if self.eat_phrase("is not empty", Paint::Stem)? {
                *e = Expr::IsEmpty(Box::new(e.clone()), false);
            } else if self.eat_phrase("is empty", Paint::Stem)? {
                *e = Expr::IsEmpty(Box::new(e.clone()), true);
            } else if self.eat_phrase("ordered by", Paint::Stem)? {
                let _ = self.eat_article()?;
                let field = self.expect_word(Paint::Name)?;
                *e = Expr::Ordered(Box::new(e.clone()), Box::new(Expr::Name(vec![field])));
            } else if self.at_word("applied") && self.peek(1).is_some_and(|t| t.kind == Kind::Phrase && t.text == "one by one") {
                self.bump(Paint::Stem)?;
                self.bump(Paint::Stem)?;
                if !self.eat_word("to", Paint::Stem)? {
                    return Err(self.err("expected `to`"));
                }
                let start = self.parse_unary()?;
                if !self.eat_word("through", Paint::Stem)? {
                    return Err(self.err("expected `through`"));
                }
                let verb = self.expect_word(Paint::Name)?;
                *e = Expr::Scan { list: Box::new(e.clone()), start: Box::new(start), verb };
            } else if self.at_word("with") {
                self.bump(Paint::Stem)?;
                let mut fields = Vec::new();
                loop {
                    let _ = self.eat_article()?;
                    let field = self.expect_word(Paint::Name)?;
                    if !self.eat_phrase("changed to", Paint::Stem)? {
                        return Err(self.err("expected `changed to`"));
                    }
                    let v = self.expr_stop_and()?;
                    fields.push((field, v));
                    if self.at_word("and") {
                        self.bump(Paint::Stem)?;
                        continue;
                    }
                    break;
                }
                *e = Expr::With { obj: Box::new(e.clone()), fields };
            } else {
                break;
            }
        }
        Ok(())
    }
    fn parse_atom(&mut self) -> Result<Expr, ParseError> {
        if self.at_kind(Kind::Str) {
            return Ok(Expr::Str(self.bump(Paint::Lit)?.text));
        }
        if self.at_kind(Kind::Int) {
            return Ok(Expr::Int(self.bump(Paint::Lit)?.text));
        }
        if self.at_kind(Kind::Float) {
            return Ok(Expr::Float(self.bump(Paint::Lit)?.text));
        }
        if self.eat_word("yes", Paint::Lit)? {
            return Ok(Expr::Yes);
        }
        if self.eat_word("no", Paint::Lit)? {
            return Ok(Expr::No);
        }
        if self.eat_word("nothing", Paint::Lit)? {
            return Ok(Expr::Nothing);
        }
        if self.eat_phrase("a new line", Paint::Stem)? {
            return Ok(Expr::NewLine);
        }
        if self.eat_phrase("an empty table", Paint::Stem)? {
            return Ok(Expr::EmptyTable);
        }
        if self.eat_phrase("the whole number in", Paint::Stem)? {
            let inner = self.parse_unary()?;
            return Ok(Expr::ParseInt(Box::new(inner)));
        }
        if self.at_word("the") && self.peek_word(1, "list") && self.peek_word(2, "of") {
            self.bump(Paint::Stem)?;
            self.bump(Paint::Stem)?;
            self.bump(Paint::Stem)?;
            return self.parse_list();
        }
        if self.at_word("the") && self.peek_word(1, "words") && self.peek_word(2, "of") {
            return self.prefix3(ExprKind::Words);
        }
        if self.at_word("the") && self.peek_word(1, "lines") && self.peek_word(2, "of") {
            return self.prefix3(ExprKind::Lines);
        }
        if self.at_word("the") && self.peek_word(1, "entries") && self.peek_word(2, "of") {
            return self.prefix3(ExprKind::Entries);
        }
        if self.at_word("the") && self.peek_word(1, "count") && self.peek_word(2, "of") {
            return self.prefix3(ExprKind::Count);
        }
        if self.at_word("the") && self.peek_word(1, "last") && self.peek_word(2, "of") {
            return self.prefix3(ExprKind::Last);
        }
        if self.at_word("the") && self.peek_word(1, "trimmed") {
            self.bump(Paint::Stem)?;
            self.bump(Paint::Stem)?;
            let inner = self.parse_atom()?;
            return Ok(Expr::Trimmed(Box::new(inner)));
        }
        if self.at_word("the") && self.peek_word(1, "result") && self.peek_word(2, "of") {
            self.bump(Paint::Stem)?;
            self.bump(Paint::Stem)?;
            self.bump(Paint::Stem)?;
            let verb = self.expect_word(Paint::Name)?;
            if !(self.at_phrase("applied to") || (self.at_word("applied") && self.peek_word(1, "to"))) {
                return Err(self.err("expected `applied to`"));
            }
            if self.at_phrase("applied to") {
                self.bump(Paint::Stem)?;
            } else {
                self.bump(Paint::Stem)?;
                self.bump(Paint::Stem)?;
            }
            let arg = self.parse_unary()?;
            let try_call = match self.returns.get(&verb) {
                Some(Type::Or(_, _)) => true,
                Some(_) => false,
                None => self.here.as_deref() != Some(verb.as_str()),
            };
            if try_call {
                return Ok(Expr::TryCall(verb, Box::new(arg)));
            }
            return Ok(Expr::Call(verb, vec![arg]));
        }
        if self.at_word("item") {
            self.bump(Paint::Stem)?;
            let index = self.parse_unary()?;
            if !self.eat_word("of", Paint::Stem)? {
                return Err(self.err("expected `of`"));
            }
            let of = self.parse_unary()?;
            return Ok(Expr::Item { index: Box::new(index), of: Box::new(of) });
        }
        if self.at_word("a") || self.at_word("an") {
            return self.parse_construct();
        }
        if self.at_word("the") && self.peek(1).is_some_and(|t| t.kind == Kind::Word) && self.peek_word(2, "of") {
            let field = self.peek(1).unwrap().text.clone();
            if !matches!(field.as_str(), "words" | "lines" | "entries" | "count" | "last" | "result" | "list" | "trimmed") {
                self.bump(Paint::Stem)?;
                let field = self.bump(Paint::Name)?.text;
                self.bump(Paint::Stem)?;
                let obj = self.parse_unary()?;
                return Ok(Expr::Field(Box::new(obj), field));
            }
        }
        if self.secret_phrase_here() {
            return self.parse_secret_name();
        }
        if self.at_kind(Kind::Word) && self.peek_word(1, "of") && !self.at_word("the") {
            let verb = self.bump(Paint::Name)?.text;
            self.bump(Paint::Stem)?;
            let arg = self.parse_unary()?;
            return Ok(Expr::Call(verb, vec![arg]));
        }
        if self.at_kind(Kind::Word) || self.at_word("the") {
            return self.parse_name_expr();
        }
        Err(self.err("expected an expression"))
    }
    fn prefix3(&mut self, kind: ExprKind) -> Result<Expr, ParseError> {
        self.bump(Paint::Stem)?;
        self.bump(Paint::Stem)?;
        self.bump(Paint::Stem)?;
        let inner = self.parse_unary()?;
        let inner = Box::new(inner);
        Ok(match kind {
            ExprKind::Words => Expr::Words(inner),
            ExprKind::Lines => Expr::Lines(inner),
            ExprKind::Entries => Expr::Entries(inner),
            ExprKind::Count => Expr::CountOf(inner),
            ExprKind::Last => Expr::Last(inner),
        })
    }
    fn parse_list(&mut self) -> Result<Expr, ParseError> {
        let mut items = Vec::new();
        loop {
            items.push(self.expr_stop_and()?);
            if self.at_kind(Kind::Comma) && self.peek_word(1, "and") {
                self.bump(Paint::None)?;
                self.bump(Paint::Stem)?;
                continue;
            }
            if self.at_word("and") {
                self.bump(Paint::Stem)?;
                continue;
            }
            break;
        }
        Ok(Expr::List(items))
    }
    fn parse_construct(&mut self) -> Result<Expr, ParseError> {
        self.bump(Paint::Stem)?;
        let mut name = Vec::new();
        while self.at_kind(Kind::Word) && !self.at_word("with") && !self.at_word("and") && !self.boundary() {
            name.push(self.bump(Paint::Name)?.text);
        }
        if name.is_empty() {
            return Err(self.err("expected a name"));
        }
        let key = name.join(" ");
        let fields = if self.at_word("with") {
            self.bump(Paint::Stem)?;
            let mut fields = Vec::new();
            loop {
                let _ = self.eat_article()?;
                let mut fname = Vec::new();
                while self.at_kind(Kind::Word) && !self.at_word("as") && !self.boundary() {
                    fname.push(self.bump(Paint::Name)?.text);
                }
                if fname.is_empty() || !self.eat_word("as", Paint::Stem)? {
                    return Err(self.err("expected a field"));
                }
                let value = self.expr_stop_and()?;
                let fname = if fname.len() == 1 { fname[0].clone() } else { camel(&fname) };
                fields.push((fname, value));
                if self.continues_field(&key) {
                    self.bump(Paint::Stem)?;
                    continue;
                }
                break;
            }
            fields
        } else {
            vec![]
        };
        Ok(Expr::Construct { name, fields })
    }
    fn continues_field(&self, key: &str) -> bool {
        if !self.at_word("and") {
            return false;
        }
        let article = self.peek(1).is_some_and(|t| matches!(t.text.as_str(), "the" | "a" | "an"));
        if !article {
            return false;
        }
        let Some(name) = self.peek(2).filter(|t| t.kind == Kind::Word).map(|t| t.text.clone()) else {
            return false;
        };
        match self.known.get(key) {
            Some(k) if !k.fields.is_empty() => k.fields.iter().any(|f| f == &name),
            Some(_) => false,
            None => true,
        }
    }
    fn secret_phrase_here(&self) -> bool {
        (self.at_word("the") && self.peek_word(1, "release") && self.peek_word(2, "key"))
            || (self.at_word("the") && self.peek_word(1, "signing") && self.peek_word(2, "key"))
            || (self.at_word("the") && self.peek_word(1, "decapsulation") && self.peek_word(2, "key"))
            || (self.at_word("the") && self.peek_word(1, "secret") && self.peek_word(2, "bytes"))
    }
    fn parse_secret_name(&mut self) -> Result<Expr, ParseError> {
        self.bump(Paint::Stem)?;
        let a = self.bump(Paint::Name)?.text;
        let b = self.bump(Paint::Name)?.text;
        Ok(Expr::Name(vec![a, b]))
    }
    fn name_stop(&self) -> bool {
        self.boundary()
            || self.at_word("with")
            || self.at_word("and")
            || self.at_word("or")
            || self.at_word("as")
            || self.at_word("is")
            || self.at_word("of")
            || self.at_word("plus")
            || self.at_word("minus")
            || self.at_word("times")
            || self.at_word("not")
            || self.at_word("when")
            || self.at_word("from")
            || self.at_word("to")
            || self.at_word("divided")
            || self.at_phrase("or else")
            || self.at_phrase("followed by")
            || self.at_phrase("is not")
            || self.at_phrase("is less than")
            || self.at_phrase("is more than")
            || self.at_phrase("is at least")
            || self.at_phrase("is at most")
            || self.at_phrase("is empty")
            || self.at_phrase("is not empty")
            || self.at_phrase("changed to")
    }
    fn parse_name_expr(&mut self) -> Result<Expr, ParseError> {
        let _ = self.eat_article()?;
        if !self.at_kind(Kind::Word) {
            return Err(self.err("expected a name"));
        }
        let mut words = vec![self.bump(Paint::Name)?.text];
        while self.at_kind(Kind::Word) && !self.name_stop() {
            let next = self.cur().unwrap().text.clone();
            let mut trial = words.clone();
            trial.push(next);
            let key = trial.join(" ");
            let so_far = format!("{} ", words.join(" "));
            let more = self.known.contains_key(&key) || self.known.keys().any(|k| k.starts_with(&so_far) || k == &key);
            if more {
                words.push(self.bump(Paint::Name)?.text);
            } else {
                break;
            }
        }
        Ok(Expr::Name(words))
    }
}

#[derive(Clone, Copy)]
enum ExprKind {
    Words,
    Lines,
    Entries,
    Count,
    Last,
}

fn push_followed(left: Expr, right: Expr) -> Expr {
    match left {
        Expr::Followed(mut xs) => {
            xs.push(right);
            Expr::Followed(xs)
        }
        other => Expr::Followed(vec![other, right]),
    }
}

fn open_item(open: OpenDef) -> Item {
    match open.kind {
        DefKind::Enum => Item::Enum { name: open.name, cases: open.cases },
        DefKind::Struct => Item::Struct { name: open.name, proto: open.proto, fields: open.fields, derived: open.derived },
        DefKind::Protocol => Item::Protocol { name: open.name, fields: open.reqs, methods: open.methods },
    }
}

fn merge_if_answer(stmts: Vec<Stmt>) -> Vec<Stmt> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < stmts.len() {
        let merge = matches!(&stmts[i], Stmt::If { then, otherwise: None, .. } if matches!(then.as_slice(), [Stmt::Answer(_)]))
            && stmts.get(i + 1).is_some_and(|s| matches!(s, Stmt::Answer(_)));
        if merge {
            let Stmt::If { cond, then, .. } = stmts[i].clone() else { unreachable!() };
            out.push(Stmt::If { cond, then, otherwise: Some(vec![stmts[i + 1].clone()]) });
            i += 2;
        } else {
            out.push(stmts[i].clone());
            i += 1;
        }
    }
    out
}

#[derive(Clone)]
struct Piece {
    text: String,
    quoted: bool,
}

fn pieces_of(lines: &[Line], mark: (usize, usize)) -> Vec<Piece> {
    let (li, mut ti) = mark;
    let mut out = Vec::new();
    while li < lines.len() {
        if ti >= lines[li].toks.len() {
            break;
        }
        let t = &lines[li].toks[ti];
        if t.kind == Kind::Dot || t.kind == Kind::Colon {
            break;
        }
        match t.kind {
            Kind::Word => out.push(Piece { text: t.text.clone(), quoted: false }),
            Kind::Phrase => {
                for w in t.text.split(' ') {
                    out.push(Piece { text: w.to_string(), quoted: false });
                }
            }
            Kind::Str => out.push(Piece { text: t.text.clone(), quoted: true }),
            Kind::Int | Kind::Float => out.push(Piece { text: t.text.clone(), quoted: false }),
            _ => {}
        }
        ti += 1;
    }
    out
}

fn piece_pos(lines: &[Line], mark: (usize, usize)) -> (usize, usize) {
    lines.get(mark.0).and_then(|l| l.toks.get(mark.1)).map(|t| (t.line, t.col)).unwrap_or((1, 1))
}

fn render_piece(p: &Piece) -> String {
    if p.quoted {
        format!("\"{}\"", p.text.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        p.text.clone()
    }
}

fn render_pieces(ps: &[Piece]) -> String {
    ps.iter().map(render_piece).collect::<Vec<_>>().join(" ")
}

fn suggest(pieces: &[Piece], defined: &HashSet<String>) -> Option<String> {
    if pieces.is_empty() {
        return None;
    }
    if let Some(s) = synonym(pieces, defined) {
        return Some(s);
    }
    if pieces.len() > 12 {
        return None;
    }
    let mut best: Option<(usize, u8, String)> = None;
    for (n, slots) in hint_patterns() {
        if let Some((dist, holes)) = align(pieces, &slots) {
            let replace = best.as_ref().map(|(d, pn, _)| dist < *d || (dist == *d && n < *pn)).unwrap_or(true);
            if replace {
                best = Some((dist, n, render_slots(&slots, &holes)));
            }
        }
    }
    best.map(|(_, _, s)| s)
}

fn synonym(pieces: &[Piece], defined: &HashSet<String>) -> Option<String> {
    let words: Vec<&str> = pieces.iter().map(|p| p.text.as_str()).collect();
    if words.first() == Some(&"Set") {
        if let Some(i) = words.iter().position(|w| *w == "to") {
            if i >= 2 && i + 1 < words.len() {
                let name = words[1..i].join(" ");
                let expr = render_pieces(&pieces[i + 1..]);
                let key = words.get(1).copied().unwrap_or("");
                return if defined.contains(&name) || defined.contains(key) {
                    Some(format!("Change {name} to {expr}."))
                } else {
                    Some(format!("Start with {name} at {expr}."))
                };
            }
        }
    }
    if words.first() == Some(&"Print") && words.len() > 1 {
        return Some(format!("Say {}.", render_pieces(&pieces[1..])));
    }
    if words.first() == Some(&"Let") {
        if let Some(i) = words.iter().position(|w| *w == "be") {
            if i >= 2 && i + 1 < words.len() {
                let name = words[1..i].join(" ");
                return Some(format!("Remember {name} as {}.", render_pieces(&pieces[i + 1..])));
            }
        }
    }
    if words.first() == Some(&"Increment") && words.len() == 2 {
        return Some(format!("Add 1 to {}.", words[1]));
    }
    if words.first() == Some(&"Decrement") && words.len() == 2 {
        return Some(format!("Subtract 1 from {}.", words[1]));
    }
    if let Some(i) = words.iter().position(|w| *w == "becomes") {
        if i >= 1 && i + 1 < words.len() {
            let name = words[..i].join(" ");
            return Some(format!("Change {name} to {}.", render_pieces(&pieces[i + 1..])));
        }
    }
    None
}

#[derive(Clone)]
enum Slot {
    W(&'static str),
    H,
}

fn hint_patterns() -> Vec<(u8, Vec<Slot>)> {
    use Slot::*;
    vec![
        (1, vec![H, W("screen")]),
        (2, vec![W("Start"), W("with"), H, W("at"), H]),
        (3, vec![W("Show"), H, W("as"), W("the"), W("title")]),
        (4, vec![W("Show"), W("a"), H, W("button")]),
        (6, vec![W("Add"), H, W("to"), H]),
        (7, vec![W("Subtract"), H, W("from"), H]),
        (8, vec![W("Change"), H, W("to"), H]),
        (9, vec![W("Say"), H]),
        (10, vec![W("Remember"), H, W("as"), H]),
    ]
}

fn render_slots(slots: &[Slot], holes: &[String]) -> String {
    let mut hi = 0;
    let mut parts = Vec::new();
    for s in slots {
        match s {
            Slot::W(w) => parts.push((*w).to_string()),
            Slot::H => {
                if let Some(h) = holes.get(hi) {
                    parts.push(h.clone());
                    hi += 1;
                }
            }
        }
    }
    let mut s = parts.join(" ");
    s.push('.');
    s
}

fn align(toks: &[Piece], slots: &[Slot]) -> Option<(usize, Vec<String>)> {
    fn rec(ti: usize, si: usize, dist: usize, holes: &[String], toks: &[Piece], slots: &[Slot], best: &mut Option<(usize, Vec<String>)>) {
        if dist > 2 {
            return;
        }
        if best.as_ref().is_some_and(|(d, _)| dist > *d) {
            return;
        }
        if ti == toks.len() && si == slots.len() {
            let need = slots.iter().filter(|s| matches!(s, Slot::H)).count();
            if holes.len() == need && best.as_ref().map(|(d, _)| dist < *d).unwrap_or(true) {
                *best = Some((dist, holes.to_vec()));
            }
            return;
        }
        if ti < toks.len() && si < slots.len() {
            match &slots[si] {
                Slot::W(w) if toks[ti].text == *w => rec(ti + 1, si + 1, dist, holes, toks, slots, best),
                Slot::H => {
                    let mut h = holes.to_vec();
                    h.push(render_piece(&toks[ti]));
                    rec(ti + 1, si + 1, dist, &h, toks, slots, best);
                }
                Slot::W(_) => rec(ti + 1, si + 1, dist + 1, holes, toks, slots, best),
            }
        }
        if ti < toks.len() {
            rec(ti + 1, si, dist + 1, holes, toks, slots, best);
        }
        if si < slots.len() {
            rec(ti, si + 1, dist + 1, holes, toks, slots, best);
        }
    }
    let mut best = None;
    rec(0, 0, 0, &[], toks, slots, &mut best);
    best
}

fn lev(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0; b.len() + 1];
    for i in 1..=a.len() {
        cur[0] = i;
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

fn closest_name<'a>(typed: &str, defined: impl IntoIterator<Item = &'a String>) -> Option<String> {
    let mut best: Option<(usize, String)> = None;
    for name in defined {
        let d = lev(typed, name);
        if d <= 1 && d > 0 && best.as_ref().map(|(b, _)| d < *b).unwrap_or(true) {
            best = Some((d, name.clone()));
        }
    }
    best.map(|(_, s)| s)
}

fn quote(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '"' => o.push_str("\\\""),
            '\n' => o.push_str("\\n"),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn escape_interp(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '"' => o.push_str("\\\""),
            '\n' => o.push_str("\\n"),
            c => o.push(c),
        }
    }
    o
}

fn pad(n: usize) -> String {
    "  ".repeat(n)
}

fn emit_type(t: &Type) -> String {
    match t {
        Type::Named(n) => n.clone(),
        Type::List(i) => format!("List of {}", emit_type(i)),
        Type::Nothing => "nothing".into(),
        Type::Map(k, v) => format!("Map of {} and {}", emit_type(k), emit_type(v)),
        Type::Or(a, b) => match (a.as_ref(), b.as_ref()) {
            (other, Type::Nothing) | (Type::Nothing, other) => format!("{} or nothing", emit_type(other)),
            _ => format!("{} or {}", emit_type(a), emit_type(b)),
        },
    }
}

fn is_num(t: &Type) -> bool {
    matches!(t, Type::Named(n) if n == "Int" || n == "Float")
}

fn known_ty(words: &[String], known: &HashMap<String, Known>) -> Option<Type> {
    known.get(&words.join(" ")).map(|k| Type::Named(k.parent.clone()))
}

fn named(s: &str) -> Type {
    Type::Named(s.into())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ctx {
    Top,
    Click,
}

#[derive(Clone, Copy)]
struct Span {
    line: usize,
    col: usize,
}

impl Span {
    fn of(p: &P) -> Self {
        let (line, col) = p.pos();
        Self { line, col }
    }
    fn err(self, code: &str, msg: impl Into<String>) -> ParseError {
        perr(self.line, self.col, code, msg)
    }
    fn disagree(self, name: &str, a: &Type, b: &Type) -> ParseError {
        self.err("JB2004", format!("To {name} answers with {} and {}. Add `answer with <type>`.", emit_type(a), emit_type(b)))
    }
    fn ret_err(self, name: &str, err: &InferErr) -> ParseError {
        self.err("JB2004", format!("To {name}: {}. Add `answer with <type>`.", err.cause()))
    }
    fn settle(self, name: &str, answers: Answers, fallback: Option<Type>) -> Result<Type, ParseError> {
        match (answers, fallback) {
            (Answers::Agree(t), _) => Ok(t),
            (Answers::Disagree(a, b), _) => Err(self.disagree(name, &a, &b)),
            (Answers::NoAnswers, Some(t)) => Ok(t),
            (Answers::NoAnswers, None) => Err(self.err("JB2004", format!("To {name} has no Answer. Add `answer with <type>`."))),
        }
    }
}

struct Callable<'a> {
    name: &'a str,
    params: &'a [(String, Type)],
    written: Option<Type>,
}

enum InferErr {
    Unknown(String),
    Mismatch(String),
    Undetermined(String),
    Recursive,
}

impl InferErr {
    fn cause(&self) -> String {
        match self {
            InferErr::Unknown(n) => format!("unknown name {n}"),
            InferErr::Mismatch(m) | InferErr::Undetermined(m) => m.clone(),
            InferErr::Recursive => "recursive call".into(),
        }
    }
}

struct Env<'a> {
    known: &'a HashMap<String, Known>,
    returns: &'a HashMap<String, Type>,
    here: Option<&'a str>,
}

enum Answers {
    NoAnswers,
    Agree(Type),
    Disagree(Type, Type),
}

fn agree(types: &[Type]) -> Answers {
    let Some((first, rest)) = types.split_first() else { return Answers::NoAnswers };
    match rest.iter().find(|t| *t != first) {
        Some(other) => Answers::Disagree(first.clone(), (*other).clone()),
        None => Answers::Agree(first.clone()),
    }
}

fn list_elem(t: &Type) -> Option<Type> {
    match t {
        Type::List(inner) => Some((**inner).clone()),
        _ => None,
    }
}

fn is_bool(t: &Type) -> bool {
    matches!(t, Type::Named(n) if n == "Bool")
}

fn field_ty(known: &HashMap<String, Known>, parent: &str, field: &str) -> Option<Type> {
    known.values().find(|k| k.kind == NKind::Struct && k.parent == parent).and_then(|k| k.field_tys.get(field).cloned())
}

fn call_ty(verb: &str, env: &Env) -> Result<Type, InferErr> {
    if env.here == Some(verb) && !env.returns.contains_key(verb) {
        return Err(InferErr::Recursive);
    }
    env.returns.get(verb).cloned().ok_or_else(|| InferErr::Undetermined(format!("unknown function {verb}")))
}

fn name_ty(words: &[String], scope: &HashMap<String, Type>, env: &Env) -> Result<Type, InferErr> {
    words
        .first()
        .filter(|_| words.len() == 1)
        .and_then(|w| scope.get(w))
        .cloned()
        .map(Ok)
        .unwrap_or_else(|| known_ty(words, env.known).ok_or_else(|| InferErr::Unknown(words.join(" "))))
}

fn infer_each(xs: &[Expr], scope: &HashMap<String, Type>, env: &Env) -> Result<(), InferErr> {
    for x in xs {
        infer(x, scope, env)?;
    }
    Ok(())
}

fn infer(e: &Expr, scope: &HashMap<String, Type>, env: &Env) -> Result<Type, InferErr> {
    match e {
        Expr::Int(_) => Ok(named("Int")),
        Expr::Float(_) => Ok(named("Float")),
        Expr::Str(_) | Expr::NewLine => Ok(named("Text")),
        Expr::Followed(xs) => {
            infer_each(xs, scope, env)?;
            Ok(named("Text"))
        }
        Expr::Joined(a, b) => {
            infer(a, scope, env)?;
            infer(b, scope, env)?;
            Ok(named("Text"))
        }
        Expr::Shown(a, _) => {
            infer(a, scope, env)?;
            Ok(named("Text"))
        }
        Expr::Yes | Expr::No => Ok(named("Bool")),
        Expr::Nothing => Ok(Type::Nothing),
        Expr::EmptyTable => Err(InferErr::Undetermined("an empty table has no key type".into())),
        Expr::Name(w) => name_ty(w, scope, env),
        Expr::Field(obj, field) => {
            let t = infer(obj, scope, env)?;
            let Type::Named(parent) = &t else {
                return Err(InferErr::Undetermined(format!("the {field} of a {}", emit_type(&t))));
            };
            field_ty(env.known, parent, field).ok_or_else(|| InferErr::Unknown(field.clone()))
        }
        Expr::Call(verb, args) => {
            infer_each(args, scope, env)?;
            call_ty(verb, env)
        }
        Expr::TryCall(verb, arg) => {
            infer(arg, scope, env)?;
            call_ty(verb, env)
        }
        Expr::Bin(op, a, b) => {
            let ta = infer(a, scope, env)?;
            let tb = infer(b, scope, env)?;
            if ta == tb && is_num(&ta) {
                Ok(ta)
            } else if is_num(&ta) || is_num(&tb) {
                Err(InferErr::Mismatch(format!("{} does not match {}", emit_type(&ta), emit_type(&tb))))
            } else {
                Err(InferErr::Mismatch(format!("{op} needs a whole number or a decimal")))
            }
        }
        Expr::Cmp(_, a, b) => {
            let ta = infer(a, scope, env)?;
            let tb = infer(b, scope, env)?;
            if comparable(&ta, &tb) {
                Ok(named("Bool"))
            } else {
                Err(InferErr::Mismatch(format!("{} does not match {}", emit_type(&ta), emit_type(&tb))))
            }
        }
        Expr::And(a, b) | Expr::Or(a, b) => {
            let ta = infer(a, scope, env)?;
            let tb = infer(b, scope, env)?;
            if is_bool(&ta) && is_bool(&tb) {
                Ok(named("Bool"))
            } else {
                Err(InferErr::Mismatch("and and or need yes or no".into()))
            }
        }
        Expr::Not(a) => {
            let t = infer(a, scope, env)?;
            if is_bool(&t) { Ok(named("Bool")) } else { Err(InferErr::Mismatch("not needs yes or no".into())) }
        }
        Expr::Neg(a) => {
            let t = infer(a, scope, env)?;
            if is_num(&t) { Ok(t) } else { Err(InferErr::Mismatch("a minus sign needs a whole number or a decimal".into())) }
        }
        Expr::OrElse(a, b) => {
            let ta = infer(a, scope, env)?;
            let tb = infer(b, scope, env)?;
            match &ta {
                Type::Or(ok, _) if **ok == tb => Ok(tb),
                other if other == &tb => Ok(tb),
                _ => Err(InferErr::Mismatch(format!("{} does not match {}", emit_type(&ta), emit_type(&tb)))),
            }
        }
        Expr::IsEmpty(a, _) => infer_unary(a, scope, env, |_| Ok(named("Bool"))),
        Expr::CountOf(a) => infer_unary(a, scope, env, |_| Ok(named("Int"))),
        Expr::Trimmed(a) => infer_unary(a, scope, env, |_| Ok(named("Text"))),
        Expr::Words(a) => infer_unary(a, scope, env, text_list),
        Expr::Lines(a) => infer_unary(a, scope, env, text_list),
        Expr::Entries(a) => infer_unary(a, scope, env, |t| match t {
            Type::Map(_, _) => Err(InferErr::Undetermined("entries of a table need a written answer with".into())),
            _ => Err(InferErr::Mismatch("entries needs a table".into())),
        }),
        Expr::Last(a) => infer_unary(a, scope, env, |t| {
            list_elem(&t).map(|elem| Type::Or(Box::new(elem), Box::new(Type::Nothing))).ok_or_else(|| InferErr::Undetermined("last needs a list".into()))
        }),
        Expr::ParseInt(a) => infer_unary(a, scope, env, |_| Ok(Type::Or(Box::new(named("Int")), Box::new(Type::Nothing)))),
        Expr::Starts(a, b) => infer_pair(a, b, scope, env, named("Bool")),
        Expr::Split(a, b) => infer_pair(a, b, scope, env, Type::List(Box::new(named("Text")))),
        Expr::List(xs) => {
            if xs.is_empty() {
                return Err(InferErr::Undetermined("an empty list has no element type".into()));
            }
            let ts = xs.iter().map(|x| infer(x, scope, env)).collect::<Result<Vec<_>, _>>()?;
            match agree(&ts) {
                Answers::Agree(t) => Ok(Type::List(Box::new(t))),
                Answers::Disagree(a, b) => Err(InferErr::Mismatch(format!("{} does not match {}", emit_type(&a), emit_type(&b)))),
                Answers::NoAnswers => Err(InferErr::Undetermined("an empty list has no element type".into())),
            }
        }
        Expr::Item { index, of } => {
            let ix = infer(index, scope, env)?;
            if ix != named("Int") {
                return Err(InferErr::Mismatch("an item index is a whole number".into()));
            }
            list_elem(&infer(of, scope, env)?).ok_or_else(|| InferErr::Undetermined("item needs a list".into()))
        }
        Expr::Scan { list, start, verb } => {
            infer(list, scope, env)?;
            let start_ty = infer(start, scope, env)?;
            let verb_ty = call_ty(verb, env)?;
            if verb_ty == start_ty { Ok(start_ty) } else { Err(InferErr::Mismatch(format!("{} does not match {}", emit_type(&verb_ty), emit_type(&start_ty)))) }
        }
        Expr::Ordered(list, key) => {
            infer(key, scope, env)?;
            infer(list, scope, env)
        }
        Expr::Construct { name, fields } => {
            for (_, value) in fields {
                infer(value, scope, env)?;
            }
            known_ty(name, env.known).ok_or_else(|| InferErr::Undetermined(format!("unknown type {}", name.join(" "))))
        }
        Expr::With { obj, fields } => {
            let t = infer(obj, scope, env)?;
            for (_, value) in fields {
                infer(value, scope, env)?;
            }
            Ok(t)
        }
        Expr::When { cond, yes, no } => {
            let c = infer(cond, scope, env)?;
            if !is_bool(&c) {
                return Err(InferErr::Mismatch("when needs yes or no".into()));
            }
            let a = infer(yes, scope, env)?;
            let b = infer(no, scope, env)?;
            if a == b { Ok(a) } else { Err(InferErr::Mismatch(format!("{} does not match {}", emit_type(&a), emit_type(&b)))) }
        }
    }
}

struct Answered {
    types: Vec<Type>,
    recursive: bool,
}

impl Answered {
    fn empty() -> Self {
        Self { types: Vec::new(), recursive: false }
    }
    fn value(t: Type) -> Self {
        Self { types: vec![t], recursive: false }
    }
    fn recursive() -> Self {
        Self { types: Vec::new(), recursive: true }
    }
    fn append(self, other: Self) -> Self {
        Self {
            types: self.types.into_iter().chain(other.types).collect(),
            recursive: self.recursive || other.recursive,
        }
    }
}

fn extend(scope: HashMap<String, Type>, name: String, ty: Type) -> HashMap<String, Type> {
    scope.into_iter().chain(std::iter::once((name, ty))).collect()
}

fn infer_unary(a: &Expr, scope: &HashMap<String, Type>, env: &Env, then: impl FnOnce(Type) -> Result<Type, InferErr>) -> Result<Type, InferErr> {
    then(infer(a, scope, env)?)
}

fn infer_pair(a: &Expr, b: &Expr, scope: &HashMap<String, Type>, env: &Env, ty: Type) -> Result<Type, InferErr> {
    infer(a, scope, env)?;
    infer(b, scope, env)?;
    Ok(ty)
}

fn text_list(t: Type) -> Result<Type, InferErr> {
    if t == named("Text") { Ok(Type::List(Box::new(named("Text")))) } else { Err(InferErr::Mismatch("words and lines need text".into())) }
}

fn comparable(a: &Type, b: &Type) -> bool {
    a == b || nothing_side(a, b) || nothing_side(b, a)
}

fn nothing_side(value: &Type, other: &Type) -> bool {
    matches!(other, Type::Nothing) && contains_nothing(value)
}

fn contains_nothing(t: &Type) -> bool {
    match t {
        Type::Nothing => true,
        Type::Or(left, right) => contains_nothing(left) || contains_nothing(right),
        _ => false,
    }
}

fn binding(stmt: &Stmt, scope: &HashMap<String, Type>, env: &Env) -> Option<(String, Type)> {
    match stmt {
        Stmt::Remember(name, expr) => infer(expr, scope, env).ok().map(|t| (name.clone(), t)),
        Stmt::From(pipe) => pipe.result.clone().zip(pipe_ty(pipe, scope, env)),
        _ => None,
    }
}

fn bind(scope: HashMap<String, Type>, stmt: &Stmt, env: &Env) -> HashMap<String, Type> {
    match binding(stmt, &scope, env) {
        Some((name, ty)) => extend(scope, name, ty),
        None => scope,
    }
}

fn for_scope(scope: &HashMap<String, Type>, name: &str, iter: &Expr, env: &Env) -> HashMap<String, Type> {
    match infer(iter, scope, env).ok().and_then(|t| list_elem(&t)) {
        Some(elem) => extend(scope.clone(), name.to_string(), elem),
        None => scope.clone(),
    }
}

fn arm_scope(scope: &HashMap<String, Type>, pat: &Pat, expr: &Expr, env: &Env) -> HashMap<String, Type> {
    match pat {
        Pat::Case { name, fields } => case_fields(name, fields, env)
            .into_iter()
            .fold(scope.clone(), |sc, (field, ty)| extend(sc, field, ty)),
        Pat::Works => or_side(scope, expr, env, true),
        Pat::Fails => or_side(scope, expr, env, false),
        Pat::Nothing => scope.clone(),
    }
}

fn case_fields(name: &str, fields: &[String], env: &Env) -> Vec<(String, Type)> {
    let tys = env
        .known
        .iter()
        .find(|(key, k)| matches!(k.kind, NKind::Case) && camel(&split_key(key)) == name)
        .map(|(_, k)| k.field_tys.clone())
        .unwrap_or_default();
    fields.iter().filter_map(|field| tys.get(field).cloned().map(|ty| (field.clone(), ty))).collect()
}

fn split_key(key: &str) -> Vec<String> {
    key.split(' ').map(|w| w.to_string()).collect()
}

fn or_side(scope: &HashMap<String, Type>, expr: &Expr, env: &Env, works: bool) -> HashMap<String, Type> {
    let Some(Type::Or(ok, err)) = infer(expr, scope, env).ok() else {
        return scope.clone();
    };
    let side = if works { *ok } else { *err };
    extend(scope.clone(), "it".into(), side)
}

fn pipe_ty(pipe: &Pipe, scope: &HashMap<String, Type>, env: &Env) -> Option<Type> {
    pipe.steps.iter().try_fold(infer(&pipe.source, scope, env).ok()?, |ty, step| step_ty(ty, step, scope, env)).ok()
}

fn step_ty(ty: Type, step: &Step, scope: &HashMap<String, Type>, env: &Env) -> Result<Type, ()> {
    match step {
        Step::Keep { .. } | Step::Order { .. } | Step::Call(_) | Step::Number(_) => Ok(ty),
        Step::Count { .. } => Ok(Type::Map(Box::new(list_elem(&ty).ok_or(())?), Box::new(named("Int")))),
        Step::Write { name, expr } => {
            let elem = list_elem(&ty).ok_or(())?;
            let sc = extend(scope.clone(), name.clone(), elem);
            infer(expr, &sc, env).map(|t| Type::List(Box::new(t))).map_err(|_| ())
        }
        Step::Try { .. } => Err(()),
    }
}

fn answer_types(body: &[Stmt], scope: &HashMap<String, Type>, env: &Env) -> Result<Answered, InferErr> {
    body.iter()
        .filter(|s| !matches!(s, Stmt::Comment(_)))
        .try_fold((scope.clone(), Answered::empty()), |(sc, acc), s| {
            let sc = bind(sc, s, env);
            let more = stmt_answers(s, &sc, env)?;
            Ok((sc, acc.append(more)))
        })
        .map(|(_, acc)| acc)
}

fn stmt_answers(s: &Stmt, scope: &HashMap<String, Type>, env: &Env) -> Result<Answered, InferErr> {
    match s {
        Stmt::Answer(e) => match infer(e, scope, env) {
            Ok(t) => Ok(Answered::value(t)),
            Err(InferErr::Recursive) => Ok(Answered::recursive()),
            Err(err) => Err(err),
        },
        Stmt::Stop(_) | Stmt::Say(_) | Stmt::Remember(_, _) | Stmt::Add(_, _) | Stmt::Sub(_, _) | Stmt::Change(_, _) | Stmt::From(_) | Stmt::Load { .. } | Stmt::Comment(_) => Ok(Answered::empty()),
        Stmt::If { then, otherwise, .. } => {
            let yes = answer_types(then, scope, env)?;
            let no = otherwise.as_ref().map(|b| answer_types(b, scope, env)).transpose()?.unwrap_or_else(Answered::empty);
            Ok(yes.append(no))
        }
        Stmt::Look { expr, arms } => arms.iter().try_fold(Answered::empty(), |acc, arm| {
            let sc = arm_scope(scope, &arm.pat, expr, env);
            Ok(acc.append(answer_types(&arm.body, &sc, env)?))
        }),
        Stmt::For { name, iter, body } => answer_types(body, &for_scope(scope, name, iter, env), env),
    }
}

fn start_ty(e: &Expr) -> String {
    let scope = HashMap::new();
    let known = HashMap::new();
    let returns = HashMap::new();
    let env = Env { known: &known, returns: &returns, here: None };
    match infer(e, &scope, &env) {
        Ok(Type::Named(n)) if matches!(n.as_str(), "Int" | "Float" | "Text" | "Bool") => n,
        _ => "Int".into(),
    }
}

fn field_types(fields: &[(String, Expr)]) -> HashMap<String, Type> {
    fields.iter().map(|(n, e)| (n.clone(), Type::Named(start_ty(e)))).collect()
}

fn check_title(e: &Expr, fields: &HashMap<String, Type>, span: Span) -> Result<(), ParseError> {
    let known = HashMap::new();
    let returns = HashMap::new();
    let env = Env { known: &known, returns: &returns, here: None };
    match infer(e, fields, &env) {
        Ok(_) => Ok(()),
        Err(InferErr::Unknown(n)) => {
            let msg = match closest_name(&n, fields.keys()) {
                Some(hint) => format!("unknown name {n}; did you mean {hint}?"),
                None => format!("unknown name {n}"),
            };
            Err(span.err("JB2005", msg))
        }
        Err(InferErr::Mismatch(m)) => Err(span.err("JB2003", m)),
        Err(InferErr::Undetermined(m)) => Err(span.err("JB2004", m)),
        Err(InferErr::Recursive) => Err(span.err("JB2004", "recursive call")),
    }
}


fn emit(items: &[Item], known: &HashMap<String, Known>) -> String {
    if items.iter().any(|i| matches!(i, Item::Screen(_))) {
        let mut out = String::new();
        for i in items {
            match i {
                Item::Comment(c) => out.push_str(&format!("-- {c}\n")),
                Item::Screen(s) => out.push_str(&emit_screen(s)),
                _ => {}
            }
        }
        if !out.ends_with('\n') {
            out.push('\n');
        }
        return out;
    }
    let mut out = String::new();
    let mut stmts = Vec::new();
    for item in items {
        match item {
            Item::Comment(c) if stmts.is_empty() => out.push_str(&format!("-- {c}\n")),
            Item::Comment(c) => stmts.push(Stmt::Comment(c.clone())),
            Item::Stmt(s) => stmts.push(s.clone()),
            other => out.push_str(&emit_item(other, known)),
        }
    }
    if !stmts.is_empty() {
        out.push_str("to main\n");
        for s in &stmts {
            out.push_str(&emit_stmt(s, known, None, false, 1));
        }
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

fn emit_item(item: &Item, known: &HashMap<String, Known>) -> String {
    match item {
        Item::Enum { name, cases } => {
            let mut s = format!("type {name} is one of\n");
            for c in cases {
                let cname = camel(&c.name);
                if c.fields.is_empty() {
                    s.push_str(&format!("  {cname}\n"));
                } else {
                    let fs: Vec<String> = c.fields.iter().map(|f| format!("{}: {}", f.name, emit_type(&f.ty))).collect();
                    s.push_str(&format!("  {cname}({})\n", fs.join(", ")));
                }
            }
            s
        }
        Item::Struct { name, proto, fields, derived } => {
            let head = if let Some(p) = proto { format!("type {name}: {p} has\n") } else { format!("type {name} has\n") };
            let mut s = head;
            for f in fields {
                s.push_str(&format!("  {}: {}\n", f.name, emit_type(&f.ty)));
            }
            for (n, e) in derived {
                s.push_str(&format!("  let {n} be {}\n", emit_expr(e, known, None, false)));
            }
            if fields.is_empty() && derived.is_empty() {
                s.push_str("  name: Text\n");
            }
            s
        }
        Item::Protocol { name, fields, methods } => {
            let mut s = format!("protocol {name}\n");
            for (n, t) in fields {
                s.push_str(&format!("  {n}: {}\n", emit_type(t)));
            }
            for m in methods {
                s.push_str(&emit_func(m, known, 1));
            }
            if fields.is_empty() && methods.is_empty() {
                s.push_str("  name: Text\n");
            }
            s
        }
        Item::Func(f) => emit_func(f, known, 0),
        Item::Comment(c) => format!("-- {c}\n"),
        Item::Stmt(st) => emit_stmt(st, known, None, false, 0),
        Item::Screen(sc) => emit_screen(sc),
    }
}

fn emit_func(f: &Func, known: &HashMap<String, Known>, ind: usize) -> String {
    let mut s = format!("{}to {}", pad(ind), f.name);
    if !f.params.is_empty() {
        let ps: Vec<String> = f.params.iter().map(|(n, t)| format!("{n}: {}", emit_type(t))).collect();
        s.push_str(&format!("({})", ps.join(", ")));
    }
    if let Some(ret) = &f.ret {
        s.push_str(&format!(" gives {}", emit_type(ret)));
    }
    s.push('\n');
    if f.body.is_empty() {
        s.push_str(&format!("{}0\n", pad(ind + 1)));
    }
    for st in &f.body {
        s.push_str(&emit_stmt(st, known, None, false, ind + 1));
    }
    s
}

fn emit_screen(s: &Screen) -> String {
    let mut actions = Vec::new();
    for show in &s.shows {
        if let Show::Button { click: Some(c), .. } = show {
            actions.push(click_name(c));
        }
    }
    let mut seen = HashMap::<String, usize>::new();
    let mut unique = Vec::new();
    for a in actions {
        let n = seen.entry(a.clone()).or_insert(0);
        *n += 1;
        if *n == 1 {
            unique.push(a);
        } else {
            unique.push(format!("{a}{}", *n));
        }
    }
    let mut out = "type State has\n".to_string();
    if s.fields.is_empty() {
        out.push_str("  count: Int\n");
    }
    for (n, e) in &s.fields {
        out.push_str(&format!("  {n}: {}\n", start_ty(e)));
    }
    out.push_str("\ntype Action is one of\n");
    if unique.is_empty() {
        out.push_str("  stay\n");
    }
    for a in &unique {
        out.push_str(&format!("  {a}\n"));
    }
    out.push_str("\nto update(state: State, action: Action) gives State\n");
    out.push_str("  match action\n");
    let mut ai = 0;
    for show in &s.shows {
        if let Show::Button { click: Some(c), .. } = show {
            let an = &unique[ai];
            ai += 1;
            let body = match c {
                Click::Add { amount, field } => format!("state with ({field}: state.{field} + {})", emit_expr(amount, &HashMap::new(), None, false)),
                Click::Sub { amount, field } => format!("state with ({field}: state.{field} - {})", emit_expr(amount, &HashMap::new(), None, false)),
                Click::Change { field, value } => format!("state with ({field}: {})", emit_expr(value, &HashMap::new(), None, false)),
            };
            out.push_str(&format!("    {an} => {body}\n"));
        }
    }
    if unique.is_empty() {
        out.push_str("    stay => state\n");
    }
    out.push_str(&screen_init(s));
    out
}

fn screen_init(s: &Screen) -> String {
    let args = if s.fields.is_empty() {
        "count: 0".to_string()
    } else {
        s.fields
            .iter()
            .map(|(n, e)| format!("{n}: {}", emit_expr(e, &HashMap::new(), None, false)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!("\nto init gives State\n  State({args})\n")
}

fn click_name(c: &Click) -> String {
    match c {
        Click::Add { amount, field } => format!("add{}To{}", amount_bit(amount), pascal_word(field)),
        Click::Sub { amount, field } => format!("subtract{}From{}", amount_bit(amount), pascal_word(field)),
        Click::Change { field, value } => format!("change{}To{}", pascal_word(field), amount_bit(value)),
    }
}

fn amount_bit(e: &Expr) -> String {
    match e {
        Expr::Int(n) => n.clone(),
        Expr::Name(w) if w.len() == 1 => pascal_word(&w[0]),
        _ => "X".into(),
    }
}

fn emit_stmt(st: &Stmt, known: &HashMap<String, Known>, item: Option<&str>, numbered: bool, ind: usize) -> String {
    match st {
        Stmt::Comment(c) => format!("{}-- {c}\n", pad(ind)),
        Stmt::Say(e) => format!("{}{}\n", pad(ind), emit_say(e, known, item, numbered)),
        Stmt::Remember(n, e) => format!("{}let {n} be {}\n", pad(ind), emit_expr(e, known, item, numbered)),
        Stmt::Answer(e) => format!("{}{}\n", pad(ind), emit_expr(e, known, item, numbered)),
        Stmt::Stop(e) => format!("{}fail {}\n", pad(ind), emit_expr(e, known, item, numbered)),
        Stmt::Add(a, n) => format!("{}{n} with ({n}: {n} + {})\n", pad(ind), emit_expr(a, known, item, numbered)),
        Stmt::Sub(a, n) => format!("{}{n} with ({n}: {n} - {})\n", pad(ind), emit_expr(a, known, item, numbered)),
        Stmt::Change(n, e) => format!("{}{n} with ({n}: {})\n", pad(ind), emit_expr(e, known, item, numbered)),
        Stmt::If { cond, then, otherwise } => {
            if let (Some(a), Some(b)) = (only_answer(then), otherwise.as_ref().and_then(|o| only_answer(o))) {
                return format!(
                    "{}if {} then {} else {}\n",
                    pad(ind),
                    emit_expr(cond, known, item, numbered),
                    emit_expr(a, known, item, numbered),
                    emit_expr(b, known, item, numbered)
                );
            }
            let mut s = format!("{}if {}\n", pad(ind), emit_expr(cond, known, item, numbered));
            for t in then {
                s.push_str(&emit_stmt(t, known, item, numbered, ind + 1));
            }
            if let Some(o) = otherwise {
                s.push_str(&format!("{}else\n", pad(ind)));
                for t in o {
                    s.push_str(&emit_stmt(t, known, item, numbered, ind + 1));
                }
            }
            s
        }
        Stmt::For { name, iter, body } => {
            let mut s = format!("{}for each {name} in {}\n", pad(ind), emit_expr(iter, known, item, numbered));
            for t in body {
                s.push_str(&emit_stmt(t, known, item, numbered, ind + 1));
            }
            s
        }
        Stmt::Look { expr, arms } => {
            let mut s = format!("{}match {}\n", pad(ind), emit_expr(expr, known, item, numbered));
            for arm in arms {
                let pat = match &arm.pat {
                    Pat::Works => "ok(it)".into(),
                    Pat::Fails => "failed(it)".into(),
                    Pat::Nothing => "nothing".into(),
                    Pat::Case { name, fields } => {
                        if fields.is_empty() {
                            name.clone()
                        } else {
                            format!("{name}({})", fields.join(", "))
                        }
                    }
                };
                if let Some(ex) = arm_expr(&arm.body, known, item, numbered) {
                    s.push_str(&format!("{}{pat} => {ex}\n", pad(ind + 1)));
                } else {
                    s.push_str(&format!("{}{pat} =>\n", pad(ind + 1)));
                    for t in &arm.body {
                        s.push_str(&emit_stmt(t, known, item, numbered, ind + 2));
                    }
                }
            }
            s
        }
        Stmt::From(p) => format!("{}{}\n", pad(ind), emit_pipe(p, known)),
        Stmt::Load { kind, vault } => {
            let local = match kind.as_str() {
                "signing key" => "signingKey",
                "decapsulation key" => "decapsulationKey",
                _ => "secretBytes",
            };
            format!("{}let {local} be vault.load({})\n", pad(ind), quote(vault))
        }
    }
}

fn only_answer(stmts: &[Stmt]) -> Option<&Expr> {
    match stmts {
        [Stmt::Answer(e)] => Some(e),
        _ => None,
    }
}

fn arm_expr(body: &[Stmt], known: &HashMap<String, Known>, item: Option<&str>, numbered: bool) -> Option<String> {
    match body {
        [Stmt::Answer(e)] => Some(emit_expr(e, known, item, numbered)),
        [Stmt::Say(e)] => Some(emit_say(e, known, item, numbered)),
        [Stmt::Stop(e)] => Some(format!("fail {}", emit_expr(e, known, item, numbered))),
        [Stmt::If { cond, then, otherwise: Some(o) }] => {
            let a = only_answer(then)?;
            let b = only_answer(o)?;
            Some(format!(
                "if {} then {} else {}",
                emit_expr(cond, known, item, numbered),
                emit_expr(a, known, item, numbered),
                emit_expr(b, known, item, numbered)
            ))
        }
        _ => None,
    }
}

fn emit_say(e: &Expr, known: &HashMap<String, Known>, item: Option<&str>, numbered: bool) -> String {
    if let Some(s) = interp(e, known, item, numbered) {
        format!("print(\"{s}\")")
    } else if let Expr::Joined(a, b) = e {
        format!("print({}.join({}))", emit_expr(a, known, item, numbered), emit_expr(b, known, item, numbered))
    } else if let Expr::Str(s) = e {
        format!("print({})", quote(s))
    } else {
        format!("print(({}).description)", emit_expr(e, known, item, numbered))
    }
}

fn emit_pipe(p: &Pipe, known: &HashMap<String, Known>) -> String {
    let mut segs = vec![emit_expr(&p.source, known, None, false)];
    let mut item = "it".to_string();
    let mut numbered = false;
    for step in &p.steps {
        match step {
            Step::Number(name) => {
                segs.push(".indexed".into());
                item = name.clone();
                numbered = true;
            }
            Step::Keep { name, cond } => {
                let c = emit_expr(cond, known, Some(name), numbered);
                segs.push(format!(".filter({name} => {c})"));
                item = name.clone();
            }
            Step::Count { name, .. } => {
                segs.push(format!(".reduce(Map.empty, (seen, {name}) => seen.set({name}, (seen.get({name}) or else 0) + 1))"));
            }
            Step::Order { expr, highest } => {
                let key = emit_expr(expr, known, Some(&item), numbered);
                let key = if *highest { neg_expr(&key) } else { key };
                segs.push(format!(".sortedBy({item} => {key})"));
            }
            Step::Write { name, expr } => {
                let body = if let Some(s) = interp(expr, known, Some(name), false) {
                    format!("\"{s}\"")
                } else {
                    emit_expr(expr, known, Some(name), false)
                };
                segs.push(format!(".map({name} => {body})"));
                item = name.clone();
                numbered = false;
            }
            Step::Try { verb, args } => {
                let args: Vec<String> = args.iter().map(|(n, e)| format!("{n}: {}", emit_expr(e, known, Some(&item), numbered))).collect();
                segs.push(format!(".tryMap({item} => {verb}({}))", args.join(", ")));
            }
            Step::Call(_) => {}
        }
    }
    let chain = if segs.len() <= 2 {
        segs.concat()
    } else {
        let mut s = segs[0].clone();
        for seg in &segs[1..] {
            s.push_str("\n    ");
            s.push_str(seg);
        }
        s
    };
    let name = p.result.clone().unwrap_or_else(|| "result".into());
    format!("let {name} be {chain}")
}

fn neg_expr(key: &str) -> String {
    if key.chars().all(|c| c.is_ascii_alphanumeric() || c == '.') {
        format!("-{key}")
    } else {
        format!("-({key})")
    }
}

fn interp(e: &Expr, known: &HashMap<String, Known>, item: Option<&str>, numbered: bool) -> Option<String> {
    match e {
        Expr::Followed(xs) => {
            let mut s = String::new();
            for x in xs {
                s.push_str(&interp_part(x, known, item, numbered)?);
            }
            Some(s)
        }
        other => interp_part(other, known, item, numbered),
    }
}

fn interp_part(e: &Expr, known: &HashMap<String, Known>, item: Option<&str>, numbered: bool) -> Option<String> {
    match e {
        Expr::Str(s) => Some(escape_interp(s)),
        Expr::NewLine => Some("\\n".into()),
        Expr::CountOf(inner) => {
            let base = emit_expr(inner, known, item, numbered);
            Some(format!("{{{base}.count}}"))
        }
        Expr::Shown(inner, n) => {
            let base = emit_expr(inner, known, item, numbered);
            Some(format!("{{{base}.fixed({n})}}"))
        }
        Expr::Name(w) => {
            let rendered = emit_name(w, known, item, numbered);
            if rendered.contains(' ') {
                None
            } else {
                Some(format!("{{{rendered}}}"))
            }
        }
        Expr::Field(obj, field) => {
            let base = emit_expr(obj, known, item, numbered);
            Some(format!("{{{base}.{field}}}"))
        }
        _ => None,
    }
}

fn emit_expr(e: &Expr, known: &HashMap<String, Known>, item: Option<&str>, numbered: bool) -> String {
    match e {
        Expr::Str(s) => quote(s),
        Expr::Int(n) => n.clone(),
        Expr::Float(n) => n.clone(),
        Expr::Yes => "true".into(),
        Expr::No => "false".into(),
        Expr::Nothing => "nothing".into(),
        Expr::NewLine => quote("\n"),
        Expr::EmptyTable => "Map.empty".into(),
        Expr::Name(w) => emit_name(w, known, item, numbered),
        Expr::Field(obj, field) => format!("{}.{field}", emit_expr(obj, known, item, numbered)),
        Expr::Call(verb, args) => {
            let args: Vec<String> = args.iter().map(|a| emit_expr(a, known, item, numbered)).collect();
            format!("{verb}({})", args.join(", "))
        }
        Expr::TryCall(verb, arg) => format!("try {verb}({})", emit_expr(arg, known, item, numbered)),
        Expr::Bin(op, l, r) => format!("{} {op} {}", emit_expr(l, known, item, numbered), emit_expr(r, known, item, numbered)),
        Expr::Cmp(op, l, r) => format!("{} {op} {}", emit_expr(l, known, item, numbered), emit_expr(r, known, item, numbered)),
        Expr::And(l, r) => format!("{} and {}", emit_expr(l, known, item, numbered), emit_expr(r, known, item, numbered)),
        Expr::Or(l, r) => format!("{} or {}", emit_expr(l, known, item, numbered), emit_expr(r, known, item, numbered)),
        Expr::Not(x) => format!("not {}", emit_expr(x, known, item, numbered)),
        Expr::Neg(x) => {
            let inner = emit_expr(x, known, item, numbered);
            if inner.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '(' || c == ')' || c == '_') || inner.starts_with("try ") {
                format!("-{inner}")
            } else {
                format!("-({inner})")
            }
        }
        Expr::OrElse(l, r) => format!("({} or else {})", emit_expr(l, known, item, numbered), emit_expr(r, known, item, numbered)),
        Expr::Followed(xs) => {
            if let Some(s) = interp(e, known, item, numbered) {
                format!("\"{s}\"")
            } else {
                xs.iter().map(|x| emit_expr(x, known, item, numbered)).reduce(|a, b| format!("{a} + {b}")).unwrap_or_else(|| "\"\"".into())
            }
        }
        Expr::When { yes, cond, no } => format!(
            "if {} then {} else {}",
            emit_expr(cond, known, item, numbered),
            emit_expr(yes, known, item, numbered),
            emit_expr(no, known, item, numbered)
        ),
        Expr::List(xs) => {
            let xs: Vec<String> = xs.iter().map(|x| emit_expr(x, known, item, numbered)).collect();
            format!("[{}]", xs.join(", "))
        }
        Expr::Construct { name, fields } => emit_construct(name, fields, known, item, numbered),
        Expr::With { obj, fields } => {
            let fs: Vec<String> = fields.iter().map(|(n, v)| format!("{n}: {}", emit_expr(v, known, item, numbered))).collect();
            format!("{} with ({})", emit_expr(obj, known, item, numbered), fs.join(", "))
        }
        Expr::Words(x) => format!("{}.words", emit_expr(x, known, item, numbered)),
        Expr::Lines(x) => format!("{}.lines", emit_expr(x, known, item, numbered)),
        Expr::Entries(x) => format!("{}.entries", emit_expr(x, known, item, numbered)),
        Expr::CountOf(x) => format!("{}.count", emit_expr(x, known, item, numbered)),
        Expr::Last(x) => format!("{}.last", emit_expr(x, known, item, numbered)),
        Expr::Trimmed(x) => format!("{}.trimmed", emit_expr(x, known, item, numbered)),
        Expr::Item { index, of } => format!("{}[{}]", emit_expr(of, known, item, numbered), emit_expr(index, known, item, numbered)),
        Expr::ParseInt(x) => format!("Int.parse({})", emit_expr(x, known, item, numbered)),
        Expr::Split(a, b) => format!("{}.split({})", emit_expr(a, known, item, numbered), emit_expr(b, known, item, numbered)),
        Expr::Joined(a, b) => format!("{}.join({})", emit_expr(a, known, item, numbered), emit_expr(b, known, item, numbered)),
        Expr::Shown(a, n) => format!("{}.fixed({n})", emit_expr(a, known, item, numbered)),
        Expr::Starts(a, b) => format!("{}.startsWith({})", emit_expr(a, known, item, numbered), emit_expr(b, known, item, numbered)),
        Expr::IsEmpty(a, true) => format!("{}.isEmpty", emit_expr(a, known, item, numbered)),
        Expr::IsEmpty(a, false) => format!("not {}.isEmpty", emit_expr(a, known, item, numbered)),
        Expr::Scan { list, start, verb } => {
            format!("{}.scan({}, {verb})", emit_expr(list, known, item, numbered), emit_expr(start, known, item, numbered))
        }
        Expr::Ordered(list, key) => {
            let field = match key.as_ref() {
                Expr::Name(w) if w.len() == 1 => w[0].clone(),
                _ => "it".into(),
            };
            format!("{}.sortedBy(it => it.{field})", emit_expr(list, known, item, numbered))
        }
    }
}

fn emit_name(words: &[String], known: &HashMap<String, Known>, item: Option<&str>, numbered: bool) -> String {
    if words.len() == 1 {
        let w = &words[0];
        if let Some(item) = item {
            if w == "index" && numbered {
                return format!("{item}.index");
            }
            if (w == "key" || w == "value") && w != item {
                return format!("{item}.{w}");
            }
            if w == item && numbered {
                return format!("{item}.value");
            }
        }
        return w.clone();
    }
    let key = words.join(" ");
    if let Some(k) = known.get(&key) {
        if k.kind == NKind::Case && k.fields.is_empty() {
            return format!("{}.{}", k.parent, camel(words));
        }
    }
    camel(words)
}

fn emit_construct(name: &[String], fields: &[(String, Expr)], known: &HashMap<String, Known>, item: Option<&str>, numbered: bool) -> String {
    let key = name.join(" ");
    let args: Vec<String> = fields.iter().map(|(n, e)| format!("{n}: {}", emit_expr(e, known, item, numbered))).collect();
    let arg_s = args.join(", ");
    let cname = camel(name);
    if let Some(k) = known.get(&key) {
        if k.kind == NKind::Case {
            if fields.is_empty() {
                return format!("{}.{}", k.parent, cname);
            }
            return format!("{}.{}({})", k.parent, cname, arg_s);
        }
        return format!("{}({})", k.parent, arg_s);
    }
    if fields.is_empty() {
        pascal(name)
    } else {
        format!("{}({})", pascal(name), arg_s)
    }
}

fn hilite_lines(lines: &[Line]) -> Vec<HiLite> {
    let mut out = Vec::new();
    for line in lines {
        for tok in &line.toks {
            if tok.text.starts_with("--") || matches!(tok.kind, Kind::Dot | Kind::Colon | Kind::Comma) {
                continue;
            }
            let class = tok.paint.class();
            let role = tok.paint.role();
            if tok.kind == Kind::Str {
                out.push(HiLite { line: tok.line, col: tok.col, text: format!("\"{}\"", tok.text), class, role });
                continue;
            }
            if tok.text.contains(' ') {
                let mut col = tok.col;
                for w in tok.text.split(' ') {
                    if w.is_empty() {
                        col += 1;
                        continue;
                    }
                    out.push(HiLite { line: tok.line, col, text: w.to_string(), class, role });
                    col += w.len() + 1;
                }
            } else {
                out.push(HiLite { line: tok.line, col: tok.col, text: tok.text.clone(), class, role });
            }
        }
    }
    out
}

pub fn is_controlled(src: &str) -> bool {
    for line in src.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with("--") {
            continue;
        }
        let word = t.split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or("");
        return word.chars().next().is_some_and(|c| c.is_ascii_uppercase());
    }
    false
}

pub fn canonicalize(src: &str) -> String {
    let mut out = Vec::new();
    let mut blank = false;
    for line in src.lines() {
        let line = line.trim_end();
        if line.is_empty() {
            if !blank && !out.is_empty() {
                out.push(String::new());
                blank = true;
            }
        } else {
            blank = false;
            out.push(line.to_string());
        }
    }
    while out.last().is_some_and(|l| l.is_empty()) {
        out.pop();
    }
    let mut s = out.join("\n");
    s.push('\n');
    s
}

pub fn lower_source(src: &str) -> Result<String, ParseError> {
    let lines = lex_lines(src)?;
    let mut p = new_p(lines);
    p.parse_top()?;
    Ok(emit(&p.items, &p.known))
}

pub fn highlights(src: &str) -> Vec<HiLite> {
    let Ok(lines) = lex_lines(src) else { return vec![] };
    let mut p = new_p(lines);
    let _ = p.parse_top();
    hilite_lines(&p.lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body_json(src: &str) -> serde_json::Value {
        let tree = crate::parse(src).unwrap_or_else(|e| panic!("{e:?}\n{src}"));
        let v = tree.to_json();
        v["items"].as_array().unwrap().iter().find(|i| i["k"] == "fn").unwrap()["body"].clone()
    }

    #[test]
    fn hello_matches_legacy_tree() {
        let ce = "-- the smallest program\nSay \"hello, world\".\n";
        let legacy = "-- the smallest program\nto main\n  print(\"hello, world\")\n";
        let low = lower_source(ce).unwrap();
        assert_eq!(body_json(ce), body_json(legacy), "{low}");
    }

    #[test]
    fn words_body_matches_legacy_tree() {
        let ce = concat!(
            "-- count the words. the table is built by the pipeline, not by a changing total.\n",
            "Remember the source as \"the cat and the hat and the bat\".\n",
            "From the words of the source:\n",
            "  Count each word into a table called counts.\n",
            "From the entries of the counts:\n",
            "  Keep each entry where the value is more than 1.\n",
            "  Order by the value, highest first.\n",
            "  Write each entry as the key, followed by \" x\", followed by the value.\n",
            "  Call the result repeated.\n",
            "Say the count of the counts, followed by \" distinct words\".\n",
            "Say the repeated joined with \", \".\n",
        );
        let legacy = concat!(
            "-- count words with a pipeline: no loops that accumulate, no mutation\n",
            "to main\n",
            "  let source be \"the cat and the hat and the bat\"\n",
            "  let counts be source.words.reduce(Map.empty, (seen, word) => seen.set(word, (seen.get(word) or else 0) + 1))\n",
            "  let repeated be counts.entries\n",
            "    .filter(entry => entry.value > 1)\n",
            "    .sortedBy(entry => -entry.value)\n",
            "    .map(entry => \"{entry.key} x{entry.value}\")\n",
            "  print(\"{counts.count} distinct words\")\n",
            "  print(repeated.join(\", \"))\n",
        );
        let low = lower_source(ce).unwrap();
        assert_eq!(body_json(ce), body_json(legacy), "{low}");
    }

    #[test]
    fn set_hint_when_undefined() {
        let err = lower_source("Set count to 0.\n").unwrap_err();
        assert_eq!(err.msg, "Did you mean: \"Start with count at 0.\"?");
        assert_eq!(err.code, "JB1001");
    }

    #[test]
    fn set_hint_when_defined() {
        let src = "Counter screen.\nStart with count at 0.\nShow a \"+\" button. When clicked, Set count to 0.\n";
        let err = lower_source(src).unwrap_err();
        assert_eq!(err.msg, "Did you mean: \"Change count to 0.\"?");
    }

    #[test]
    fn missing_with_is_distance_one() {
        let err = lower_source("Start count at 0.\n").unwrap_err();
        assert_eq!(err.msg, "Did you mean: \"Start with count at 0.\"?");
    }

    #[test]
    fn name_distance_cap_is_one() {
        let defined = ["count".to_string()];
        assert_eq!(closest_name("coun", &defined), Some("count".into()));
        assert_eq!(closest_name("counter", &defined), None);
    }

    #[test]
    fn button_line_highlights() {
        let src = concat!(
            "Counter screen.\n",
            "Start with count at 0.\n",
            "Show the count as the title.\n",
            "Show a \"+\" button. When clicked, add 1 to count.\n",
            "Show a \"-\" button. When clicked, subtract 1 from count.\n",
        );
        lower_source(src).unwrap_or_else(|e| panic!("{e:?}"));
        let hs = highlights(src);
        let plus_line = hs.iter().find(|h| h.text == "\"+\"").map(|h| h.line).unwrap();
        let line: Vec<_> = hs.iter().filter(|h| h.line == plus_line).collect();
        let got: Vec<(&str, &str, Option<&str>)> = line.iter().map(|h| (h.text.as_str(), h.class, h.role)).collect();
        assert_eq!(
            got,
            vec![
                ("Show", "stem", None),
                ("a", "stem", None),
                ("\"+\"", "value", Some("literal")),
                ("button", "stem", None),
                ("When", "action", None),
                ("clicked", "action", None),
                ("add", "action", None),
                ("1", "value", Some("literal")),
                ("to", "stem", None),
                ("count", "value", Some("name")),
            ]
        );
    }

    #[test]
    fn please_is_unrecognized() {
        let src = "Counter screen.\nShow a \"+\" button please.\n";
        let err = lower_source(src).unwrap_err();
        assert!(err.msg.contains("Show a \"+\" button."), "{err:?}");
        let hs = highlights(src);
        let please = hs.iter().find(|h| h.text == "please").unwrap();
        assert_eq!(please.class, "unrecognized");
    }

    fn must_err(src: &str) -> crate::ParseError {
        match crate::parse(src) {
            Err(e) => e,
            Ok(_) => panic!("expected an error for {src}"),
        }
    }

    #[test]
    fn secret_say_is_jb2021() {
        assert_eq!(must_err("Say the release key.\n").code, "JB2021");
    }

    #[test]
    fn hardcoded_secret_is_jb4101() {
        assert_eq!(must_err("Say \"sk-live-4eC39HqLyjWDarjtT1zdp7dc\".\n").code, "JB4101");
    }

    #[test]
    fn ordinary_quotes_are_not_secrets() {
        for s in ["hello, world", "the cat and the hat and the bat", "width = 80", "6869", "release", " x", " distinct words"] {
            assert!(!secret_literal(s), "{s}");
        }
    }

    #[test]
    fn examples_02_through_05_lower() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        for name in ["02-config", "03-shapes", "04-eval", "05-counter"] {
            let src = std::fs::read_to_string(root.join(format!("examples/{name}/main.jb"))).unwrap();
            let low = lower_source(&src).unwrap_or_else(|e| panic!("{name} lower: {e:?}"));
            crate::parse(&src).unwrap_or_else(|_| panic!("{name} parse failed\n{low}"));
            assert!(crate::check::core_check(&src, name).unwrap().is_empty(), "{name} effect\n{low}");
            let rules = crate::check::load_rules(&root.join("june.junebug-profile"));
            let ds = crate::check::check(&src, &rules, name).unwrap();
            assert!(ds.iter().all(|d| d["severity"] != "must"), "{name} profile {ds:?}\n{low}");
            assert!(crate::shadow::check(&src, name).unwrap().is_empty(), "{name} shadow\n{low}");
        }
    }

    fn diag(src: &str) -> (&'static str, usize, usize) {
        let err = lower_source(src).unwrap_err();
        let code = match err.code.as_str() {
            "JB1001" => "JB1001",
            "JB2003" => "JB2003",
            "JB2004" => "JB2004",
            "JB2005" => "JB2005",
            other => panic!("{other} {err:?}"),
        };
        (code, err.line, err.col)
    }

    fn checks(src: &str) {
        let low = lower_source(src).unwrap_or_else(|e| panic!("{e:?}"));
        assert!(crate::check::core_check(src, "t.jb").unwrap().is_empty(), "{low}");
    }

    #[test]
    fn to_without_answer_with_takes_the_answer_type() {
        checks("To five:\n  Answer 5.\n");
    }

    #[test]
    fn to_given_without_answer_with_takes_the_answer_type() {
        checks("To double, given n as a whole number:\n  Answer n plus n.\n");
    }

    #[test]
    fn to_answer_with_without_given_is_not_a_pattern() {
        assert_eq!(diag("To five, answer with a whole number:\n  Answer 5.\n"), ("JB1001", 1, 10));
    }

    #[test]
    fn to_without_an_answer_is_jb2004() {
        let err = lower_source("To five:\n  Say 1.\n").unwrap_err();
        assert_eq!((err.code.as_str(), err.line, err.col), ("JB2004", 1, 1));
        assert_eq!(err.msg, "To five has no Answer. Add `answer with <type>`.");
    }

    #[test]
    fn say_non_text_prints_its_description() {
        for src in ["Say 3.\n", "Remember n as 3.\nSay n plus 1.\n", "Say yes.\n", "Say \"hello, world\".\n"] {
            checks(src);
        }
    }

    #[test]
    fn screen_rejects_a_type_or_function_beside_it() {
        assert_eq!(diag("A point has x as a whole number.\nCounter screen.\nStart with count at 0.\n"), ("JB1001", 2, 1));
        assert_eq!(diag("To five:\n  Answer 5.\nCounter screen.\nStart with count at 0.\n"), ("JB1001", 3, 1));
        assert_eq!(diag("Counter screen.\nStart with count at 0.\nTo five:\n  Answer 5.\n"), ("JB1001", 3, 1));
    }

    #[test]
    fn a_second_screen_is_jb1001() {
        assert_eq!(diag("One screen.\nTwo screen.\n"), ("JB1001", 2, 1));
    }

    #[test]
    fn title_expression_is_checked() {
        assert_eq!(diag("Counter screen.\nShow the nonsense as the title.\n"), ("JB2005", 2, 1));
        assert_eq!(diag("Counter screen.\nStart with count at 0.\nShow yes plus 1 as the title.\n"), ("JB2003", 3, 1));
        assert_eq!(diag("Counter screen.\nShow an empty table as the title.\n"), ("JB2004", 2, 1));
        checks("Counter screen.\nStart with count at 0.\nShow the count as the title.\n");
        checks("Counter screen.\nStart with count at 0.\nShow the count is more than 3 as the title.\n");
        checks("Counter screen.\nShow the words of \"hi\" as the title.\n");
    }

    #[test]
    fn title_near_miss_names_the_field() {
        let err = lower_source("Counter screen.\nStart with count at 0.\nShow the coun as the title.\n").unwrap_err();
        assert_eq!((err.code.as_str(), err.line, err.col), ("JB2005", 3, 1));
        assert_eq!(err.msg, "unknown name coun; did you mean count?");
    }

    #[test]
    fn mutation_outside_a_click_is_jb1001() {
        for src in ["Add 1 to count.\n", "Subtract 1 from count.\n", "Change count to 0.\n"] {
            assert_eq!(diag(src), ("JB1001", 1, 1), "{src}");
        }
        checks("Counter screen.\nStart with count at 0.\nShow a \"+\" button. When clicked, add 1 to count.\n");
        assert_eq!(diag("For each x in xs, add x to total.\n"), ("JB1001", 1, 19));
    }

    #[test]
    fn prose_state_lowers() {
        let src = include_str!("../../ir/tests/fixtures/prose-state.jb");
        let low = lower_source(src).unwrap_or_else(|e| panic!("{e:?}"));
        let want = "\
type Tally has
  count: Int
type Tap is one of
  stay
  addOne
to init gives Tally
  Tally(count: 0)
to update(state: Tally, action: Tap) gives Tally
  match action
    stay => state
    addOne => state with (count: state.count + 1)
";
        assert_eq!(low, want);
        assert!(!low.contains("to main"));
        crate::parse(src).unwrap_or_else(|e| panic!("{e:?}\n{low}"));
        assert!(crate::check::core_check(src, "prose-state.jb").unwrap().is_empty(), "{low}");
    }

    #[test]
    fn comparison_answer_is_bool() {
        checks("To big, given n as a whole number:\n  Answer n is more than 10.\n");
    }

    #[test]
    fn answers_must_agree() {
        let err = lower_source("To mixed:\n  Answer \"big\".\n  Answer 1.\n").unwrap_err();
        assert_eq!((err.code.as_str(), err.line, err.col), ("JB2004", 1, 1));
        assert_eq!(err.msg, "To mixed answers with Text and Int. Add `answer with <type>`.");
    }

    #[test]
    fn stop_is_not_an_answer() {
        checks("To keep, given n as a whole number:\n  Answer n.\n  Stop, because \"done\".\n");
    }

    #[test]
    fn if_without_otherwise_is_accepted_while_jb2014_is_planned() {
        checks("To size, given n as a whole number:\n  If n is more than 3, answer \"big\".\n  Otherwise, answer \"small\".\n");
        checks("To size, given n as a whole number:\n  If n is more than 3, answer \"big\".\n");
        assert_eq!(diag("To size, given n as a whole number:\n  If n is more than 3, answer \"big\".\n  Otherwise, answer 1.\n"), ("JB2004", 1, 1));
    }

    #[test]
    fn a_call_and_a_recursive_call_take_the_answer_type() {
        checks("To double, given n as a whole number:\n  Answer n plus n.\nTo quad, given n as a whole number:\n  Answer double of n.\n");
        checks("To fact, given n as a whole number:\n  If n is less than 1, answer 1.\n  Answer n times fact of n minus 1.\n");
        let err = lower_source("To loop, given n as a whole number:\n  Answer loop of n.\n").unwrap_err();
        assert_eq!((err.code.as_str(), err.line, err.col), ("JB2004", 1, 1));
        assert_eq!(err.msg, "To loop calls itself before its type is known. Add `answer with <type>`.");
    }

    #[test]
    fn a_method_without_answer_with_takes_the_answer_type() {
        checks("A counter has count as a whole number.\nTo read it:\n  Answer 1.\n");
    }

    #[test]
    fn a_field_answer_uses_the_field_type() {
        checks("A counter has step as a whole number.\nTo read, given counter as a counter:\n  Answer the step of the counter.\n");
    }

    #[test]
    fn bool_forms_and_a_list_determine_a_type() {
        checks("To both, given p as yes or no and q as yes or no:\n  Answer p and q.\n");
        checks("To blank, given s as text:\n  Answer s is empty.\n");
        checks("To nums:\n  Answer the list of 1 and 2.\n");
    }

    #[test]
    fn add_inside_if_points_at_add() {
        let err = lower_source("If yes, add 1 to count.\n").unwrap_err();
        assert_eq!((err.code.as_str(), err.line, err.col), ("JB1001", 1, 9));
    }

    #[test]
    fn mutual_recursion_is_jb2004_until_one_side_is_known() {
        let err = lower_source("To first, given n as a whole number:\n  Answer second of n.\nTo second, given n as a whole number:\n  Answer first of n.\n").unwrap_err();
        assert_eq!((err.code.as_str(), err.line, err.col), ("JB2004", 1, 1));
        assert_eq!(err.msg, "To first: unknown function second. Add `answer with <type>`.");
        checks("To first, given n as a whole number, answer with a whole number:\n  Answer second of n.\nTo second, given n as a whole number:\n  Answer first of n.\n");
    }

    #[test]
    fn a_look_arm_binds_the_case_field() {
        checks("An expression is one of these.\nIt can be a number, with the value as a whole number.\nTo plain, given expression as an expression:\n  Look at the expression.\n  When it is a number, answer the value.\n");
        checks("To take, given reading as a whole number or nothing:\n  Look at reading.\n  When it works, answer it.\n  When it is nothing, answer 0.\n");
    }

    #[test]
    fn a_from_result_is_in_scope() {
        checks("To counted, given source as text:\n  From the words of the source:\n    Call the result parts.\n  Answer the count of the parts.\n");
    }

    #[test]
    fn an_its_field_is_in_scope() {
        checks("A circle has a radius as a decimal.\nIts area is the radius times the radius.\nTo measure, given circle as a circle:\n  Answer the area of the circle.\n");
    }

    #[test]
    fn an_or_compared_with_nothing_is_bool() {
        checks("To missing, given reading as a whole number or nothing:\n  Answer reading is nothing.\n");
    }

    #[test]
    fn nothing_on_the_left_compared_with_nothing_is_bool() {
        checks("To missing, given reading as nothing or a whole number:\n  Answer reading is nothing.\n");
    }

    #[test]
    fn a_self_call_written_with_applied_to_takes_the_answer_type() {
        checks("To fact, given n as a whole number:\n  If n is less than 1, answer 1.\n  Answer n times the result of fact applied to n minus 1.\n");
    }

    #[test]
    fn int_min_and_range() {
        let err = must_err("to main\n  print(-9223372036854775808)\n");
        assert_eq!(err.code, "JB0004");
        assert!(err.msg.contains("Int.min"), "{}", err.msg);
        assert_eq!(err.edit.as_ref().map(|e| e.text.as_str()), Some("Int.min"));
        let err = must_err("to main\n  print(9223372036854775808)\n");
        assert_eq!(err.code, "JB0004");
        assert!(err.edit.is_none());
        assert!(crate::parse("to main\n  print(-9223372036854775807)\n").is_ok());
    }
}
