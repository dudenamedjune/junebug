// Inference and SSA lowering. Included from `lower.rs`.

#[derive(Clone)]
struct VEnv {
    bindings: Vec<(String, Value, Ty)>,
}

impl VEnv {
    fn new() -> Self {
        VEnv { bindings: vec![] }
    }
    fn get(&self, name: &str) -> Option<(Value, Ty)> {
        self.bindings
            .iter()
            .rev()
            .find(|(n, _, _)| n == name)
            .map(|(_, v, t)| (*v, t.clone()))
    }
    fn insert(&mut self, name: impl Into<String>, value: Value, ty: Ty) {
        self.bindings.push((name.into(), value, ty));
    }
}

struct BBlock {
    params: Vec<Value>,
    insts: Vec<Inst>,
    term: Option<Term>,
}

struct Builder {
    file: String,
    params: Vec<(String, Ty)>,
    ret: Ty,
    value_tys: Vec<Ty>,
    blocks: Vec<BBlock>,
    cur: usize,
    line: u32,
    col: u32,
}

impl Builder {
    fn new(file: &str, params: Vec<(String, Ty)>, ret: Ty) -> Self {
        let value_tys = params.iter().map(|(_, t)| t.clone()).collect();
        Builder {
            file: file.to_string(),
            params,
            ret,
            value_tys,
            blocks: vec![BBlock {
                params: vec![],
                insts: vec![],
                term: None,
            }],
            cur: 0,
            line: 1,
            col: 1,
        }
    }

    fn span_here(&self) -> Span {
        let mut span = Span::new(&self.file, self.line);
        span.col = self.col;
        span
    }

    fn alloc(&mut self, ty: Ty) -> Value {
        let v = Value(self.value_tys.len() as u32);
        self.value_tys.push(ty);
        v
    }

    fn add_block(&mut self, tys: &[Ty]) -> (BlockId, Vec<Value>) {
        let params: Vec<Value> = tys.iter().cloned().map(|t| self.alloc(t)).collect();
        let id = BlockId(self.blocks.len() as u32);
        self.blocks.push(BBlock {
            params: params.clone(),
            insts: vec![],
            term: None,
        });
        (id, params)
    }

    fn switch(&mut self, id: BlockId) {
        self.cur = id.0 as usize;
    }

    fn emit(&mut self, op: Op, args: Vec<Value>, ty: Ty) -> Value {
        let dst = self.alloc(ty);
        let mut span = Span::new(&self.file, self.line);
        span.col = self.col;
        self.col = 1;
        self.blocks[self.cur].insts.push(Inst {
            dst,
            op,
            args,
            span,
        });
        dst
    }

    fn term(&mut self, term: Term) {
        self.blocks[self.cur].term = Some(term);
    }

    fn sealed(&self) -> bool {
        self.blocks[self.cur].term.is_some()
    }

    fn finish(self, name: String, type_params: Vec<String>, span: Span) -> Result<Func, String> {
        let mut blocks = Vec::new();
        for (i, b) in self.blocks.into_iter().enumerate() {
            let Some(term) = b.term else {
                return Err(format!("{name} block b{i} has no terminator"));
            };
            blocks.push(Block {
                params: b.params,
                insts: b.insts,
                term,
            });
        }
        Ok(Func {
            name,
            type_params,
            params: self.params,
            ret: self.ret,
            value_tys: self.value_tys,
            blocks,
            span,
        })
    }
}

enum Flow {
    Value(Value, Ty),
    Diverge,
}

#[derive(Clone)]
struct Narrow {
    name: String,
    /// True when the true branch binds the inner `T` (`is not nothing`).
    not_nothing: bool,
}

impl Cx {
    fn types_text(&self) -> String {
        let mut text = self.dump.join("\n");
        if !text.ends_with('\n') {
            text.push('\n');
        }
        text
    }

    fn infer(&mut self) -> Result<(), FrontError> {
        let items = self.root.list("items");
        self.collect(&items)?;
        let derived: Vec<usize> = self
            .fns
            .iter()
            .enumerate()
            .filter(|(_, f)| f.derived.is_some())
            .map(|(i, _)| i)
            .collect();
        for i in derived {
            self.infer_fn(i)?;
        }
        let rest: Vec<usize> = self
            .fns
            .iter()
            .enumerate()
            .filter(|(_, f)| f.derived.is_none())
            .map(|(i, _)| i)
            .collect();
        for i in rest {
            self.infer_fn(i)?;
        }
        self.check_protocols()?;
        self.write_dump()?;
        Ok(())
    }

    fn collect(&mut self, items: &[Node]) -> Result<(), FrontError> {
        self.forward_types = true;
        for item in items {
            if matches!(item.k().as_str(), "blank" | "comment" | "use" | "test") {
                continue;
            }
            let line = self.line_of(item, 1);
            match item.k().as_str() {
                "protocol" => self.collect_protocol(item, line)?,
                "struct" | "enum" => self.collect_type(item, line)?,
                "fn" => self.collect_fn(item, None, line)?,
                "let" => self.collect_let(item, line)?,
                other => {
                    return Err(self.err(
                        "JB1001",
                        format!("unsupported declaration {other}"),
                        line,
                    ))
                }
            }
        }
        self.forward_types = false;
        self.check_nominals()?;
        self.materialize_protocols()?;
        Ok(())
    }

    fn collect_type(&mut self, n: &Node, line: u32) -> Result<(), FrontError> {
        let name = n.str("name").unwrap_or_default();
        if self.noms.contains_key(&name) {
            if name == "Entry" && !self.user_entry {
                self.user_entry = true;
                self.noms.remove("Entry");
            } else {
                return Err(self.err("JB2003", format!("{name} is already declared"), line));
            }
        }
        let params = n.strs("vars");
        let mut fn_vars = Vec::new();
        let is_enum = n.k() == "enum";
        let mut fields = Vec::new();
        let mut cases = Vec::new();
        let mut derived = Vec::new();
        let mut methods = Vec::new();
        let members = if is_enum {
            n.list("cases")
        } else {
            n.list("members")
        };
        for m in members {
            if matches!(m.k().as_str(), "blank" | "comment") {
                continue;
            }
            let ml = self.line_of(&m, line);
            match m.k().as_str() {
                "field" => {
                    let ty =
                        self.ty_of(&m.node("type").unwrap(), &params, &mut fn_vars, false, ml)?;
                    self.reject_key_type(&ty, ml)?;
                    fields.push((m.str("name").unwrap_or_default(), ty));
                }
                "case" => {
                    let mut cfields = Vec::new();
                    for p in m.list("params") {
                        let ty =
                            self.ty_of(&p.node("type").unwrap(), &params, &mut fn_vars, false, ml)?;
                        cfields.push((p.str("name").unwrap_or_default(), ty));
                    }
                    cases.push(ty::EnumCase {
                        name: m.str("name").unwrap_or_default(),
                        fields: cfields,
                    });
                }
                "let" => {
                    derived.push(Derived {
                        name: m.str("name").unwrap_or_default(),
                        ty: self.store.fresh(),
                        expr: m.node("value").unwrap(),
                        line: ml,
                    });
                }
                "fn" => {
                    let mut tparams = Vec::new();
                    let mut mparams = Vec::new();
                    for p in m.list("params") {
                        let ty =
                            self.ty_of(&p.node("type").unwrap(), &params, &mut tparams, true, ml)?;
                        mparams.push((p.str("name").unwrap_or_default(), ty));
                    }
                    let ret = if let Some(g) = m.node("gives") {
                        self.ty_of(&g, &params, &mut tparams, true, ml)?
                    } else {
                        Ty::Nothing
                    };
                    methods.push(Method {
                        name: m.str("name").unwrap_or_default(),
                        params: mparams,
                        ret,
                        type_params: tparams,
                        body: m.list("body"),
                        line: ml,
                    });
                }
                other => return Err(self.err("JB1001", format!("unsupported member {other}"), ml)),
            }
        }
        let body = if is_enum {
            TypeBody::Enum { cases }
        } else {
            TypeBody::Record { fields }
        };
        let conforms = n.strs("conforms");
        self.type_order.push(name.clone());
        self.noms.insert(
            name.clone(),
            Nom {
                def: TypeDef {
                    name: name.clone(),
                    params,
                    body,
                },
                derived,
                methods,
                conforms,
            },
        );
        self.push_type_fns(&name)?;
        Ok(())
    }

    fn push_type_fns(&mut self, name: &str) -> Result<(), FrontError> {
        let (derived, methods, self_ty) = {
            let nom = self.noms.get(name).unwrap();
            let self_ty = apply_nom(
                &nom.def,
                &nom.def
                    .params
                    .iter()
                    .map(|p| Ty::param(p.clone()))
                    .collect::<Vec<_>>(),
            );
            (nom.derived.clone(), nom.methods.clone(), self_ty)
        };
        for d in &derived {
            self.fns.push(FnItem {
                name: format!("{name}.{}", d.name),
                type_params: self.noms.get(name).unwrap().def.params.clone(),
                params: vec![("self".into(), self_ty.clone())],
                ret: d.ty.clone(),
                body: vec![],
                derived: Some(d.expr.clone()),
                owner: Some(name.to_string()),
                locals: vec![],
                line: d.line,
                is_let: false,
            });
        }
        for m in &methods {
            if m.body.is_empty() {
                continue;
            }
            let mut params = vec![("self".into(), self_ty.clone())];
            params.extend(m.params.clone());
            let mut tparams = self.noms.get(name).unwrap().def.params.clone();
            for p in &m.type_params {
                if !tparams.contains(p) {
                    tparams.push(p.clone());
                }
            }
            self.fns.push(FnItem {
                name: format!("{name}.{}", m.name),
                type_params: tparams,
                params,
                ret: m.ret.clone(),
                body: m.body.clone(),
                derived: None,
                owner: Some(name.to_string()),
                locals: vec![],
                line: m.line,
                is_let: false,
            });
        }
        Ok(())
    }

    fn collect_fn(&mut self, n: &Node, owner: Option<String>, line: u32) -> Result<(), FrontError> {
        let name = n.str("name").unwrap_or_default();
        let mut tparams = Vec::new();
        let scope: Vec<String> = owner
            .as_ref()
            .and_then(|o| self.noms.get(o))
            .map(|n| n.def.params.clone())
            .unwrap_or_default();
        let mut params = Vec::new();
        for p in n.list("params") {
            let ty = self.ty_of(&p.node("type").unwrap(), &scope, &mut tparams, true, line)?;
            params.push((p.str("name").unwrap_or_default(), ty));
        }
        let ret = if let Some(g) = n.node("gives") {
            self.ty_of(&g, &scope, &mut tparams, true, line)?
        } else {
            Ty::Nothing
        };
        self.fns.push(FnItem {
            name,
            type_params: tparams,
            params,
            ret,
            body: n.list("body"),
            derived: None,
            owner,
            locals: vec![],
            line,
            is_let: false,
        });
        Ok(())
    }

    fn collect_let(&mut self, n: &Node, line: u32) -> Result<(), FrontError> {
        let name = n.str("name").unwrap_or_default();
        let ret = if let Some(t) = n.node("type") {
            self.ty_of(&t, &[], &mut Vec::new(), true, line)?
        } else {
            self.store.fresh()
        };
        let expr = n.node("value").unwrap();
        self.fns.push(FnItem {
            name: format!("let.{name}"),
            type_params: vec![],
            params: vec![],
            ret,
            body: vec![],
            derived: Some(expr),
            owner: None,
            locals: vec![],
            line,
            is_let: true,
        });
        Ok(())
    }

    fn ty_of(
        &mut self,
        n: &Node,
        params: &[String],
        fn_vars: &mut Vec<String>,
        in_fn: bool,
        line: u32,
    ) -> Result<Ty, FrontError> {
        match n.k().as_str() {
            "tname" => {
                let name = n.str("name").unwrap_or_default();
                let args: Result<Vec<Ty>, _> = n
                    .list("args")
                    .iter()
                    .map(|a| self.ty_of(a, params, fn_vars, in_fn, line))
                    .collect();
                let args = args?;
                match name.as_str() {
                    "Int" if args.is_empty() => Ok(Ty::Int),
                    "Float" if args.is_empty() => Ok(Ty::Float),
                    "Bool" if args.is_empty() => Ok(Ty::Bool),
                    "Text" if args.is_empty() => Ok(Ty::Text),
                    "Nothing" if args.is_empty() => Ok(Ty::Nothing),
                    "Never" if args.is_empty() => Ok(Ty::Never),
                    "List" if args.len() == 1 => Ok(Ty::list(args[0].clone())),
                    "Map" if args.len() == 2 => Ok(Ty::map(args[0].clone(), args[1].clone())),
                    "Set" if args.len() == 1 => Ok(Ty::set(args[0].clone())),
                    "Int" | "Float" | "Bool" | "Text" | "Nothing" | "Never" | "List" | "Map"
                    | "Set" => Err(self.err(
                        "JB2003",
                        format!("{name} has the wrong number of type arguments"),
                        line,
                    )),
                    _ => {
                        if params.iter().any(|p| p == &name) || fn_vars.iter().any(|p| p == &name) {
                            if !args.is_empty() {
                                return Err(self.err(
                                    "JB2003",
                                    format!("type variable {name} takes no arguments"),
                                    line,
                                ));
                            }
                            return Ok(Ty::param(name));
                        }
                        if in_fn
                            && args.is_empty()
                            && is_type_var(&name)
                            && !self.noms.contains_key(&name)
                        {
                            fn_vars.push(name.clone());
                            return Ok(Ty::param(name));
                        }
                        if !self.noms.contains_key(&name)
                            && !matches!(name.as_str(), "Int" | "Float")
                        {
                            if self.forward_types {
                                return Ok(Ty::named(name, args));
                            }
                            return Err(self.err("JB2005", format!("unknown type {name}"), line));
                        }
                        if name == "Indexed" {
                            self.used_indexed = true;
                        }
                        Ok(Ty::named(name, args))
                    }
                }
            }
            "tmaybe" => Ok(Ty::maybe(self.ty_of(
                &n.node("of").unwrap(),
                params,
                fn_vars,
                in_fn,
                line,
            )?)),
            "tresult" => Ok(Ty::result(
                self.ty_of(&n.node("ok").unwrap(), params, fn_vars, in_fn, line)?,
                self.ty_of(&n.node("err").unwrap(), params, fn_vars, in_fn, line)?,
            )),
            "tfn" => {
                let mut ps = Vec::new();
                for p in n.list("params") {
                    ps.push(self.ty_of(&p, params, fn_vars, in_fn, line)?);
                }
                let ret = self.ty_of(&n.node("gives").unwrap(), params, fn_vars, in_fn, line)?;
                Ok(Ty::func(ps, ret))
            }
            _ => Err(self.err("JB2003", "unsupported type", line)),
        }
    }

    fn reject_key_type(&mut self, ty: &Ty, line: u32) -> Result<(), FrontError> {
        let lookup = |name: &str| self.noms.get(name).map(|n| n.def.clone());
        // Map/Set appear as the type itself only when this type is used as a key container.
        // Field types are checked when they are Map/Set, via contains on their keys.
        if let Ty::Map(k, _) | Ty::Set(k) = ty {
            if ty::contains_float(k, &lookup) {
                return Err(self.err(
                    "JB2017",
                    "a Map or Set key cannot contain a Float, because NaN would break lookup",
                    line,
                ));
            }
            if ty::contains_fun(k, &lookup) {
                return Err(self.err(
                    "JB2003",
                    "a function type is not Equatable, so it cannot be a Map or Set key",
                    line,
                ));
            }
        }
        Ok(())
    }

    fn infer_fn(&mut self, index: usize) -> Result<(), FrontError> {
        self.cur_fn = index;
        let name = self.fns[index].name.clone();
        let ret = self.fns[index].ret.clone();
        let params = self.fns[index].params.clone();
        let owner = self.fns[index].owner.clone();
        let line = self.fns[index].line;
        let derived = self.fns[index].derived.clone();
        let body = self.fns[index].body.clone();
        self.current_fn = name;
        self.fn_ret = ret.clone();
        let mut env = Env::new();
        if let Some(owner) = &owner {
            let self_ty = params
                .first()
                .map(|(_, t)| t.clone())
                .unwrap_or(Ty::named(owner, vec![]));
            env.insert("self", self_ty.clone());
            self.bind_member_types(owner, &self_ty, &mut env)?;
        }
        for (pname, pty) in &params {
            if pname != "self" && env.shadow(pname) {
                return Err(self.err(
                    "JB2012",
                    format!("name {pname} is already bound in this function"),
                    line,
                ));
            }
            if pname != "self" {
                env.insert(pname, pty.clone());
            }
        }
        let body_ty = if let Some(expr) = derived {
            self.infer_expr(&expr, Some(&ret), &env, line)?
        } else {
            self.infer_stmts(&body, &mut env, &ret, line)?
        };
        self.finish_ret(&body_ty, &ret, line)?;
        let ret_now = self.fn_ret.clone();
        let frozen_ret = self.freeze(&ret_now, line)?;
        self.fns[index].ret = frozen_ret.clone();
        if self.fns[index].derived.is_some() {
            if let Some(owner) = &self.fns[index].owner {
                let fname = self.fns[index].name.clone();
                let short = fname.split('.').next_back().unwrap_or("").to_string();
                if let Some(nom) = self.noms.get_mut(owner) {
                    if let Some(d) = nom.derived.iter_mut().find(|d| d.name == short) {
                        d.ty = frozen_ret;
                    }
                }
            }
        }
        let locals = self.fns[index].locals.clone();
        let mut frozen_locals = Vec::new();
        for (n, t) in locals {
            frozen_locals.push((n, self.freeze(&t, line)?));
        }
        self.fns[index].locals = frozen_locals;
        let params_now = self.fns[index].params.clone();
        let mut frozen_params = Vec::new();
        for (n, t) in params_now {
            frozen_params.push((n, self.freeze(&t, line)?));
        }
        self.fns[index].params = frozen_params;
        Ok(())
    }

    fn bind_member_types(
        &mut self,
        owner: &str,
        self_ty: &Ty,
        env: &mut Env,
    ) -> Result<(), FrontError> {
        if self.bind_protocol_members(owner, env) {
            return Ok(());
        }
        let Ty::Named { args, .. } = self.store.resolve(self_ty) else {
            return Ok(());
        };
        let (params, fields, derived) = {
            let nom = self.noms.get(owner).unwrap();
            let fields = match &nom.def.body {
                TypeBody::Record { fields } => fields.clone(),
                TypeBody::Enum { .. } => vec![],
            };
            let derived = nom
                .derived
                .iter()
                .map(|d| (d.name.clone(), d.ty.clone()))
                .collect::<Vec<_>>();
            (nom.def.params.clone(), fields, derived)
        };
        for (name, ty) in fields {
            env.insert(name, subst_params(&ty, &params, &args));
        }
        for (name, ty) in derived {
            if Store::has_var(&self.store.resolve(&ty)) {
                continue;
            }
            env.insert(name, subst_params(&ty, &params, &args));
        }
        Ok(())
    }

    fn finish_ret(&mut self, body: &Ty, ret: &Ty, line: u32) -> Result<(), FrontError> {
        let body = self.store.resolve(body);
        let ret = self.store.resolve(ret);
        if matches!(body, Ty::Never) {
            return Ok(());
        }
        if let Ty::Or { ref ok, fail: None } = ret {
            if matches!(body, Ty::Nothing) {
                return Ok(());
            }
            if !matches!(body, Ty::Or { .. }) {
                if self.accepts(ok, &body) {
                    return Ok(());
                }
                return self
                    .store
                    .expect_ty(&body, ok)
                    .map_err(|m| self.err("JB2003", m, line));
            }
        }
        if let Ty::Or {
            ref ok,
            fail: Some(_),
        } = ret
        {
            if !matches!(body, Ty::Or { .. }) {
                if self.accepts(ok, &body) {
                    return Ok(());
                }
                return self
                    .store
                    .expect_ty(&body, ok)
                    .map_err(|m| self.err("JB2003", m, line));
            }
        }
        if let Err(m) = self.store.expect_ty(&body, &ret) {
            if !self.accepts(&ret, &body) {
                return Err(self.err("JB2003", m, line));
            }
        }
        self.fn_ret = self.store.resolve(&self.fn_ret);
        Ok(())
    }

    fn freeze(&mut self, ty: &Ty, line: u32) -> Result<Ty, FrontError> {
        let ty = self.store.resolve(ty);
        if Store::has_var(&ty) {
            return Err(self.err(
                "JB2004",
                "an empty list, Map.empty, or Set.empty needs a type from context",
                line,
            ));
        }
        self.reject_keys(&ty, line)?;
        Ok(ty)
    }

    fn reject_keys(&mut self, ty: &Ty, line: u32) -> Result<(), FrontError> {
        match ty {
            Ty::Map(k, v) => {
                self.reject_key_type(ty, line)?;
                self.reject_keys(k, line)?;
                self.reject_keys(v, line)
            }
            Ty::Set(t) => {
                self.reject_key_type(ty, line)?;
                self.reject_keys(t, line)
            }
            Ty::List(t) => self.reject_keys(t, line),
            Ty::Or { ok, fail } => {
                self.reject_keys(ok, line)?;
                if let Some(e) = fail {
                    self.reject_keys(e, line)?;
                }
                Ok(())
            }
            Ty::Named { args, .. } => {
                for a in args {
                    self.reject_keys(a, line)?;
                }
                Ok(())
            }
            Ty::Func { params, ret } => {
                for p in params {
                    self.reject_keys(p, line)?;
                }
                self.reject_keys(ret, line)
            }
            _ => Ok(()),
        }
    }

    fn infer_stmts(
        &mut self,
        stmts: &[Node],
        env: &mut Env,
        ret: &Ty,
        line: u32,
    ) -> Result<Ty, FrontError> {
        let live: Vec<Node> = stmts
            .iter()
            .filter(|s| !matches!(s.k().as_str(), "blank" | "comment"))
            .cloned()
            .collect();
        if live.is_empty() {
            return Ok(Ty::Nothing);
        }
        let mut last = Ty::Nothing;
        for (i, s) in live.iter().enumerate() {
            let is_last = i + 1 == live.len();
            let sl = self.line_of(s, line);
            last = self.infer_stmt(s, env, ret, is_last, sl)?;
            if matches!(self.store.resolve(&last), Ty::Never) {
                return Ok(Ty::Never);
            }
        }
        Ok(self.store.resolve(&last))
    }

    fn infer_stmt(
        &mut self,
        n: &Node,
        env: &mut Env,
        ret: &Ty,
        is_last: bool,
        line: u32,
    ) -> Result<Ty, FrontError> {
        match n.k().as_str() {
            "let" => {
                let name = n.str("name").unwrap_or_default();
                if env.shadow(&name) {
                    return Err(self.err(
                        "JB2012",
                        format!("name {name} is already bound in this function"),
                        line,
                    ));
                }
                let expected = n
                    .node("type")
                    .map(|t| self.ty_of(&t, &[], &mut Vec::new(), true, line))
                    .transpose()?;
                let ty =
                    self.infer_expr(&n.node("value").unwrap(), expected.as_ref(), env, line)?;
                if let Some(exp) = &expected {
                    self.store
                        .expect_ty(&ty, exp)
                        .map_err(|m| self.err("JB2003", m, line))?;
                }
                let ty = self.freeze(&ty, line)?;
                env.insert(&name, ty.clone());
                self.fns[self.cur_fn].locals.push((name, ty));
                Ok(Ty::Nothing)
            }
            "do" => {
                let ty = self.infer_expr(
                    &n.node("expr").unwrap(),
                    if is_last { Some(ret) } else { None },
                    env,
                    line,
                )?;
                let ty = self.store.resolve(&ty);
                if !is_last && is_or(&ty) {
                    return Err(self.err(
                        "JB2006",
                        "this result is dropped; handle it with try, or else, or match",
                        line,
                    ));
                }
                if is_last {
                    Ok(ty)
                } else {
                    Ok(Ty::Nothing)
                }
            }
            "if" => {
                let ty = self.infer_if(
                    n,
                    env,
                    if is_last { Some(ret) } else { None },
                    is_last,
                    line,
                )?;
                self.expr_ty.insert(n.ptr(), self.store.resolve(&ty));
                Ok(ty)
            }
            "guard" => {
                let cond = n.node("cond").unwrap();
                let cond_ty = self.infer_expr(&cond, Some(&Ty::Bool), env, line)?;
                self.store
                    .expect_ty(&cond_ty, &Ty::Bool)
                    .map_err(|m| self.err("JB2003", m, line))?;
                let else_ty = self.infer_expr(&n.node("else").unwrap(), Some(ret), env, line)?;
                self.finish_ret(&else_ty, ret, line)?;
                apply_narrow_types(&narrows(&cond), env, true);
                Ok(Ty::Nothing)
            }
            "for" => {
                let iter_ty = self.infer_expr(&n.node("iter").unwrap(), None, env, line)?;
                let iter_ty = self.store.resolve(&iter_ty);
                let Ty::List(elem) = iter_ty else {
                    return Err(self.err("JB2003", "for each walks a List", line));
                };
                let var = n.str("var").unwrap_or_default();
                if env.shadow(&var) {
                    return Err(self.err(
                        "JB2012",
                        format!("name {var} is already bound in this function"),
                        line,
                    ));
                }
                let mut body_env = env.clone();
                body_env.insert(var, *elem);
                let body_ty =
                    self.infer_stmts(&n.list("body"), &mut body_env, &Ty::Nothing, line)?;
                if is_or(&self.store.resolve(&body_ty)) && !matches!(body_ty, Ty::Nothing) {
                    return Err(self.err(
                        "JB2006",
                        "this result is dropped; handle it with try, or else, or match",
                        line,
                    ));
                }
                Ok(Ty::Nothing)
            }
            "match" => {
                let ty = self.infer_match(
                    n,
                    env,
                    if is_last { Some(ret) } else { None },
                    is_last,
                    line,
                )?;
                if !is_last {
                    self.narrow_open_maybe(n, env);
                }
                self.expr_ty.insert(n.ptr(), self.store.resolve(&ty));
                Ok(ty)
            }
            "blank" | "comment" => Ok(Ty::Nothing),
            other => Err(self.err("JB1001", format!("unsupported statement {other}"), line)),
        }
    }

    fn infer_if(
        &mut self,
        n: &Node,
        env: &Env,
        expected: Option<&Ty>,
        is_value: bool,
        line: u32,
    ) -> Result<Ty, FrontError> {
        let branches = n.list("branches");
        if branches.is_empty() {
            return Err(self.err("JB2003", "if needs a condition", line));
        }
        let has_else = n.has("else");
        if is_value && !has_else {
            return Err(self.err("JB2014", "an if expression needs an else", line));
        }
        let mut result: Option<Ty> = None;
        for b in &branches {
            let cond = b.node("cond").unwrap();
            let cond_ty = self.infer_expr(&cond, Some(&Ty::Bool), env, line)?;
            self.store
                .expect_ty(&cond_ty, &Ty::Bool)
                .map_err(|m| self.err("JB2003", m, line))?;
            let mut benv = env.clone();
            apply_narrow_types(&narrows(&cond), &mut benv, true);
            let bty = self.infer_stmts(
                &b.list("body"),
                &mut benv,
                expected.unwrap_or(&Ty::Nothing),
                line,
            )?;
            let bty = self.store.resolve(&bty);
            if !is_value && is_or(&bty) {
                return Err(self.err(
                    "JB2006",
                    "this result is dropped; handle it with try, or else, or match",
                    line,
                ));
            }
            if is_value {
                result = Some(self.merge_ty(result, bty, expected, line)?);
            }
        }
        if has_else {
            let mut eenv = env.clone();
            if branches.len() == 1 {
                apply_narrow_types(
                    &narrows(&branches[0].node("cond").unwrap()),
                    &mut eenv,
                    false,
                );
            }
            let ety = self.infer_stmts(
                &n.list("else"),
                &mut eenv,
                expected.unwrap_or(&Ty::Nothing),
                line,
            )?;
            let ety = self.store.resolve(&ety);
            if is_value {
                result = Some(self.merge_ty(result, ety, expected, line)?);
            } else if is_or(&ety) {
                return Err(self.err(
                    "JB2006",
                    "this result is dropped; handle it with try, or else, or match",
                    line,
                ));
            }
        }
        if is_value {
            Ok(result.unwrap_or(Ty::Nothing))
        } else {
            Ok(Ty::Nothing)
        }
    }

    fn merge_ty(
        &mut self,
        so_far: Option<Ty>,
        next: Ty,
        expected: Option<&Ty>,
        line: u32,
    ) -> Result<Ty, FrontError> {
        let next = self.store.resolve(&next);
        if matches!(next, Ty::Never) {
            return Ok(so_far.unwrap_or(next));
        }
        if let Some(exp) = expected {
            let exp = self.store.resolve(exp);
            if exp == Ty::Text && show_as_text(&next) {
                return Ok(Ty::Text);
            }
            if let Ty::Or { ok, .. } = &exp {
                if !matches!(next, Ty::Or { .. }) {
                    self.store
                        .expect_ty(&next, ok)
                        .map_err(|m| self.err("JB2003", m, line))?;
                    return Ok(self.store.resolve(&exp));
                }
            }
            self.store
                .expect_ty(&next, &exp)
                .map_err(|m| self.err("JB2003", m, line))?;
            return Ok(self.store.resolve(&exp));
        }
        if let Some(prev) = so_far {
            if matches!(prev, Ty::Never) {
                return Ok(next);
            }
            self.store
                .expect_ty(&next, &prev)
                .map_err(|m| self.err("JB2003", m, line))?;
            Ok(self.store.resolve(&prev))
        } else {
            Ok(next)
        }
    }

    fn infer_match(
        &mut self,
        n: &Node,
        env: &Env,
        expected: Option<&Ty>,
        is_value: bool,
        line: u32,
    ) -> Result<Ty, FrontError> {
        let subject = self.infer_expr(&n.node("subject").unwrap(), None, env, line)?;
        let subject = self.store.resolve(&subject);
        let mut seen = Vec::new();
        let mut wild = false;
        let mut result: Option<Ty> = None;
        let mut all_never = true;
        for arm in n.list("arms") {
            if matches!(arm.k().as_str(), "blank" | "comment") {
                continue;
            }
            let al = self.line_of(&arm, line);
            let pat = arm.node("pattern").unwrap();
            let guarded = arm.has("guard");
            let mut aenv = env.clone();
            self.bind_pattern(
                &pat, &subject, &mut aenv, &mut seen, &mut wild, !guarded, al,
            )?;
            if let Some(g) = arm.node("guard") {
                let gt = self.infer_expr(&g, Some(&Ty::Bool), &aenv, al)?;
                self.store
                    .expect_ty(&gt, &Ty::Bool)
                    .map_err(|m| self.err("JB2003", m, al))?;
            }
            let aty = if let Some(v) = arm.node("value") {
                self.infer_expr(&v, if is_value { expected } else { None }, &aenv, al)?
            } else {
                self.infer_stmts(
                    &arm.list("block"),
                    &mut aenv,
                    expected.unwrap_or(&Ty::Nothing),
                    al,
                )?
            };
            let aty = self.store.resolve(&aty);
            if !matches!(aty, Ty::Never) {
                all_never = false;
            }
            if is_value {
                result = Some(self.merge_ty(result, aty, expected, al)?);
            } else if is_or(&aty) {
                return Err(self.err(
                    "JB2006",
                    "this result is dropped; handle it with try, or else, or match",
                    al,
                ));
            }
        }
        if !wild {
            let open = !is_value && all_never && self.open_maybe_nothing(&subject, &seen);
            if !open {
                self.exhaust(&subject, &seen, line)?;
            }
        }
        if is_value {
            Ok(result.unwrap_or(Ty::Never))
        } else {
            Ok(Ty::Nothing)
        }
    }

    fn bind_pattern(
        &mut self,
        pat: &Node,
        subject: &Ty,
        env: &mut Env,
        seen: &mut Vec<String>,
        wild: &mut bool,
        counts: bool,
        line: u32,
    ) -> Result<(), FrontError> {
        match pat.k().as_str() {
            "pwild" => {
                *wild = true;
                Ok(())
            }
            "pnothing" => {
                if !matches!(subject, Ty::Or { fail: None, .. }) {
                    return Err(self.err("JB2002", "nothing matches a maybe", line));
                }
                if counts {
                    seen.push("nothing".into());
                }
                Ok(())
            }
            "plit" => Ok(()),
            "pcase" => {
                let name = pat.str("name").unwrap_or_default();
                let binders = pat.strs("binders");
                if let Ty::Or { ok, fail } = subject {
                    if name == "ok" {
                        self.bind_one(&binders, ok, env, line)?;
                        if counts {
                            seen.push("ok".into());
                        }
                        return Ok(());
                    }
                    if name == "failed" {
                        let Some(err) = fail else {
                            return Err(self.err(
                                "JB2002",
                                "failed matches a result, not a maybe",
                                line,
                            ));
                        };
                        self.bind_one(&binders, err, env, line)?;
                        if counts {
                            seen.push("failed".into());
                        }
                        return Ok(());
                    }
                    if fail.is_none() && binders.is_empty() {
                        if env.shadow(&name) {
                            return Err(self.err(
                                "JB2012",
                                format!("name {name} is already bound in this function"),
                                line,
                            ));
                        }
                        env.insert(&name, ok.as_ref().clone());
                        if counts {
                            seen.push("value".into());
                        }
                        return Ok(());
                    }
                }
                if let Ty::Named { name: tyname, args } = subject {
                    if let Some(nom) = self.noms.get(tyname) {
                        if let TypeBody::Enum { cases } = &nom.def.body {
                            if let Some(case) = cases.iter().find(|c| c.name == name) {
                                let params = nom.def.params.clone();
                                let fields: Vec<(String, Ty)> = case
                                    .fields
                                    .iter()
                                    .map(|(n, t)| (n.clone(), subst_params(t, &params, args)))
                                    .collect();
                                if binders.len() != fields.len() && !binders.is_empty() {
                                    return Err(self.err(
                                        "JB2003",
                                        format!("case {name} has {} fields", fields.len()),
                                        line,
                                    ));
                                }
                                if binders.is_empty() && !fields.is_empty() && pat.has("binders") {
                                    return Err(self.err(
                                        "JB2003",
                                        format!("case {name} has {} fields", fields.len()),
                                        line,
                                    ));
                                }
                                if fields.is_empty() {
                                    if pat.has("binders") {
                                        return Err(self.err(
                                            "JB2003",
                                            format!("case {name} has no fields"),
                                            line,
                                        ));
                                    }
                                    if counts {
                                        seen.push(name);
                                    }
                                    return Ok(());
                                }
                                if binders.len() != fields.len() {
                                    return Err(self.err(
                                        "JB2003",
                                        format!("case {name} has {} fields", fields.len()),
                                        line,
                                    ));
                                }
                                for (binder, (_, ty)) in binders.iter().zip(fields.iter()) {
                                    if binder == "_" {
                                        continue;
                                    }
                                    if env.shadow(binder) {
                                        return Err(self.err(
                                            "JB2012",
                                            format!(
                                                "name {binder} is already bound in this function"
                                            ),
                                            line,
                                        ));
                                    }
                                    env.insert(binder, ty.clone());
                                }
                                if counts {
                                    seen.push(name);
                                }
                                return Ok(());
                            }
                            return Err(self.err("JB2005", format!("unknown case {name}"), line));
                        }
                    }
                }
                if binders.is_empty() {
                    if env.shadow(&name) {
                        return Err(self.err(
                            "JB2012",
                            format!("name {name} is already bound in this function"),
                            line,
                        ));
                    }
                    env.insert(name, subject.clone());
                    *wild = true;
                    return Ok(());
                }
                Err(self.err("JB2005", format!("unknown case {name}"), line))
            }
            _ => Err(self.err("JB2003", "unsupported pattern", line)),
        }
    }

    fn bind_one(
        &self,
        binders: &[String],
        ty: &Ty,
        env: &mut Env,
        line: u32,
    ) -> Result<(), FrontError> {
        if binders.len() != 1 {
            return Err(self.err("JB2003", "this pattern binds one name", line));
        }
        if binders[0] != "_" {
            if env.shadow(&binders[0]) {
                return Err(self.err(
                    "JB2012",
                    format!("name {} is already bound in this function", binders[0]),
                    line,
                ));
            }
            env.insert(&binders[0], ty.clone());
        }
        Ok(())
    }

    fn exhaust(&self, subject: &Ty, seen: &[String], line: u32) -> Result<(), FrontError> {
        let missing: Vec<String> = if let Ty::Named { name, .. } = subject {
            if let Some(TypeBody::Enum { cases }) = self.noms.get(name).map(|n| &n.def.body) {
                cases
                    .iter()
                    .map(|c| c.name.clone())
                    .filter(|c| !seen.contains(c))
                    .collect()
            } else {
                return Ok(());
            }
        } else if let Ty::Or { fail, .. } = subject {
            let need: Vec<&str> = if fail.is_none() {
                vec!["nothing", "value"]
            } else {
                vec!["ok", "failed"]
            };
            let covered = |case: &str| {
                seen.iter().any(|s| s == case)
                    || (case == "value" && seen.iter().any(|s| s == "ok"))
                    || (case == "ok" && seen.iter().any(|s| s == "value"))
            };
            need.into_iter()
                .filter(|c| !covered(c))
                .map(|s| s.to_string())
                .collect()
        } else {
            return Err(self.err("JB2001", "match needs a wildcard for this type", line));
        };
        if missing.is_empty() {
            Ok(())
        } else {
            Err(self.err(
                "JB2001",
                format!("match is missing the cases {}", missing.join(" and ")),
                line,
            ))
        }
    }

    fn infer_expr(
        &mut self,
        n: &Node,
        expected: Option<&Ty>,
        env: &Env,
        line: u32,
    ) -> Result<Ty, FrontError> {
        let ty = self.infer_expr_inner(n, expected, env, line)?;
        let ty = self.store.resolve(&ty);
        self.expr_ty.insert(n.ptr(), ty.clone());
        Ok(ty)
    }

    fn infer_expr_inner(
        &mut self,
        n: &Node,
        expected: Option<&Ty>,
        env: &Env,
        line: u32,
    ) -> Result<Ty, FrontError> {
        let line = self.line_of(n, line);
        match n.k().as_str() {
            "int" => Ok(Ty::Int),
            "float" => Ok(Ty::Float),
            "bool" => Ok(Ty::Bool),
            "nothing" => Ok(Ty::Nothing),
            "text" => {
                for p in n.list("parts") {
                    if p.k() != "_str" {
                        let _ = self.infer_expr(&p, None, env, line)?;
                    }
                }
                Ok(Ty::Text)
            }
            "name" => {
                let name = n.str("v").unwrap_or_default();
                if let Some(ty) = env.get(&name) {
                    return Ok(ty);
                }
                if let Some(ty) = builtin_fn_ty(&name) {
                    return Ok(ty);
                }
                if let Some(f) = self.fns.iter().find(|f| f.name == name && !f.is_let) {
                    return Ok(Ty::func(
                        f.params.iter().map(|(_, t)| t.clone()).collect(),
                        f.ret.clone(),
                    ));
                }
                if let Some(item) = self
                    .fns
                    .iter()
                    .find(|f| f.is_let && f.name == format!("let.{name}"))
                {
                    return Ok(item.ret.clone());
                }
                if let Some(ty) = self.unique_field_ty(env, &name)? {
                    return Ok(ty);
                }
                Err(self.err("JB2005", format!("unknown name {name}"), line))
            }
            "self" => env
                .get("self")
                .ok_or_else(|| self.err("JB2005", "self is not in scope", line)),
            "list" => self.infer_list(n, expected, env, line),
            "lambda" => self.infer_lambda(n, expected, env, line),
            "neg" => {
                let inner = self.infer_expr(&n.node("x").unwrap(), None, env, line)?;
                match self.store.resolve(&inner) {
                    Ty::Int | Ty::Float => Ok(inner),
                    _ => Err(self.err("JB2003", "unary `-` needs an Int or a Float", line)),
                }
            }
            "not" => {
                let inner = self.infer_expr(&n.node("x").unwrap(), Some(&Ty::Bool), env, line)?;
                self.store.expect_ty(&inner, &Ty::Bool).map_err(|_| {
                    self.err(
                        "JB2016",
                        "`not` takes a Bool. there is no truthiness, and a failure is not false",
                        line,
                    )
                })?;
                Ok(Ty::Bool)
            }
            "fail" => {
                let inner = self.infer_expr(&n.node("x").unwrap(), None, env, line)?;
                let ret = self.store.resolve(&self.fn_ret);
                match ret {
                    Ty::Or {
                        fail: Some(err), ..
                    } => {
                        self.store
                            .expect_ty(&inner, &err)
                            .map_err(|m| self.err("JB2003", m, line))?;
                    }
                    Ty::Or { fail: None, .. } => {
                        return Err(self.err(
                            "JB2003",
                            "fail needs a function that gives T or E",
                            line,
                        ));
                    }
                    _ => {
                        return Err(self.err(
                            "JB2007",
                            "`fail` needs the enclosing function to give an or-type",
                            line,
                        ))
                    }
                }
                Ok(Ty::Never)
            }
            "try" => self.infer_try(n, env, line),
            "if" => self.infer_if(n, env, expected, true, line),
            "match" => self.infer_match(n, env, expected, true, line),
            "bin" => self.infer_bin(n, expected, env, line),
            "member" => self.infer_member(n, expected, env, line),
            "call" => self.infer_call(n, expected, env, line),
            "index" => {
                let obj = self.infer_expr(&n.node("obj").unwrap(), None, env, line)?;
                let idx = self.infer_expr(&n.node("idx").unwrap(), Some(&Ty::Int), env, line)?;
                self.store
                    .expect_ty(&idx, &Ty::Int)
                    .map_err(|m| self.err("JB2003", m, line))?;
                match self.store.resolve(&obj) {
                    Ty::List(t) => Ok(*t),
                    _ => Err(self.err("JB2003", "only a List can be indexed", line)),
                }
            }
            "with" => self.infer_with(n, env, line),
            "tref" => Err(self.err(
                "JB2005",
                format!("type {} is not a value", n.str("v").unwrap_or_default()),
                line,
            )),
            other => Err(self.err("JB1001", format!("unsupported expression {other}"), line)),
        }
    }

    fn infer_list(
        &mut self,
        n: &Node,
        expected: Option<&Ty>,
        env: &Env,
        line: u32,
    ) -> Result<Ty, FrontError> {
        let items = n.list("items");
        let exp_elem = match expected.map(|e| self.store.resolve(e)) {
            Some(Ty::List(t)) => Some(*t),
            Some(Ty::Var(_)) => None,
            _ => None,
        };
        if items.is_empty() {
            let elem = exp_elem.unwrap_or_else(|| self.store.fresh());
            let ty = Ty::list(elem);
            if let Some(exp) = expected {
                self.store
                    .unify(&ty, exp)
                    .map_err(|m| self.err("JB2003", m, line))?;
            }
            return Ok(self.store.resolve(&ty));
        }
        let first = self.infer_expr(&items[0], exp_elem.as_ref(), env, line)?;
        let mut got = vec![self.store.resolve(&first)];
        let mut mismatch = None;
        for item in items.iter().skip(1) {
            let ty = self.infer_expr(item, Some(&first), env, line)?;
            if let Err(m) = self.store.expect_ty(&ty, &first) {
                if mismatch.is_none() {
                    mismatch = Some(m);
                }
            }
            got.push(self.store.resolve(&ty));
        }
        if mismatch.is_none() {
            return Ok(Ty::list(self.store.resolve(&first)));
        }
        if let Some(proto) = self.common_protocol(&got) {
            return Ok(Ty::list(Ty::named(proto, vec![])));
        }
        Err(self.err("JB2003", mismatch.unwrap_or_else(|| "list elements differ".into()), line))
    }

    fn infer_lambda(
        &mut self,
        n: &Node,
        expected: Option<&Ty>,
        env: &Env,
        line: u32,
    ) -> Result<Ty, FrontError> {
        let names = n.strs("params");
        let exp = expected.map(|e| self.store.resolve(e));
        let (ptys, ret_exp) = match &exp {
            Some(Ty::Func { params, ret }) if params.len() == names.len() => {
                (params.clone(), Some(ret.as_ref().clone()))
            }
            _ => {
                let ps: Vec<Ty> = names.iter().map(|_| self.store.fresh()).collect();
                (ps, None)
            }
        };
        for name in &names {
            if env.shadow(name) {
                return Err(self.err(
                    "JB2012",
                    format!("name {name} is already bound in this function"),
                    line,
                ));
            }
        }
        let mut body_env = env.clone();
        for (name, ty) in names.iter().zip(ptys.iter()) {
            body_env.insert(name, ty.clone());
        }
        let saved_ret = self.fn_ret.clone();
        let saved_fn = self.current_fn.clone();
        let lam_name = format!("{}.lam{}", self.current_fn, self.lams.len());
        self.current_fn = lam_name.clone();
        if let Some(r) = &ret_exp {
            self.fn_ret = r.clone();
        }
        let body = n.node("body").unwrap();
        let body_ty = self.infer_expr(&body, ret_exp.as_ref(), &body_env, line)?;
        if let Some(r) = &ret_exp {
            self.store
                .expect_ty(&body_ty, r)
                .map_err(|m| self.err("JB2003", m, line))?;
        }
        self.fn_ret = saved_ret;
        self.current_fn = saved_fn;
        let body_ty = self.freeze(&body_ty, line)?;
        let ptys: Vec<Ty> = ptys.iter().map(|t| self.store.resolve(t)).collect();
        for t in &ptys {
            self.freeze(t, line)?;
        }
        let mut caps = Vec::new();
        let mut bound = names.clone();
        free_locals(&body, &mut bound, env, &mut caps);
        let mut frozen_caps = Vec::new();
        for (name, ty) in caps {
            frozen_caps.push((name, self.freeze(&ty, line)?));
        }
        let ty = Ty::func(ptys.clone(), body_ty.clone());
        self.lams.push(Lam {
            ptr: n.ptr(),
            name: lam_name,
            params: names.into_iter().zip(ptys).collect(),
            captures: frozen_caps,
            ret: body_ty,
            body,
            owner: self.current_fn.clone(),
            line,
        });
        Ok(ty)
    }

    fn infer_try(&mut self, n: &Node, env: &Env, line: u32) -> Result<Ty, FrontError> {
        let inner = self.infer_expr(&n.node("x").unwrap(), None, env, line)?;
        let inner = self.store.resolve(&inner);
        let (ok, nothing) = match &inner {
            Ty::Or { ok, fail: None } => (ok.as_ref().clone(), true),
            Ty::Or { ok, fail: Some(_) } => (ok.as_ref().clone(), false),
            _ => {
                return Err(self.err(
                    "JB2018",
                    "`try` needs an or-type. JB2007 is the enclosing `gives`, not this operand",
                    line,
                ))
            }
        };
        let gives = self.store.resolve(&self.fn_ret);
        let ok_gives = match &gives {
            Ty::Or { fail: None, .. } if nothing => true,
            Ty::Or { fail: Some(e), .. } if !nothing => match &inner {
                Ty::Or { fail: Some(ie), .. } => e.as_ref() == ie.as_ref(),
                _ => false,
            },
            _ => false,
        };
        if !ok_gives {
            return Err(self.err(
                "JB2007",
                "`try` needs the enclosing function to give a matching or-type",
                line,
            ));
        }
        Ok(ok)
    }

    fn infer_bin(
        &mut self,
        n: &Node,
        expected: Option<&Ty>,
        env: &Env,
        line: u32,
    ) -> Result<Ty, FrontError> {
        let op = n.str("op").unwrap_or_default();
        let lnode = n.node("l").unwrap();
        let rnode = n.node("r").unwrap();
        if op == "and" || op == "or" {
            let lt = self.infer_expr(&lnode, Some(&Ty::Bool), env, line)?;
            let mut renv = env.clone();
            if op == "and" {
                apply_narrow_types(&narrows(&lnode), &mut renv, true);
            }
            let rt = self.infer_expr(&rnode, Some(&Ty::Bool), &renv, line)?;
            let bad = |this: &Cx| {
                this.err("JB2016", format!("`{op}` takes Bool operands. there is no truthiness, and a failure is not false"), line)
            };
            if self.store.expect_ty(&lt, &Ty::Bool).is_err()
                || self.store.expect_ty(&rt, &Ty::Bool).is_err()
            {
                return Err(bad(self));
            }
            return Ok(Ty::Bool);
        }
        if op == "orelse" {
            let lt = self.infer_expr(&lnode, None, env, line)?;
            let lt = self.store.resolve(&lt);
            let rt_expected = orelse_right_expected(&lt);
            let rt = self.infer_expr(&rnode, rt_expected.as_ref(), env, line)?;
            let rt = self.store.resolve(&rt);
            if let Ty::Or { ref ok, .. } = lt {
                if !matches!(rt, Ty::Or { .. } | Ty::Never | Ty::Nothing) {
                    self.store
                        .expect_ty(&rt, ok)
                        .map_err(|m| self.err("JB2003", m, line))?;
                }
            }
            let lt = self.store.resolve(&lt);
            let rt = self.store.resolve(&rt);
            return self.orelse_ty(&lt, &rt, line);
        }
        let lt = self.infer_expr(&lnode, None, env, line)?;
        let rt = self.infer_expr(&rnode, None, env, line)?;
        let lt = self.store.resolve(&lt);
        let rt = self.store.resolve(&rt);
        match op.as_str() {
            "eq" | "ne" => {
                if !eq_ok(&lt, &rt) {
                    return Err(self.err("JB2003", "`is` needs two operands of the same type. there is no fuzzy equality and no conversion", line));
                }
                let lookup = |name: &str| self.noms.get(name).map(|n| n.def.clone());
                if ty::contains_fun(&lt, &lookup) {
                    return Err(self.err(
                        "JB2003",
                        "comparing a function value is not allowed",
                        line,
                    ));
                }
                Ok(Ty::Bool)
            }
            "lt" | "le" | "gt" | "ge" => {
                if lt != rt {
                    return Err(self.err(
                        "JB2003",
                        "an ordered comparison needs two operands of the same type",
                        line,
                    ));
                }
                if !self.comparable(&lt) {
                    return Err(self.err("JB2003", "this type is not Comparable", line));
                }
                Ok(Ty::Bool)
            }
            "add" | "sub" | "mul" | "div" | "mod" => match (&lt, &rt, op.as_str()) {
                (Ty::Int, Ty::Int, _) => Ok(Ty::Int),
                (Ty::Float, Ty::Float, _) => Ok(Ty::Float),
                (Ty::Text, Ty::Text, "add") => Ok(Ty::Text),
                (Ty::Text, _, "add") if show_as_text(&rt) => Ok(Ty::Text),
                (_, Ty::Text, "add") if show_as_text(&lt) => Ok(Ty::Text),
                (Ty::List(a), Ty::List(b), "add") if a == b => Ok(Ty::list(*a.clone())),
                _ => Err(self.err("JB2003", "these operands do not have this operator", line)),
            },
            _ => {
                let _ = expected;
                Err(self.err("JB2003", format!("unsupported operator {op}"), line))
            }
        }
    }

    fn orelse_ty(&mut self, left: &Ty, right: &Ty, line: u32) -> Result<Ty, FrontError> {
        let (ok, fail) = match left {
            Ty::Or { ok, fail } => (ok.as_ref().clone(), fail.clone()),
            _ => {
                return Err(self.err(
                    "JB2019",
                    "`or else` needs an or-type on the left. a plain value is neither nothing nor a failure",
                    line,
                ))
            }
        };
        if matches!(right, Ty::Never) || right == &ok {
            return Ok(ok);
        }
        match (fail, right) {
            (None, Ty::Or { ok: u, fail: None }) if u.as_ref() == &ok => Ok(Ty::maybe(ok)),
            (
                None,
                Ty::Or {
                    ok: u,
                    fail: Some(e),
                },
            ) if u.as_ref() == &ok => Ok(Ty::result(ok, *e.clone())),
            (
                Some(e),
                Ty::Or {
                    ok: u,
                    fail: Some(e2),
                },
            ) if u.as_ref() == &ok && e2.as_ref() == e.as_ref() => Ok(Ty::result(ok, *e)),
            _ => Err(self.err(
                "JB2020",
                "`or else` has no result type for these operands",
                line,
            )),
        }
    }

    fn comparable(&self, ty: &Ty) -> bool {
        match ty {
            Ty::Int | Ty::Float | Ty::Text => true,
            Ty::Named { name, .. } => self.noms.get(name).is_some_and(|n| match &n.def.body {
                TypeBody::Enum { cases } => cases.iter().all(|c| c.fields.is_empty()),
                _ => false,
            }),
            _ => false,
        }
    }

    fn infer_member(
        &mut self,
        n: &Node,
        expected: Option<&Ty>,
        env: &Env,
        line: u32,
    ) -> Result<Ty, FrontError> {
        let obj = n.node("obj").unwrap();
        let name = n.str("name").unwrap_or_default();
        if obj.k() == "tref" {
            return self.infer_static_member(
                &obj.str("v").unwrap_or_default(),
                &name,
                expected,
                line,
            );
        }
        let recv = self.infer_expr(&obj, None, env, line)?;
        let recv = self.store.resolve(&recv);
        self.member_type(&recv, &name, line)
    }

    fn infer_static_member(
        &mut self,
        tyname: &str,
        name: &str,
        expected: Option<&Ty>,
        line: u32,
    ) -> Result<Ty, FrontError> {
        if name == "empty" && tyname == "Map" {
            let ty = match expected.map(|e| self.store.resolve(e)) {
                Some(Ty::Map(k, v)) => Ty::map(*k, *v),
                _ => {
                    let m = Ty::map(self.store.fresh(), self.store.fresh());
                    if let Some(exp) = expected {
                        let _ = self.store.unify(&m, exp);
                    }
                    m
                }
            };
            return Ok(self.store.resolve(&ty));
        }
        if name == "empty" && tyname == "Set" {
            let ty = match expected.map(|e| self.store.resolve(e)) {
                Some(Ty::Set(t)) => Ty::set(*t),
                _ => {
                    let s = Ty::set(self.store.fresh());
                    if let Some(exp) = expected {
                        let _ = self.store.unify(&s, exp);
                    }
                    s
                }
            };
            return Ok(self.store.resolve(&ty));
        }
        if tyname == "Float" && name == "pi" {
            return Ok(Ty::Float);
        }
        let nom = self.noms.get(tyname).cloned();
        let Some(nom) = nom else {
            return Err(self.err("JB2005", format!("unknown type {tyname}"), line));
        };
        if let TypeBody::Enum { cases } = &nom.def.body {
            if let Some(case) = cases.iter().find(|c| c.name == name).cloned() {
                let args = self.nom_args(&nom.def, expected);
                if case.fields.is_empty() {
                    return Ok(Ty::named(tyname, args));
                }
                let params = nom.def.params.clone();
                let pts: Vec<Ty> = case
                    .fields
                    .iter()
                    .map(|(_, t)| subst_params(t, &params, &args))
                    .collect();
                return Ok(Ty::func(pts, Ty::named(tyname, args)));
            }
            return Err(self.err("JB2005", format!("unknown case {name}"), line));
        }
        Err(self.err("JB2005", format!("unknown name {tyname}.{name}"), line))
    }

    fn nom_args(&mut self, def: &TypeDef, expected: Option<&Ty>) -> Vec<Ty> {
        if let Some(Ty::Named { name, args }) = expected.map(|e| self.store.resolve(e)) {
            if name == def.name && args.len() == def.params.len() {
                return args;
            }
        }
        def.params.iter().map(|_| self.store.fresh()).collect()
    }

    fn member_type(&mut self, recv: &Ty, name: &str, line: u32) -> Result<Ty, FrontError> {
        if name == "description" {
            return Ok(Ty::Text);
        }
        let ty = match recv {
            Ty::Text => match name {
                "words" | "lines" => Ty::list(Ty::Text),
                "trimmed" => Ty::Text,
                "count" | "isEmpty" => {
                    if name == "count" {
                        Ty::Int
                    } else {
                        Ty::Bool
                    }
                }
                _ => return Err(self.err("JB2005", format!("unknown field {name} on Text"), line)),
            },
            Ty::List(_) => match name {
                "count" => Ty::Int,
                "isEmpty" => Ty::Bool,
                "indexed" => {
                    self.ensure_indexed();
                    let Ty::List(t) = recv else { unreachable!() };
                    Ty::list(Ty::named("Indexed", vec![*t.clone()]))
                }
                "first" | "last" => {
                    let Ty::List(t) = recv else { unreachable!() };
                    Ty::maybe(*t.clone())
                }
                _ => return Err(self.err("JB2005", format!("unknown field {name} on List"), line)),
            },
            Ty::Map(k, v) => match name {
                "count" => Ty::Int,
                "isEmpty" => Ty::Bool,
                "keys" => Ty::list(*k.clone()),
                "values" => Ty::list(*v.clone()),
                "entries" => {
                    if self.user_entry {
                        return Err(self.err(
                            "JB2003",
                            "this module defines Entry and also uses Map.entries",
                            line,
                        ));
                    }
                    self.used_entry = true;
                    Ty::list(Ty::named("Entry", vec![*k.clone(), *v.clone()]))
                }
                _ => return Err(self.err("JB2005", format!("unknown field {name} on Map"), line)),
            },
            Ty::Set(t) => match name {
                "count" => Ty::Int,
                "isEmpty" => Ty::Bool,
                "items" => Ty::list(*t.clone()),
                _ => return Err(self.err("JB2005", format!("unknown field {name} on Set"), line)),
            },
            Ty::Int => match name {
                "abs" | "asFloat" => {
                    if name == "abs" {
                        Ty::Int
                    } else {
                        Ty::Float
                    }
                }
                _ => return Err(self.err("JB2005", format!("unknown field {name} on Int"), line)),
            },
            Ty::Float => match name {
                "asText" => Ty::Text,
                "abs" | "floor" | "ceil" | "rounded" => {
                    if name == "abs" {
                        Ty::Float
                    } else if name == "asText" {
                        Ty::Text
                    } else {
                        Ty::Int
                    }
                }
                _ => {
                    return Err(self.err("JB2005", format!("unknown field {name} on Float"), line))
                }
            },
            Ty::Named { name: tyname, args } => {
                if let Some(proto) = self.protos.get(tyname).cloned() {
                    if let Some((_, t)) = proto.fields.iter().find(|(n, _)| n == name) {
                        return Ok(t.clone());
                    }
                    return Err(self.err(
                        "JB2005",
                        format!("unknown field {name} on {tyname}"),
                        line,
                    ));
                }
                let nom = self
                    .noms
                    .get(tyname)
                    .ok_or_else(|| self.err("JB2005", format!("unknown type {tyname}"), line))?;
                let params = nom.def.params.clone();
                if let TypeBody::Record { fields } = &nom.def.body {
                    if let Some((_, t)) = fields.iter().find(|(n, _)| n == name) {
                        return Ok(subst_params(t, &params, args));
                    }
                }
                if let Some(d) = nom.derived.iter().find(|d| d.name == name) {
                    return Ok(subst_params(&d.ty, &params, args));
                }
                return Err(self.err("JB2005", format!("unknown field {name} on {tyname}"), line));
            }
            Ty::Or { ok, fail: None } if name != "isNothing" => {
                let inner = self.member_type(ok, name, line)?;
                return Ok(Ty::maybe(inner));
            }
            Ty::Or { .. } => match name {
                "isNothing" => Ty::Bool,
                _ => return Err(self.err("JB2005", format!("unknown field {name}"), line)),
            },
            _ => return Err(self.err("JB2005", format!("unknown field {name}"), line)),
        };
        Ok(ty)
    }

    fn infer_call(
        &mut self,
        n: &Node,
        expected: Option<&Ty>,
        env: &Env,
        line: u32,
    ) -> Result<Ty, FrontError> {
        let callee = n.node("fn").unwrap();
        let args = n.list("args");
        if callee.k() == "tref" {
            return self.infer_ctor(
                &callee.str("v").unwrap_or_default(),
                &args,
                expected,
                env,
                line,
            );
        }
        if callee.k() == "member" {
            let obj = callee.node("obj").unwrap();
            let name = callee.str("name").unwrap_or_default();
            if obj.k() == "tref" {
                return self.infer_type_call(
                    &obj.str("v").unwrap_or_default(),
                    &name,
                    &args,
                    expected,
                    env,
                    line,
                );
            }
            let recv = self.infer_expr(&obj, None, env, line)?;
            let recv = self.store.resolve(&recv);
            return self.infer_method(&recv, &name, &args, expected, env, line);
        }
        if callee.k() == "name" {
            let name = callee.str("v").unwrap_or_default();
            if name == "print" {
                self.infer_fixed(&args, &[Ty::Text], env, line)?;
                return Ok(Ty::Nothing);
            }
            if name == "panic" {
                self.infer_fixed(&args, &[Ty::Text], env, line)?;
                return Ok(Ty::Never);
            }
            if let Some(sig) = self.fn_sig(&name) {
                self.infer_fixed(&args, &sig.0, env, line)?;
                return Ok(sig.1);
            }
            if let Some((proto, method)) = self.unique_proto_method(&name) {
                return self.infer_proto_call(&proto, &method, &args, env, line);
            }
        }
        let ty = self.infer_expr(&callee, None, env, line)?;
        if let Ty::Func { params, ret } = self.store.resolve(&ty) {
            self.infer_fixed(&args, &params, env, line)?;
            return Ok(*ret);
        }
        Err(self.err("JB2003", "this value is not a function", line))
    }

    fn fn_sig(&self, name: &str) -> Option<(Vec<Ty>, Ty)> {
        if let Some(ty) = builtin_fn_ty(name) {
            if let Ty::Func { params, ret } = ty {
                return Some((params, *ret));
            }
        }
        self.fns
            .iter()
            .find(|f| f.name == name && !f.is_let)
            .map(|f| {
                (
                    f.params.iter().map(|(_, t)| t.clone()).collect(),
                    f.ret.clone(),
                )
            })
    }

    fn infer_fixed(
        &mut self,
        args: &[Node],
        params: &[Ty],
        env: &Env,
        line: u32,
    ) -> Result<(), FrontError> {
        if args.len() != params.len() {
            return Err(self.err(
                "JB2003",
                format!("expected {} arguments", params.len()),
                line,
            ));
        }
        for (arg, param) in args.iter().zip(params) {
            let ty = self.infer_arg(arg, Some(param), env, line)?;
            if let Err(m) = self.store.expect_ty(&ty, param) {
                let got = self.store.resolve(&ty);
                let want = self.store.resolve(param);
                if !self.accepts(&want, &got) {
                    return Err(self.err("JB2003", m, line));
                }
            }
        }
        Ok(())
    }

    fn infer_arg(
        &mut self,
        arg: &Node,
        expected: Option<&Ty>,
        env: &Env,
        line: u32,
    ) -> Result<Ty, FrontError> {
        let v = arg.node("value").unwrap();
        if v.k() == "lambda" {
            self.infer_lambda(&v, expected, env, line)
        } else {
            self.infer_expr(&v, expected, env, line)
        }
    }

    fn infer_type_call(
        &mut self,
        tyname: &str,
        name: &str,
        args: &[Node],
        expected: Option<&Ty>,
        env: &Env,
        line: u32,
    ) -> Result<Ty, FrontError> {
        if tyname == "Int" && name == "parse" {
            self.infer_fixed(args, &[Ty::Text], env, line)?;
            return Ok(Ty::maybe(Ty::Int));
        }
        if tyname == "Float" && name == "parse" {
            self.infer_fixed(args, &[Ty::Text], env, line)?;
            return Ok(Ty::maybe(Ty::Float));
        }
        let nom = self
            .noms
            .get(tyname)
            .cloned()
            .ok_or_else(|| self.err("JB2005", format!("unknown type {tyname}"), line))?;
        let TypeBody::Enum { cases } = &nom.def.body else {
            return Err(self.err("JB2005", format!("unknown name {tyname}.{name}"), line));
        };
        let Some(case) = cases.iter().find(|c| c.name == name).cloned() else {
            return Err(self.err("JB2005", format!("unknown case {name}"), line));
        };
        let targs = self.nom_args(&nom.def, expected);
        let params = nom.def.params.clone();
        let fields: Vec<(String, Ty)> = case
            .fields
            .iter()
            .map(|(n, t)| (n.clone(), subst_params(t, &params, &targs)))
            .collect();
        self.infer_labelled(args, &fields, env, line)?;
        let ty = Ty::named(tyname, targs);
        if let Some(exp) = expected {
            let _ = self.store.unify(&ty, exp);
        }
        Ok(self.store.resolve(&ty))
    }

    fn infer_ctor(
        &mut self,
        tyname: &str,
        args: &[Node],
        expected: Option<&Ty>,
        env: &Env,
        line: u32,
    ) -> Result<Ty, FrontError> {
        let nom = self
            .noms
            .get(tyname)
            .cloned()
            .ok_or_else(|| self.err("JB2005", format!("unknown type {tyname}"), line))?;
        let TypeBody::Record { fields } = &nom.def.body else {
            return Err(self.err("JB2003", format!("{tyname} is not a record"), line));
        };
        let targs = self.nom_args(&nom.def, expected);
        let params = nom.def.params.clone();
        let fields: Vec<(String, Ty)> = fields
            .iter()
            .map(|(n, t)| (n.clone(), subst_params(t, &params, &targs)))
            .collect();
        let derived: Vec<String> = nom.derived.iter().map(|d| d.name.clone()).collect();
        let mut seen = Vec::new();
        for arg in args {
            let label = arg
                .str("label")
                .ok_or_else(|| self.err("JB2009", "record fields are labelled", line))?;
            if derived.iter().any(|d| d == &label) {
                return Err(self.err(
                    "JB2009",
                    format!("{label} is derived and is not a constructor field"),
                    line,
                ));
            }
            let Some((_, ty)) = fields.iter().find(|(n, _)| n == &label) else {
                return Err(self.err("JB2009", format!("unknown field {label}"), line));
            };
            if seen.contains(&label) {
                return Err(self.err("JB2009", format!("field {label} is repeated"), line));
            }
            seen.push(label);
            let got = self.infer_arg(arg, Some(ty), env, line)?;
            self.store
                .expect_ty(&got, ty)
                .map_err(|m| self.err("JB2003", m, line))?;
        }
        if seen.len() != fields.len() {
            return Err(self.err("JB2009", "the constructor is missing a field", line));
        }
        Ok(Ty::named(tyname, self.store_resolve_args(&targs)))
    }

    fn store_resolve_args(&mut self, args: &[Ty]) -> Vec<Ty> {
        args.iter().map(|t| self.store.resolve(t)).collect()
    }

    fn infer_labelled(
        &mut self,
        args: &[Node],
        fields: &[(String, Ty)],
        env: &Env,
        line: u32,
    ) -> Result<(), FrontError> {
        if args.len() != fields.len() {
            return Err(self.err("JB2003", format!("expected {} fields", fields.len()), line));
        }
        let mut seen = Vec::new();
        for arg in args {
            let label = arg
                .str("label")
                .ok_or_else(|| self.err("JB2003", "case fields are labelled", line))?;
            let Some((_, ty)) = fields.iter().find(|(n, _)| n == &label) else {
                return Err(self.err("JB2005", format!("unknown field {label}"), line));
            };
            if seen.contains(&label) {
                return Err(self.err("JB2003", format!("field {label} is repeated"), line));
            }
            seen.push(label);
            let got = self.infer_arg(arg, Some(ty), env, line)?;
            self.store
                .expect_ty(&got, ty)
                .map_err(|m| self.err("JB2003", m, line))?;
        }
        Ok(())
    }

    fn infer_method(
        &mut self,
        recv: &Ty,
        name: &str,
        args: &[Node],
        expected: Option<&Ty>,
        env: &Env,
        line: u32,
    ) -> Result<Ty, FrontError> {
        match recv {
            Ty::List(elem) => self.infer_list_method(elem, name, args, expected, env, line),
            Ty::Map(k, v) => match name {
                "get" => {
                    self.infer_fixed(args, &[k.as_ref().clone()], env, line)?;
                    Ok(Ty::maybe(v.as_ref().clone()))
                }
                "set" => {
                    self.infer_fixed(args, &[k.as_ref().clone(), v.as_ref().clone()], env, line)?;
                    Ok(Ty::map(k.as_ref().clone(), v.as_ref().clone()))
                }
                "remove" => {
                    self.infer_fixed(args, &[k.as_ref().clone()], env, line)?;
                    Ok(Ty::map(k.as_ref().clone(), v.as_ref().clone()))
                }
                "contains" => {
                    self.infer_fixed(args, &[k.as_ref().clone()], env, line)?;
                    Ok(Ty::Bool)
                }
                _ => Err(self.err("JB2005", format!("unknown method {name} on Map"), line)),
            },
            Ty::Set(t) => match name {
                "add" | "remove" => {
                    self.infer_fixed(args, &[t.as_ref().clone()], env, line)?;
                    Ok(Ty::set(t.as_ref().clone()))
                }
                "contains" => {
                    self.infer_fixed(args, &[t.as_ref().clone()], env, line)?;
                    Ok(Ty::Bool)
                }
                _ => Err(self.err("JB2005", format!("unknown method {name} on Set"), line)),
            },
            Ty::Int => match name {
                "min" | "max" => {
                    self.infer_fixed(args, &[Ty::Int], env, line)?;
                    Ok(Ty::Int)
                }
                _ => Err(self.err("JB2005", format!("unknown method {name} on Int"), line)),
            },
            Ty::Float => match name {
                "fixed" => {
                    self.infer_fixed(args, &[Ty::Int], env, line)?;
                    Ok(Ty::Text)
                }
                _ => Err(self.err("JB2005", format!("unknown method {name} on Float"), line)),
            },
            Ty::Text => match name {
                "split" | "startsWith" | "endsWith" | "contains" => {
                    self.infer_fixed(args, &[Ty::Text], env, line)?;
                    Ok(if name == "split" {
                        Ty::list(Ty::Text)
                    } else {
                        Ty::Bool
                    })
                }
                "replace" => {
                    self.infer_fixed(args, &[Ty::Text, Ty::Text], env, line)?;
                    Ok(Ty::Text)
                }
                _ => Err(self.err("JB2005", format!("unknown method {name} on Text"), line)),
            },
            Ty::Named {
                name: tyname,
                args: targs,
            } => {
                let method = self
                    .noms
                    .get(tyname)
                    .and_then(|n| n.methods.iter().find(|m| m.name == name))
                    .cloned()
                    .ok_or_else(|| {
                        self.err("JB2005", format!("unknown method {name} on {tyname}"), line)
                    })?;
                let params = self.noms.get(tyname).unwrap().def.params.clone();
                let pts: Vec<Ty> = method
                    .params
                    .iter()
                    .map(|(_, t)| subst_params(t, &params, targs))
                    .collect();
                self.infer_fixed(args, &pts, env, line)?;
                Ok(subst_params(&method.ret, &params, targs))
            }
            Ty::Or { ok, fail } => {
                if name == "map" {
                    let u = self.store.fresh();
                    let exp = Ty::func(vec![ok.as_ref().clone()], u.clone());
                    self.infer_fixed(args, &[exp], env, line)?;
                    let u = self.store.resolve(&u);
                    return Ok(match fail {
                        None => Ty::maybe(u),
                        Some(e) => Ty::result(u, e.as_ref().clone()),
                    });
                }
                Err(self.err("JB2005", format!("unknown method {name}"), line))
            }
            _ => Err(self.err("JB2005", format!("unknown method {name}"), line)),
        }
    }

    fn infer_list_method(
        &mut self,
        elem: &Ty,
        name: &str,
        args: &[Node],
        _expected: Option<&Ty>,
        env: &Env,
        line: u32,
    ) -> Result<Ty, FrontError> {
        match name {
            "map" => {
                let u = self.store.fresh();
                let step = Ty::func(vec![elem.clone()], u.clone());
                self.infer_fixed(args, &[step], env, line)?;
                Ok(Ty::list(self.freeze(&u, line)?))
            }
            "filter" => {
                let step = Ty::func(vec![elem.clone()], Ty::Bool);
                self.infer_fixed(args, &[step], env, line)?;
                Ok(Ty::list(elem.clone()))
            }
            "reduce" => {
                if args.len() != 2 {
                    return Err(self.err("JB2003", "reduce takes a start value and a step", line));
                }
                let acc = self.store.fresh();
                let start = self.infer_arg(&args[0], Some(&acc), env, line)?;
                self.store
                    .expect_ty(&start, &acc)
                    .map_err(|m| self.err("JB2003", m, line))?;
                let acc = self.store.resolve(&acc);
                let step = Ty::func(vec![acc.clone(), elem.clone()], acc.clone());
                let got = self.infer_arg(&args[1], Some(&step), env, line)?;
                self.store
                    .expect_ty(&got, &step)
                    .map_err(|m| self.err("JB2003", m, line))?;
                self.freeze(&acc, line)
            }
            "sortedBy" => {
                let key = self.store.fresh();
                let step = Ty::func(vec![elem.clone()], key.clone());
                self.infer_fixed(args, &[step], env, line)?;
                let key = self.freeze(&key, line)?;
                if !self.comparable(&key) {
                    return Err(self.err("JB2003", "sortedBy needs a Comparable key", line));
                }
                Ok(Ty::list(elem.clone()))
            }
            "join" => {
                if elem != &Ty::Text {
                    return Err(self.err("JB2003", "join is defined on List of Text", line));
                }
                self.infer_fixed(args, &[Ty::Text], env, line)?;
                Ok(Ty::Text)
            }
            "contains" => {
                self.infer_fixed(args, &[elem.clone()], env, line)?;
                Ok(Ty::Bool)
            }
            "at" => {
                self.infer_fixed(args, &[Ty::Int], env, line)?;
                Ok(Ty::maybe(elem.clone()))
            }
            "tryMap" => {
                if args.len() != 1 {
                    return Err(self.err("JB2003", "tryMap takes a transform", line));
                }
                let u = self.store.fresh();
                let e = self.store.fresh();
                let step = Ty::func(vec![elem.clone()], Ty::result(u.clone(), e.clone()));
                self.infer_fixed(args, &[step], env, line)?;
                let u = self.freeze(&u, line)?;
                let e = self.freeze(&e, line)?;
                Ok(Ty::result(Ty::list(u), e))
            }
            "scan" => {
                if args.len() != 2 {
                    return Err(self.err(
                        "JB2003",
                        "scan takes a start value and a step",
                        line,
                    ));
                }
                let acc = self.store.fresh();
                let start = self.infer_arg(&args[0], Some(&acc), env, line)?;
                self.store
                    .expect_ty(&start, &acc)
                    .map_err(|m| self.err("JB2003", m, line))?;
                let acc = self.store.resolve(&acc);
                let step = Ty::func(vec![acc.clone(), elem.clone()], acc.clone());
                let got = self.infer_arg(&args[1], Some(&step), env, line)?;
                self.store
                    .expect_ty(&got, &step)
                    .map_err(|m| self.err("JB2003", m, line))?;
                Ok(Ty::list(self.freeze(&acc, line)?))
            }
            _ => Err(self.err("JB2005", format!("unknown method {name} on List"), line)),
        }
    }

    fn infer_with(&mut self, n: &Node, env: &Env, line: u32) -> Result<Ty, FrontError> {
        let obj = self.infer_expr(&n.node("obj").unwrap(), None, env, line)?;
        let obj = self.store.resolve(&obj);
        let Ty::Named { name, args } = &obj else {
            return Err(self.err("JB2009", "with updates a record", line));
        };
        let nom = self
            .noms
            .get(name)
            .cloned()
            .ok_or_else(|| self.err("JB2005", format!("unknown type {name}"), line))?;
        let TypeBody::Record { fields } = &nom.def.body else {
            return Err(self.err("JB2009", "with updates a record", line));
        };
        let params = nom.def.params.clone();
        let derived: Vec<String> = nom.derived.iter().map(|d| d.name.clone()).collect();
        for f in n.list("fields") {
            let label = f.str("name").unwrap_or_default();
            if derived.iter().any(|d| d == &label) {
                return Err(self.err(
                    "JB2009",
                    format!("{label} is derived and cannot be updated"),
                    line,
                ));
            }
            let Some((_, ty)) = fields.iter().find(|(n, _)| n == &label) else {
                return Err(self.err("JB2009", format!("unknown field {label}"), line));
            };
            let ty = subst_params(ty, &params, args);
            let got = self.infer_expr(&f.node("value").unwrap(), Some(&ty), env, line)?;
            self.store
                .expect_ty(&got, &ty)
                .map_err(|m| self.err("JB2003", m, line))?;
        }
        Ok(obj)
    }

    fn write_dump(&mut self) -> Result<(), FrontError> {
        let builtins = ["Role", "Axis", "Row", "Node"];
        for name in &self.type_order.clone() {
            if builtins.contains(&name.as_str()) {
                continue;
            }
            let Some(nom) = self.noms.get(name) else {
                continue;
            };
            let mut block = ty::fmt_typedef(&nom.def);
            if block.ends_with('\n') {
                block.pop();
            }
            let derived: Vec<(String, Ty)> = nom
                .derived
                .iter()
                .map(|d| (d.name.clone(), d.ty.clone()))
                .collect();
            self.dump.push(block);
            for (n, t) in derived {
                let t = self.freeze(&t, 1)?;
                self.dump.push(format!("  let {n}: {}", fmt_ty(&t)));
            }
        }
        let fns = self.fns.clone();
        let lams = self.lams.clone();
        for f in &fns {
            for lam in lams
                .iter()
                .filter(|l| l.owner == f.name || l.name.starts_with(&format!("{}.lam", f.name)))
            {
                // printed with their owner below, once
                let _ = lam;
            }
            if f.derived.is_some() && f.owner.is_some() {
                let ps = f
                    .params
                    .iter()
                    .map(|(n, t)| format!("{n}: {}", fmt_ty(t)))
                    .collect::<Vec<_>>()
                    .join(", ");
                self.dump
                    .push(format!("fn {}({ps}) gives {}", f.name, fmt_ty(&f.ret)));
            }
        }
        for f in &fns {
            if f.owner.is_some() && !f.is_let {
                if f.derived.is_some() {
                    continue;
                }
                let ps = f
                    .params
                    .iter()
                    .map(|(n, t)| format!("{n}: {}", fmt_ty(t)))
                    .collect::<Vec<_>>()
                    .join(", ");
                self.dump
                    .push(format!("fn {}({ps}) gives {}", f.name, fmt_ty(&f.ret)));
            }
            for lam in lams.iter().filter(|l| l.owner == f.name) {
                let ps = lam
                    .params
                    .iter()
                    .map(|(n, t)| format!("{n}: {}", fmt_ty(t)))
                    .collect::<Vec<_>>()
                    .join(", ");
                self.dump
                    .push(format!("fn {}({ps}) gives {}", lam.name, fmt_ty(&lam.ret)));
            }
            if f.is_let {
                let short = f.name.trim_start_matches("let.");
                self.dump.push(format!("let {short}: {}", fmt_ty(&f.ret)));
            } else if f.owner.is_none() {
                let ps = f
                    .params
                    .iter()
                    .map(|(n, t)| format!("{n}: {}", fmt_ty(t)))
                    .collect::<Vec<_>>()
                    .join(", ");
                self.dump
                    .push(format!("fn {}({ps}) gives {}", f.name, fmt_ty(&f.ret)));
                for (n, t) in &f.locals {
                    self.dump.push(format!("  {n}: {}", fmt_ty(t)));
                }
            }
        }
        Ok(())
    }

    fn emit(&mut self) -> Result<Module, FrontError> {
        let mut types = ty::adapter_schema();
        if self.used_entry {
            types.push(entry_schema());
        }
        if self.used_indexed {
            types.push(ty::indexed_schema());
        }
        for name in &self.type_order.clone() {
            if let Some(nom) = self.noms.get(name) {
                if matches!(name.as_str(), "Role" | "Axis" | "Row" | "Node") {
                    continue;
                }
                types.push(nom.def.clone());
            }
        }
        let mut funcs = Vec::new();
        let lam_count = self.lams.len();
        for i in 0..lam_count {
            funcs.push(self.emit_lam(i)?);
        }
        let fn_count = self.fns.len();
        for i in 0..fn_count {
            funcs.push(self.emit_fn(i)?);
        }
        for d in self.dispatches.clone() {
            funcs.push(self.build_dispatch(&d)?);
        }
        Ok(Module {
            name: self.file.clone(),
            adapters: builtin_adapters(),
            types,
            funcs,
        })
    }

    fn emit_lam(&mut self, index: usize) -> Result<Func, FrontError> {
        let lam = self.lams[index].clone();
        let mut params = Vec::new();
        for (n, t) in &lam.captures {
            params.push((n.clone(), t.clone()));
        }
        for (n, t) in &lam.params {
            params.push((n.clone(), t.clone()));
        }
        let mut b = Builder::new(&self.file, params, lam.ret.clone());
        b.line = lam.line;
        let mut env = VEnv::new();
        let mut pi = 0u32;
        for (n, t) in lam.captures.iter().chain(lam.params.iter()) {
            env.insert(n, Value(pi), t.clone());
            pi += 1;
        }
        let flow = self.emit_expr(&mut b, &lam.body, &mut env)?;
        match flow {
            Flow::Value(v, ty) => {
                let v = self.coerce(&mut b, v, &ty, &lam.ret);
                if !b.sealed() {
                    b.term(Term::Return(v));
                }
            }
            Flow::Diverge => {}
        }
        let line = b.line;
        b.finish(lam.name, vec![], Span::new(&self.file, line))
            .map_err(|m| self.err("JB2003", m, 1))
    }

    fn emit_fn(&mut self, index: usize) -> Result<Func, FrontError> {
        let item = self.fns[index].clone();
        let mut b = Builder::new(&self.file, item.params.clone(), item.ret.clone());
        b.line = item.line;
        let mut env = VEnv::new();
        for (i, (n, t)) in item.params.iter().enumerate() {
            env.insert(n, Value(i as u32), t.clone());
        }
        if let Some(owner) = &item.owner {
            let self_v = Value(0);
            let self_ty = item.params[0].1.clone();
            self.emit_member_binds(&mut b, owner, self_v, &self_ty, &mut env, &item.name)?;
        }
        let flow = if let Some(expr) = &item.derived {
            self.emit_expr(&mut b, expr, &mut env)?
        } else {
            self.emit_stmts(&mut b, &item.body, &mut env)?
        };
        match flow {
            Flow::Value(v, ty) => {
                let v = self.coerce(&mut b, v, &ty, &item.ret);
                if !b.sealed() {
                    b.term(Term::Return(v));
                }
            }
            Flow::Diverge => {
                if !b.sealed() {
                    let msg = b.emit(Op::ConstText("missing result".into()), vec![], Ty::Text);
                    b.term(Term::Panic {
                        code: 5000,
                        message: Some(msg),
                        span: b.span_here(),
                    });
                }
            }
        }
        b.finish(
            item.name,
            item.type_params,
            Span::new(&self.file, item.line),
        )
        .map_err(|m| self.err("JB2003", m, item.line))
    }

    fn emit_member_binds(
        &mut self,
        b: &mut Builder,
        owner: &str,
        self_v: Value,
        self_ty: &Ty,
        env: &mut VEnv,
        _current: &str,
    ) -> Result<(), FrontError> {
        if self.emit_protocol_binds(b, owner, self_v, self_ty, env, _current) {
            return Ok(());
        }
        let Ty::Named { args, .. } = self_ty else {
            return Ok(());
        };
        let (params, fields) = {
            let nom = self.noms.get(owner).unwrap();
            let fields = match &nom.def.body {
                TypeBody::Record { fields } => fields.clone(),
                _ => vec![],
            };
            (nom.def.params.clone(), fields)
        };
        for (name, ty) in &fields {
            let ty = subst_params(ty, &params, args);
            let v = b.emit(
                Op::FieldGet { name: name.clone() },
                vec![self_v],
                ty.clone(),
            );
            env.insert(name, v, ty);
        }
        // Derived siblings stay as calls at the read. Calling them all here
        // makes area call name and name call area before either body runs.
        env.insert("self", self_v, self_ty.clone());
        Ok(())
    }

    fn coerce(&mut self, b: &mut Builder, v: Value, from: &Ty, to: &Ty) -> Value {
        if from == to || matches!(from, Ty::Never) {
            return v;
        }
        if let Ty::Or { ok, fail } = to {
            if from == ok.as_ref() {
                return b.emit(Op::OrSuccess, vec![v], to.clone());
            }
            if fail.is_none() && from == &Ty::Nothing {
                let _ = v;
                return b.emit(Op::OrNothing, vec![], to.clone());
            }
        }
        if to == &Ty::Text && show_as_text(from) {
            return b.emit(Op::Show, vec![v], Ty::Text);
        }
        if let (Ty::Named { name: from_name, .. }, Ty::Named { name: to_name, .. }) = (from, to) {
            if self.conforms_to(from_name, to_name) {
                return b.emit(
                    Op::EnumNew {
                        ty: to_name.clone(),
                        case: from_name.clone(),
                    },
                    vec![v],
                    to.clone(),
                );
            }
        }
        v
    }

    fn emit_stmts(
        &mut self,
        b: &mut Builder,
        stmts: &[Node],
        env: &mut VEnv,
    ) -> Result<Flow, FrontError> {
        let live: Vec<Node> = stmts
            .iter()
            .filter(|s| !matches!(s.k().as_str(), "blank" | "comment"))
            .cloned()
            .collect();
        if live.is_empty() {
            let v = b.emit(Op::ConstNothing, vec![], Ty::Nothing);
            return Ok(Flow::Value(v, Ty::Nothing));
        }
        let mut last = Flow::Value(Value(0), Ty::Nothing);
        for (i, s) in live.iter().enumerate() {
            if b.sealed() {
                return Ok(Flow::Diverge);
            }
            b.line = self.line_of(s, b.line);
            let is_last = i + 1 == live.len();
            last = self.emit_stmt(b, s, env, is_last)?;
            if matches!(last, Flow::Diverge) {
                return Ok(Flow::Diverge);
            }
        }
        Ok(last)
    }

    fn emit_stmt(
        &mut self,
        b: &mut Builder,
        n: &Node,
        env: &mut VEnv,
        is_last: bool,
    ) -> Result<Flow, FrontError> {
        match n.k().as_str() {
            "let" => {
                let flow = self.emit_expr(b, &n.node("value").unwrap(), env)?;
                let Flow::Value(v, ty) = flow else {
                    return Ok(Flow::Diverge);
                };
                env.insert(n.str("name").unwrap_or_default(), v, ty);
                if is_last {
                    let nval = b.emit(Op::ConstNothing, vec![], Ty::Nothing);
                    Ok(Flow::Value(nval, Ty::Nothing))
                } else {
                    Ok(Flow::Value(v, Ty::Nothing))
                }
            }
            "do" => {
                let flow = self.emit_expr(b, &n.node("expr").unwrap(), env)?;
                if is_last {
                    Ok(flow)
                } else {
                    Ok(Flow::Value(Value(0), Ty::Nothing))
                }
            }
            "if" => self.emit_if(b, n, env, is_last),
            "guard" => {
                self.emit_guard(b, n, env)?;
                if b.sealed() {
                    return Ok(Flow::Diverge);
                }
                if is_last {
                    let v = b.emit(Op::ConstNothing, vec![], Ty::Nothing);
                    Ok(Flow::Value(v, Ty::Nothing))
                } else {
                    Ok(Flow::Value(Value(0), Ty::Nothing))
                }
            }
            "for" => {
                self.emit_for(b, n, env)?;
                if b.sealed() {
                    return Ok(Flow::Diverge);
                }
                if is_last {
                    let v = b.emit(Op::ConstNothing, vec![], Ty::Nothing);
                    Ok(Flow::Value(v, Ty::Nothing))
                } else {
                    Ok(Flow::Value(Value(0), Ty::Nothing))
                }
            }
            "match" => self.emit_match(b, n, env, is_last),
            _ => Ok(Flow::Value(
                b.emit(Op::ConstNothing, vec![], Ty::Nothing),
                Ty::Nothing,
            )),
        }
    }

    fn emit_expr(&mut self, b: &mut Builder, n: &Node, env: &mut VEnv) -> Result<Flow, FrontError> {
        if b.sealed() {
            return Ok(Flow::Diverge);
        }
        b.line = self.line_of(n, b.line);
        let ty = self.node_ty(n);
        match n.k().as_str() {
            "int" => Ok(Flow::Value(
                b.emit(Op::ConstInt(n.int("v").unwrap_or(0)), vec![], Ty::Int),
                Ty::Int,
            )),
            "float" => {
                let bits = float_bits(&n.float("v").unwrap_or_else(|| "0.0".into()));
                Ok(Flow::Value(
                    b.emit(Op::ConstFloat(bits), vec![], Ty::Float),
                    Ty::Float,
                ))
            }
            "bool" => Ok(Flow::Value(
                b.emit(
                    Op::ConstBool(n.bool("v").unwrap_or(false)),
                    vec![],
                    Ty::Bool,
                ),
                Ty::Bool,
            )),
            "nothing" => Ok(Flow::Value(
                b.emit(Op::ConstNothing, vec![], Ty::Nothing),
                Ty::Nothing,
            )),
            "text" => self.emit_text(b, n, env),
            "name" => self.emit_name(b, n, env),
            "self" => self.emit_name_str(b, "self", env),
            "list" => self.emit_list(b, n, env, &ty),
            "lambda" => self.emit_lambda_ref(b, n),
            "neg" => {
                let Flow::Value(v, inner) = self.emit_expr(b, &n.node("x").unwrap(), env)? else {
                    return Ok(Flow::Diverge);
                };
                let op = if inner == Ty::Float {
                    Op::FloatNeg
                } else {
                    Op::IntNeg
                };
                if let Some(c) = n.int("_col") {
                    if c > 0 {
                        b.col = c as u32;
                    }
                }
                Ok(Flow::Value(b.emit(op, vec![v], inner.clone()), inner))
            }
            "not" => {
                let Flow::Value(v, _) = self.emit_expr(b, &n.node("x").unwrap(), env)? else {
                    return Ok(Flow::Diverge);
                };
                Ok(Flow::Value(b.emit(Op::Not, vec![v], Ty::Bool), Ty::Bool))
            }
            "fail" => {
                let Flow::Value(v, _) = self.emit_expr(b, &n.node("x").unwrap(), env)? else {
                    return Ok(Flow::Diverge);
                };
                let ret = b.ret.clone();
                let wrapped = b.emit(Op::OrFailure, vec![v], ret);
                b.term(Term::Return(wrapped));
                Ok(Flow::Diverge)
            }
            "try" => self.emit_try(b, n, env),
            "if" => self.emit_if(b, n, env, true),
            "match" => self.emit_match(b, n, env, true),
            "bin" => self.emit_bin(b, n, env),
            "member" => self.emit_member(b, n, env),
            "call" => self.emit_call(b, n, env),
            "index" => {
                let Flow::Value(obj, oty) = self.emit_expr(b, &n.node("obj").unwrap(), env)? else {
                    return Ok(Flow::Diverge);
                };
                let Flow::Value(idx, _) = self.emit_expr(b, &n.node("idx").unwrap(), env)? else {
                    return Ok(Flow::Diverge);
                };
                let Ty::List(elem) = oty else {
                    return Err(self.err("JB2003", "only a List can be indexed", b.line));
                };
                if let Some(c) = n.int("_col") {
                    if c > 0 {
                        b.col = c as u32;
                    }
                }
                Ok(Flow::Value(
                    b.emit(Op::ListGet, vec![obj, idx], *elem.clone()),
                    *elem,
                ))
            }
            "with" => self.emit_with(b, n, env),
            _ => Err(self.err("JB1001", format!("cannot lower {}", n.k()), b.line)),
        }
    }

    fn node_ty(&mut self, n: &Node) -> Ty {
        self.expr_ty
            .get(&n.ptr())
            .cloned()
            .map(|t| self.store.resolve(&t))
            .unwrap_or(Ty::Nothing)
    }

    fn emit_text(&mut self, b: &mut Builder, n: &Node, env: &mut VEnv) -> Result<Flow, FrontError> {
        let mut acc: Option<Value> = None;
        for p in n.list("parts") {
            let piece = if p.k() == "_str" {
                b.emit(
                    Op::ConstText(p.str("s").unwrap_or_default()),
                    vec![],
                    Ty::Text,
                )
            } else {
                let Flow::Value(v, ty) = self.emit_expr(b, &p, env)? else {
                    return Ok(Flow::Diverge);
                };
                if ty == Ty::Text {
                    v
                } else {
                    b.emit(Op::Show, vec![v], Ty::Text)
                }
            };
            acc = Some(match acc {
                None => piece,
                Some(prev) => b.emit(Op::TextConcat, vec![prev, piece], Ty::Text),
            });
        }
        let v = acc.unwrap_or_else(|| b.emit(Op::ConstText(String::new()), vec![], Ty::Text));
        Ok(Flow::Value(v, Ty::Text))
    }

    fn emit_name(&mut self, b: &mut Builder, n: &Node, env: &VEnv) -> Result<Flow, FrontError> {
        self.emit_name_str(b, &n.str("v").unwrap_or_default(), env)
    }

    fn emit_name_str(
        &mut self,
        b: &mut Builder,
        name: &str,
        env: &VEnv,
    ) -> Result<Flow, FrontError> {
        if let Some((v, ty)) = env.get(name) {
            return Ok(Flow::Value(v, ty));
        }
        if let Some(ty) = builtin_fn_ty(name) {
            return Ok(Flow::Value(
                b.emit(Op::FuncRef { name: name.into() }, vec![], ty.clone()),
                ty,
            ));
        }
        if let Some(f) = self.fns.iter().find(|f| f.name == name).cloned() {
            let ty = Ty::func(
                f.params.iter().map(|(_, t)| t.clone()).collect(),
                f.ret.clone(),
            );
            return Ok(Flow::Value(
                b.emit(Op::FuncRef { name: name.into() }, vec![], ty.clone()),
                ty,
            ));
        }
        if let Some(f) = self
            .fns
            .iter()
            .find(|f| f.is_let && f.name == format!("let.{name}"))
            .cloned()
        {
            let v = b.emit(Op::Call { func: f.name }, vec![], f.ret.clone());
            return Ok(Flow::Value(v, f.ret));
        }
        if let Some((recv, hit)) = self.unique_field_val(env, name) {
            let (v, ty) = self.emit_field_hit(b, recv, hit);
            return Ok(Flow::Value(v, ty));
        }
        Err(self.err("JB2005", format!("unknown name {name}"), b.line))
    }

    fn emit_list(
        &mut self,
        b: &mut Builder,
        n: &Node,
        env: &mut VEnv,
        ty: &Ty,
    ) -> Result<Flow, FrontError> {
        let Ty::List(elem) = ty else {
            return Err(self.err("JB2004", "this list has no element type", b.line));
        };
        let mut cur = b.emit(Op::ListEmpty, vec![], ty.clone());
        for item in n.list("items") {
            let Flow::Value(v, vty) = self.emit_expr(b, &item, env)? else {
                return Ok(Flow::Diverge);
            };
            let v = self.coerce(b, v, &vty, elem);
            cur = b.emit(Op::ListPush, vec![cur, v], ty.clone());
        }
        let _ = elem;
        Ok(Flow::Value(cur, ty.clone()))
    }

    fn emit_lambda_ref(&mut self, b: &mut Builder, n: &Node) -> Result<Flow, FrontError> {
        let lam = self
            .lams
            .iter()
            .find(|l| l.ptr == n.ptr())
            .cloned()
            .ok_or_else(|| self.err("JB2003", "missing lambda", b.line))?;
        let ty = Ty::func(
            lam.params.iter().map(|(_, t)| t.clone()).collect(),
            lam.ret.clone(),
        );
        Ok(Flow::Value(
            b.emit(Op::FuncRef { name: lam.name }, vec![], ty.clone()),
            ty,
        ))
    }

    fn emit_try(&mut self, b: &mut Builder, n: &Node, env: &mut VEnv) -> Result<Flow, FrontError> {
        let Flow::Value(v, ty) = self.emit_expr(b, &n.node("x").unwrap(), env)? else {
            return Ok(Flow::Diverge);
        };
        let Ty::Or { ok, fail } = &ty else {
            return Err(self.err("JB2018", "`try` needs an or-type", b.line));
        };
        let ok_ty = ok.as_ref().clone();
        let is_ok = b.emit(Op::OrIsSuccess, vec![v], Ty::Bool);
        let (merge, params) = b.add_block(&[ok_ty.clone()]);
        let ok_b = b.add_block(&[]).0;
        let bad_b = b.add_block(&[]).0;
        b.term(Term::Branch {
            cond: is_ok,
            then_b: ok_b,
            else_b: bad_b,
        });
        b.switch(ok_b);
        let payload = b.emit(Op::OrSuccessValue, vec![v], ok_ty.clone());
        b.term(Term::Jump {
            target: merge,
            args: vec![payload],
        });
        b.switch(bad_b);
        let ret = b.ret.clone();
        let returned = if fail.is_none() {
            b.emit(Op::OrNothing, vec![], ret)
        } else {
            let err = b.emit(
                Op::OrFailureValue,
                vec![v],
                fail.clone().unwrap().as_ref().clone(),
            );
            b.emit(Op::OrFailure, vec![err], ret)
        };
        b.term(Term::Return(returned));
        b.switch(merge);
        Ok(Flow::Value(params[0], ok_ty))
    }

    fn emit_bin(&mut self, b: &mut Builder, n: &Node, env: &mut VEnv) -> Result<Flow, FrontError> {
        let op = n.str("op").unwrap_or_default();
        let lnode = n.node("l").unwrap();
        let rnode = n.node("r").unwrap();
        if op == "and" || op == "or" {
            return self.emit_logic(b, &op, &lnode, &rnode, env);
        }
        if op == "orelse" {
            let result_ty = self.node_ty(n);
            return self.emit_orelse(b, &lnode, &rnode, env, &result_ty);
        }
        if matches!(op.as_str(), "eq" | "ne")
            && (is_nothing_node(&lnode) || is_nothing_node(&rnode))
        {
            let (name_node, flipped_nothing_on_left) = if is_nothing_node(&rnode) {
                (&lnode, false)
            } else {
                (&rnode, true)
            };
            let _ = flipped_nothing_on_left;
            let Flow::Value(v, ty) = self.emit_expr(b, name_node, env)? else {
                return Ok(Flow::Diverge);
            };
            if matches!(ty, Ty::Or { fail: None, .. }) {
                let mut flag = b.emit(Op::OrIsSuccess, vec![v], Ty::Bool);
                if op == "eq" {
                    flag = b.emit(Op::Not, vec![flag], Ty::Bool);
                }
                return Ok(Flow::Value(flag, Ty::Bool));
            }
        }
        let Flow::Value(lv, lt) = self.emit_expr(b, &lnode, env)? else {
            return Ok(Flow::Diverge);
        };
        let Flow::Value(rv, rt) = self.emit_expr(b, &rnode, env)? else {
            return Ok(Flow::Diverge);
        };
        let (op, ty) = match (op.as_str(), &lt, &rt) {
            ("add", Ty::Int, Ty::Int) => (Op::IntAdd, Ty::Int),
            ("sub", Ty::Int, Ty::Int) => (Op::IntSub, Ty::Int),
            ("mul", Ty::Int, Ty::Int) => (Op::IntMul, Ty::Int),
            ("div", Ty::Int, Ty::Int) => (Op::IntDiv, Ty::Int),
            ("mod", Ty::Int, Ty::Int) => (Op::IntMod, Ty::Int),
            ("add", Ty::Float, Ty::Float) => (Op::FloatAdd, Ty::Float),
            ("sub", Ty::Float, Ty::Float) => (Op::FloatSub, Ty::Float),
            ("mul", Ty::Float, Ty::Float) => (Op::FloatMul, Ty::Float),
            ("div", Ty::Float, Ty::Float) => (Op::FloatDiv, Ty::Float),
            ("mod", Ty::Float, Ty::Float) => (Op::FloatMod, Ty::Float),
            ("add", Ty::Text, _) if show_as_text(&rt) => {
                let shown = b.emit(Op::Show, vec![rv], Ty::Text);
                let v = b.emit(Op::TextConcat, vec![lv, shown], Ty::Text);
                return Ok(Flow::Value(v, Ty::Text));
            }
            ("add", _, Ty::Text) if show_as_text(&lt) => {
                let shown = b.emit(Op::Show, vec![lv], Ty::Text);
                let v = b.emit(Op::TextConcat, vec![shown, rv], Ty::Text);
                return Ok(Flow::Value(v, Ty::Text));
            }
            ("add", Ty::Text, Ty::Text) => (Op::TextConcat, Ty::Text),
            ("add", Ty::List(_), Ty::List(_)) => (Op::ListConcat, lt.clone()),
            ("eq", _, _) if self.comparable(&lt) && matches!(lt, Ty::Named { .. }) => {
                return self.emit_tag_cmp(b, lv, rv, Op::CmpEq);
            }
            ("ne", _, _) if self.comparable(&lt) && matches!(lt, Ty::Named { .. }) => {
                return self.emit_tag_cmp(b, lv, rv, Op::CmpNe);
            }
            ("lt", _, _) if self.comparable(&lt) && matches!(lt, Ty::Named { .. }) => {
                return self.emit_tag_cmp(b, lv, rv, Op::CmpLt);
            }
            ("le", _, _) if self.comparable(&lt) && matches!(lt, Ty::Named { .. }) => {
                return self.emit_tag_cmp(b, lv, rv, Op::CmpLe);
            }
            ("gt", _, _) if self.comparable(&lt) && matches!(lt, Ty::Named { .. }) => {
                return self.emit_tag_cmp(b, lv, rv, Op::CmpGt);
            }
            ("ge", _, _) if self.comparable(&lt) && matches!(lt, Ty::Named { .. }) => {
                return self.emit_tag_cmp(b, lv, rv, Op::CmpGe);
            }
            ("eq", _, _) => (Op::CmpEq, Ty::Bool),
            ("ne", _, _) => (Op::CmpNe, Ty::Bool),
            ("lt", _, _) => (Op::CmpLt, Ty::Bool),
            ("le", _, _) => (Op::CmpLe, Ty::Bool),
            ("gt", _, _) => (Op::CmpGt, Ty::Bool),
            ("ge", _, _) => (Op::CmpGe, Ty::Bool),
            _ => return Err(self.err("JB2003", "cannot lower this operator", b.line)),
        };
        if let Some(c) = n.int("_col") {
            if c > 0 {
                b.col = c as u32;
            }
        }
        Ok(Flow::Value(b.emit(op, vec![lv, rv], ty.clone()), ty))
    }

    fn emit_tag_cmp(
        &mut self,
        b: &mut Builder,
        lv: Value,
        rv: Value,
        op: Op,
    ) -> Result<Flow, FrontError> {
        let lt = b.emit(Op::EnumTag, vec![lv], Ty::Int);
        let rt = b.emit(Op::EnumTag, vec![rv], Ty::Int);
        Ok(Flow::Value(b.emit(op, vec![lt, rt], Ty::Bool), Ty::Bool))
    }

    fn emit_logic(
        &mut self,
        b: &mut Builder,
        op: &str,
        left: &Node,
        right: &Node,
        env: &mut VEnv,
    ) -> Result<Flow, FrontError> {
        let Flow::Value(lv, _) = self.emit_expr(b, left, env)? else {
            return Ok(Flow::Diverge);
        };
        let (merge, params) = b.add_block(&[Ty::Bool]);
        let rhs_b = b.add_block(&[]).0;
        let skip_b = b.add_block(&[]).0;
        if op == "and" {
            b.term(Term::Branch {
                cond: lv,
                then_b: rhs_b,
                else_b: skip_b,
            });
        } else {
            b.term(Term::Branch {
                cond: lv,
                then_b: skip_b,
                else_b: rhs_b,
            });
        }
        b.switch(rhs_b);
        let mut renv = env.clone();
        if op == "and" {
            self.emit_apply_narrow(b, &narrows(left), &mut renv, true);
        }
        let Flow::Value(rv, _) = self.emit_expr(b, right, &mut renv)? else {
            if !b.sealed() {
                let c = b.emit(Op::ConstBool(false), vec![], Ty::Bool);
                b.term(Term::Jump {
                    target: merge,
                    args: vec![c],
                });
            }
            b.switch(skip_b);
            let c = b.emit(Op::ConstBool(op == "or"), vec![], Ty::Bool);
            b.term(Term::Jump {
                target: merge,
                args: vec![c],
            });
            b.switch(merge);
            return Ok(Flow::Value(params[0], Ty::Bool));
        };
        b.term(Term::Jump {
            target: merge,
            args: vec![rv],
        });
        b.switch(skip_b);
        let c = b.emit(Op::ConstBool(op == "or"), vec![], Ty::Bool);
        b.term(Term::Jump {
            target: merge,
            args: vec![c],
        });
        b.switch(merge);
        Ok(Flow::Value(params[0], Ty::Bool))
    }

    fn emit_orelse(
        &mut self,
        b: &mut Builder,
        left: &Node,
        right: &Node,
        env: &mut VEnv,
        result_ty: &Ty,
    ) -> Result<Flow, FrontError> {
        let Flow::Value(lv, lt) = self.emit_expr(b, left, env)? else {
            return Ok(Flow::Diverge);
        };
        let lty = self.store.resolve(&lt);
        let result_ty = result_ty.clone();
        let (merge, params) = b.add_block(&[result_ty.clone()]);
        let ok_b = b.add_block(&[]).0;
        let rhs_b = b.add_block(&[]).0;
        let is_ok = b.emit(Op::OrIsSuccess, vec![lv], Ty::Bool);
        b.term(Term::Branch {
            cond: is_ok,
            then_b: ok_b,
            else_b: rhs_b,
        });
        b.switch(ok_b);
        let passed = if result_ty == lty {
            lv
        } else if let Ty::Or { ok, .. } = &lty {
            let payload = b.emit(Op::OrSuccessValue, vec![lv], ok.as_ref().clone());
            self.coerce(b, payload, ok.as_ref(), &result_ty)
        } else {
            lv
        };
        b.term(Term::Jump {
            target: merge,
            args: vec![passed],
        });
        b.switch(rhs_b);
        match self.emit_expr(b, right, env)? {
            Flow::Value(rv, rt) => {
                let rv = self.coerce(b, rv, &rt, &result_ty);
                b.term(Term::Jump {
                    target: merge,
                    args: vec![rv],
                });
            }
            Flow::Diverge => {}
        }
        b.switch(merge);
        Ok(Flow::Value(params[0], result_ty))
    }

    fn emit_apply_narrow(
        &mut self,
        b: &mut Builder,
        narrows: &[Narrow],
        env: &mut VEnv,
        true_edge: bool,
    ) {
        for n in narrows {
            let Some((val, ty)) = env.get(&n.name) else {
                continue;
            };
            let Ty::Or { ok, fail: None } = &ty else {
                continue;
            };
            let bind_inner = if n.not_nothing { true_edge } else { !true_edge };
            if bind_inner {
                let payload = b.emit(Op::OrSuccessValue, vec![val], ok.as_ref().clone());
                env.insert(&n.name, payload, ok.as_ref().clone());
            } else if true_edge && !n.not_nothing {
                let nothing = b.emit(Op::ConstNothing, vec![], Ty::Nothing);
                env.insert(&n.name, nothing, Ty::Nothing);
            }
        }
    }

    fn emit_if(
        &mut self,
        b: &mut Builder,
        n: &Node,
        env: &mut VEnv,
        is_value: bool,
    ) -> Result<Flow, FrontError> {
        let branches = n.list("branches");
        let has_else = n.has("else");
        let result_ty = if is_value {
            self.node_ty(n)
        } else {
            Ty::Nothing
        };
        let (merge, params) = if is_value {
            let (id, ps) = b.add_block(&[result_ty.clone()]);
            (Some(id), ps)
        } else {
            let (id, _) = b.add_block(&[]);
            (Some(id), vec![])
        };
        let merge = merge.unwrap();
        for (i, br) in branches.iter().enumerate() {
            if b.sealed() {
                break;
            }
            let cond = br.node("cond").unwrap();
            let Flow::Value(cv, _) = self.emit_expr(b, &cond, env)? else {
                return Ok(Flow::Diverge);
            };
            let then_b = b.add_block(&[]).0;
            let else_b = b.add_block(&[]).0;
            b.term(Term::Branch {
                cond: cv,
                then_b,
                else_b,
            });
            b.switch(then_b);
            let mut then_env = env.clone();
            self.emit_apply_narrow(b, &narrows(&cond), &mut then_env, true);
            self.finish_branch(
                b,
                &br.list("body"),
                &mut then_env,
                merge,
                &params,
                is_value,
                &result_ty,
            )?;
            b.switch(else_b);
            let last = i + 1 == branches.len();
            if last && !has_else {
                if is_value {
                    let v = b.emit(Op::ConstNothing, vec![], result_ty.clone());
                    b.term(Term::Jump {
                        target: merge,
                        args: vec![v],
                    });
                } else {
                    b.term(Term::Jump {
                        target: merge,
                        args: vec![],
                    });
                }
                b.switch(merge);
            } else if last && has_else {
                let mut else_env = env.clone();
                if branches.len() == 1 {
                    self.emit_apply_narrow(b, &narrows(&cond), &mut else_env, false);
                }
                self.finish_branch(
                    b,
                    &n.list("else"),
                    &mut else_env,
                    merge,
                    &params,
                    is_value,
                    &result_ty,
                )?;
                b.switch(merge);
            } else {
                // else_b continues the chain. env stays the outer env.
                // switch stays on else_b, which is the next condition's block.
            }
        }
        if !b.sealed() && b.cur == merge.0 as usize {
            // already there
        }
        if is_value {
            Ok(Flow::Value(params[0], result_ty))
        } else {
            Ok(Flow::Value(Value(0), Ty::Nothing))
        }
    }

    fn finish_branch(
        &mut self,
        b: &mut Builder,
        body: &[Node],
        env: &mut VEnv,
        merge: BlockId,
        params: &[Value],
        is_value: bool,
        result_ty: &Ty,
    ) -> Result<(), FrontError> {
        match self.emit_stmts(b, body, env)? {
            Flow::Value(v, ty) => {
                if b.sealed() {
                    return Ok(());
                }
                if is_value {
                    let v = self.coerce(b, v, &ty, result_ty);
                    b.term(Term::Jump {
                        target: merge,
                        args: vec![v],
                    });
                } else {
                    let _ = params;
                    b.term(Term::Jump {
                        target: merge,
                        args: vec![],
                    });
                }
            }
            Flow::Diverge => {}
        }
        Ok(())
    }

    fn emit_guard(&mut self, b: &mut Builder, n: &Node, env: &mut VEnv) -> Result<(), FrontError> {
        let cond = n.node("cond").unwrap();
        let Flow::Value(cv, _) = self.emit_expr(b, &cond, env)? else {
            return Ok(());
        };
        let ok_b = b.add_block(&[]).0;
        let else_b = b.add_block(&[]).0;
        b.term(Term::Branch {
            cond: cv,
            then_b: ok_b,
            else_b,
        });
        b.switch(else_b);
        match self.emit_expr(b, &n.node("else").unwrap(), env)? {
            Flow::Value(v, ty) => {
                let v = self.coerce(b, v, &ty, &b.ret.clone());
                b.term(Term::Return(v));
            }
            Flow::Diverge => {}
        }
        b.switch(ok_b);
        self.emit_apply_narrow(b, &narrows(&cond), env, true);
        Ok(())
    }

    fn emit_for(&mut self, b: &mut Builder, n: &Node, env: &mut VEnv) -> Result<(), FrontError> {
        let Flow::Value(list, lty) = self.emit_expr(b, &n.node("iter").unwrap(), env)? else {
            return Ok(());
        };
        let Ty::List(elem) = lty else {
            return Err(self.err("JB2003", "for each walks a List", b.line));
        };
        let len = b.emit(Op::ListLen, vec![list], Ty::Int);
        let zero = b.emit(Op::ConstInt(0), vec![], Ty::Int);
        let (head, hparams) = b.add_block(&[Ty::Int]);
        let body = b.add_block(&[]).0;
        let after = b.add_block(&[]).0;
        b.term(Term::Jump {
            target: head,
            args: vec![zero],
        });
        b.switch(head);
        let idx = hparams[0];
        let cond = b.emit(Op::CmpLt, vec![idx, len], Ty::Bool);
        b.term(Term::Branch {
            cond,
            then_b: body,
            else_b: after,
        });
        b.switch(body);
        let item = b.emit(Op::ListGet, vec![list, idx], *elem.clone());
        let mut body_env = env.clone();
        body_env.insert(n.str("var").unwrap_or_default(), item, *elem);
        let _ = self.emit_stmts(b, &n.list("body"), &mut body_env)?;
        if !b.sealed() {
            let one = b.emit(Op::ConstInt(1), vec![], Ty::Int);
            let next = b.emit(Op::IntAdd, vec![idx, one], Ty::Int);
            b.term(Term::Jump {
                target: head,
                args: vec![next],
            });
        }
        b.switch(after);
        Ok(())
    }

    fn emit_match(
        &mut self,
        b: &mut Builder,
        n: &Node,
        env: &mut VEnv,
        is_value: bool,
    ) -> Result<Flow, FrontError> {
        let subject_node = n.node("subject").unwrap();
        let Flow::Value(sub, sty) = self.emit_expr(b, &subject_node, env)? else {
            return Ok(Flow::Diverge);
        };
        if !is_value && self.open_maybe_shape(n, &sty) {
            return self.emit_open_maybe(b, n, env, sub, &sty);
        }
        let result_ty = if is_value {
            self.node_ty(n)
        } else {
            Ty::Nothing
        };
        let (merge, params) = if is_value {
            b.add_block(&[result_ty.clone()])
        } else {
            let (id, _) = b.add_block(&[]);
            (id, vec![])
        };
        let arms: Vec<Node> = n
            .list("arms")
            .into_iter()
            .filter(|a| !matches!(a.k().as_str(), "blank" | "comment"))
            .collect();
        for (i, arm) in arms.iter().enumerate() {
            if b.sealed() {
                break;
            }
            let pat = arm.node("pattern").unwrap();
            let last = i + 1 == arms.len();
            let (ok_b, rest_b) = if last || pat.k() == "pwild" {
                (b.add_block(&[]).0, None)
            } else {
                (b.add_block(&[]).0, Some(b.add_block(&[]).0))
            };
            if let Some(rest) = rest_b {
                let cond = self.emit_pat_test(b, &pat, sub, &sty)?;
                b.term(Term::Branch {
                    cond,
                    then_b: ok_b,
                    else_b: rest,
                });
            } else if !b.sealed() {
                b.term(Term::Jump {
                    target: ok_b,
                    args: vec![],
                });
            }
            b.switch(ok_b);
            let mut aenv = env.clone();
            self.emit_pat_bind(b, &pat, sub, &sty, &mut aenv)?;
            let body_flow = if let Some(v) = arm.node("value") {
                self.emit_expr(b, &v, &mut aenv)?
            } else {
                self.emit_stmts(b, &arm.list("block"), &mut aenv)?
            };
            if let Flow::Value(v, ty) = body_flow {
                if !b.sealed() {
                    if is_value {
                        let v = self.coerce(b, v, &ty, &result_ty);
                        b.term(Term::Jump {
                            target: merge,
                            args: vec![v],
                        });
                    } else {
                        b.term(Term::Jump {
                            target: merge,
                            args: vec![],
                        });
                    }
                }
            }
            if let Some(rest) = rest_b {
                b.switch(rest);
            }
        }
        if !b.sealed() {
            let args = if is_value {
                vec![b.emit(Op::ConstNothing, vec![], result_ty.clone())]
            } else {
                vec![]
            };
            b.term(Term::Jump {
                target: merge,
                args,
            });
        }
        b.switch(merge);
        if is_value {
            Ok(Flow::Value(params[0], result_ty))
        } else {
            Ok(Flow::Value(
                b.emit(Op::ConstNothing, vec![], Ty::Nothing),
                Ty::Nothing,
            ))
        }
    }

    fn emit_pat_test(
        &mut self,
        b: &mut Builder,
        pat: &Node,
        sub: Value,
        sty: &Ty,
    ) -> Result<Value, FrontError> {
        match pat.k().as_str() {
            "pwild" => Ok(b.emit(Op::ConstBool(true), vec![], Ty::Bool)),
            "pnothing" => {
                let ok = b.emit(Op::OrIsSuccess, vec![sub], Ty::Bool);
                Ok(b.emit(Op::Not, vec![ok], Ty::Bool))
            }
            "plit" => {
                let mut empty = VEnv::new();
                let Flow::Value(lit, _) =
                    self.emit_expr(b, &pat.node("value").unwrap(), &mut empty)?
                else {
                    return Ok(b.emit(Op::ConstBool(false), vec![], Ty::Bool));
                };
                Ok(b.emit(Op::CmpEq, vec![sub, lit], Ty::Bool))
            }
            "pcase" => {
                let name = pat.str("name").unwrap_or_default();
                if matches!(sty, Ty::Or { .. }) && (name == "ok" || name == "failed") {
                    let ok = b.emit(Op::OrIsSuccess, vec![sub], Ty::Bool);
                    if name == "ok" {
                        Ok(ok)
                    } else {
                        Ok(b.emit(Op::Not, vec![ok], Ty::Bool))
                    }
                } else if matches!(sty, Ty::Or { fail: None, .. }) {
                    Ok(b.emit(Op::OrIsSuccess, vec![sub], Ty::Bool))
                } else if let Ty::Named { name: tyname, .. } = sty {
                    let index = self.case_index(tyname, &name).unwrap_or(0);
                    let tag = b.emit(Op::EnumTag, vec![sub], Ty::Int);
                    let want = b.emit(Op::ConstInt(index as i64), vec![], Ty::Int);
                    Ok(b.emit(Op::CmpEq, vec![tag, want], Ty::Bool))
                } else {
                    Ok(b.emit(Op::ConstBool(true), vec![], Ty::Bool))
                }
            }
            _ => Ok(b.emit(Op::ConstBool(true), vec![], Ty::Bool)),
        }
    }

    fn emit_pat_bind(
        &mut self,
        b: &mut Builder,
        pat: &Node,
        sub: Value,
        sty: &Ty,
        env: &mut VEnv,
    ) -> Result<(), FrontError> {
        if pat.k() != "pcase" {
            return Ok(());
        }
        let name = pat.str("name").unwrap_or_default();
        let binders = pat.strs("binders");
        if let Ty::Or { ok, fail } = sty {
            if name == "ok" && binders.len() == 1 && binders[0] != "_" {
                let v = b.emit(Op::OrSuccessValue, vec![sub], ok.as_ref().clone());
                env.insert(&binders[0], v, ok.as_ref().clone());
            } else if name == "failed" {
                if let (Some(err), Some(binder)) = (fail, binders.first()) {
                    if binder != "_" {
                        let v = b.emit(Op::OrFailureValue, vec![sub], err.as_ref().clone());
                        env.insert(binder, v, err.as_ref().clone());
                    }
                }
            } else if fail.is_none() && binders.is_empty() {
                let v = b.emit(Op::OrSuccessValue, vec![sub], ok.as_ref().clone());
                env.insert(name, v, ok.as_ref().clone());
            }
            return Ok(());
        }
        if let Ty::Named { name: tyname, args } = sty {
            if self.case_index(tyname, &name).is_some() {
                let fields = self.case_fields(tyname, &name, args);
                for (i, (fname, fty)) in fields.iter().enumerate() {
                    if binders.get(i).is_none_or(|s| s == "_") {
                        continue;
                    }
                    let v = b.emit(
                        Op::EnumField {
                            case: name.clone(),
                            name: fname.clone(),
                        },
                        vec![sub],
                        fty.clone(),
                    );
                    env.insert(&binders[i], v, fty.clone());
                }
                return Ok(());
            }
        }
        if binders.is_empty() {
            env.insert(name, sub, sty.clone());
        }
        Ok(())
    }

    fn case_index(&self, tyname: &str, case: &str) -> Option<usize> {
        let nom = self.noms.get(tyname)?;
        let TypeBody::Enum { cases } = &nom.def.body else {
            return None;
        };
        cases.iter().position(|c| c.name == case)
    }

    fn case_fields(&self, tyname: &str, case: &str, args: &[Ty]) -> Vec<(String, Ty)> {
        let Some(nom) = self.noms.get(tyname) else {
            return vec![];
        };
        let TypeBody::Enum { cases } = &nom.def.body else {
            return vec![];
        };
        let Some(case) = cases.iter().find(|c| c.name == case) else {
            return vec![];
        };
        let params = nom.def.params.clone();
        case.fields
            .iter()
            .map(|(n, t)| (n.clone(), subst_params(t, &params, args)))
            .collect()
    }

    fn emit_member(
        &mut self,
        b: &mut Builder,
        n: &Node,
        env: &mut VEnv,
    ) -> Result<Flow, FrontError> {
        let obj = n.node("obj").unwrap();
        let name = n.str("name").unwrap_or_default();
        let ty = self.node_ty(n);
        if obj.k() == "tref" {
            let tyname = obj.str("v").unwrap_or_default();
            if name == "empty" && tyname == "Map" {
                return Ok(Flow::Value(b.emit(Op::MapEmpty, vec![], ty.clone()), ty));
            }
            if name == "empty" && tyname == "Set" {
                return Ok(Flow::Value(b.emit(Op::SetEmpty, vec![], ty.clone()), ty));
            }
            if tyname == "Float" && name == "pi" {
                let bits = std::f64::consts::PI.to_bits();
                return Ok(Flow::Value(
                    b.emit(Op::ConstFloat(bits), vec![], Ty::Float),
                    Ty::Float,
                ));
            }
            if let Some(index) = self.case_index(&tyname, &name) {
                let _ = index;
                if let Ty::Func { .. } = &ty {
                    return Ok(Flow::Value(
                        b.emit(
                            Op::FuncRef {
                                name: format!("{tyname}.{name}"),
                            },
                            vec![],
                            ty.clone(),
                        ),
                        ty,
                    ));
                }
                return Ok(Flow::Value(
                    b.emit(
                        Op::EnumNew {
                            ty: tyname,
                            case: name,
                        },
                        vec![],
                        ty.clone(),
                    ),
                    ty,
                ));
            }
            return Err(self.err("JB2005", format!("unknown name {tyname}.{name}"), b.line));
        }
        let Flow::Value(recv, rty) = self.emit_expr(b, &obj, env)? else {
            return Ok(Flow::Diverge);
        };
        if let Ty::Or { ok, fail: None } = &rty {
            if name != "isNothing" && name != "description" {
                return self.emit_maybe_member(b, recv, ok.as_ref().clone(), name, ty);
            }
        }
        self.emit_loaded_member(b, recv, rty, name, ty)
    }

    fn emit_loaded_member(
        &mut self,
        b: &mut Builder,
        recv: Value,
        rty: Ty,
        name: String,
        ty: Ty,
    ) -> Result<Flow, FrontError> {
        let op = match (&rty, name.as_str()) {
            (Ty::Text, "words") => Op::TextWords,
            (Ty::Text, "count") => {
                return Ok(Flow::Value(
                    b.emit(
                        Op::Call {
                            func: "Text.count".into(),
                        },
                        vec![recv],
                        Ty::Int,
                    ),
                    Ty::Int,
                ));
            }
            (Ty::Text, "trimmed") => {
                return Ok(Flow::Value(
                    b.emit(
                        Op::Call {
                            func: "Text.trimmed".into(),
                        },
                        vec![recv],
                        Ty::Text,
                    ),
                    Ty::Text,
                ));
            }
            (Ty::Text, "lines") => {
                return Ok(Flow::Value(
                    b.emit(
                        Op::Call {
                            func: "Text.lines".into(),
                        },
                        vec![recv],
                        ty.clone(),
                    ),
                    ty,
                ));
            }
            (Ty::List(_), "indexed") => {
                return Ok(Flow::Value(
                    b.emit(
                        Op::Call {
                            func: "List.indexed".into(),
                        },
                        vec![recv],
                        ty.clone(),
                    ),
                    ty,
                ));
            }
            (Ty::List(_), "count") => Op::ListLen,
            (Ty::Map(_, _), "count") => Op::MapLen,
            (Ty::Set(_), "count") => Op::SetLen,
            (Ty::Map(_, _), "keys") => Op::MapKeys,
            (Ty::Map(_, _), "values") => Op::MapValues,
            (Ty::Map(_, _), "entries") => Op::MapEntries,
            (Ty::Set(_), "items") => Op::SetItems,
            (Ty::Named { .. }, _) => {
                if let Ty::Named { name: tyname, .. } = &rty {
                    let (is_field, is_derived) = self
                        .noms
                        .get(tyname)
                        .map(|nom| {
                            let is_field = match &nom.def.body {
                                TypeBody::Record { fields } => {
                                    fields.iter().any(|(n, _)| n == &name)
                                }
                                _ => false,
                            };
                            let is_derived = nom.derived.iter().any(|d| d.name == name);
                            (is_field, is_derived)
                        })
                        .unwrap_or((false, false));
                    if self.protocol_field(tyname, &name) {
                        return Ok(Flow::Value(
                            b.emit(
                                Op::Call {
                                    func: format!("{tyname}.{name}"),
                                },
                                vec![recv],
                                ty.clone(),
                            ),
                            ty,
                        ));
                    }
                    if is_field {
                        return Ok(Flow::Value(
                            b.emit(Op::FieldGet { name: name.clone() }, vec![recv], ty.clone()),
                            ty,
                        ));
                    }
                    if is_derived {
                        let fname = format!("{tyname}.{name}");
                        return Ok(Flow::Value(
                            b.emit(Op::Call { func: fname }, vec![recv], ty.clone()),
                            ty,
                        ));
                    }
                }
                if name == "description" {
                    Op::Show
                } else {
                    return Ok(Flow::Value(
                        b.emit(
                            Op::Call {
                                func: format!("rt.{name}"),
                            },
                            vec![recv],
                            ty.clone(),
                        ),
                        ty,
                    ));
                }
            }
            _ if name == "description" => Op::Show,
            _ => Op::Show,
        };
        // isEmpty is a compare of len and zero. Count already handled.
        if name == "isEmpty" {
            if matches!(rty, Ty::Text) {
                return Ok(Flow::Value(
                    b.emit(
                        Op::Call {
                            func: "Text.isEmpty".into(),
                        },
                        vec![recv],
                        Ty::Bool,
                    ),
                    Ty::Bool,
                ));
            }
            let len_op = match &rty {
                Ty::Map(_, _) => Op::MapLen,
                Ty::Set(_) => Op::SetLen,
                _ => Op::ListLen,
            };
            let len = b.emit(len_op, vec![recv], Ty::Int);
            let zero = b.emit(Op::ConstInt(0), vec![], Ty::Int);
            return Ok(Flow::Value(
                b.emit(Op::CmpEq, vec![len, zero], Ty::Bool),
                Ty::Bool,
            ));
        }
        if name == "first" || name == "last" {
            let Ty::List(elem) = &rty else {
                return Err(self.err("JB2003", "first needs a List", b.line));
            };
            let len = b.emit(Op::ListLen, vec![recv], Ty::Int);
            let zero = b.emit(Op::ConstInt(0), vec![], Ty::Int);
            let empty = b.emit(Op::CmpEq, vec![len, zero], Ty::Bool);
            let (merge, params) = b.add_block(&[ty.clone()]);
            let some_b = b.add_block(&[]).0;
            let none_b = b.add_block(&[]).0;
            b.term(Term::Branch {
                cond: empty,
                then_b: none_b,
                else_b: some_b,
            });
            b.switch(some_b);
            let idx = if name == "first" {
                zero
            } else {
                let one = b.emit(Op::ConstInt(1), vec![], Ty::Int);
                b.emit(Op::IntSub, vec![len, one], Ty::Int)
            };
            let item = b.emit(Op::ListGet, vec![recv, idx], elem.as_ref().clone());
            let some = b.emit(Op::OrSuccess, vec![item], ty.clone());
            b.term(Term::Jump {
                target: merge,
                args: vec![some],
            });
            b.switch(none_b);
            let none = b.emit(Op::OrNothing, vec![], ty.clone());
            b.term(Term::Jump {
                target: merge,
                args: vec![none],
            });
            b.switch(merge);
            return Ok(Flow::Value(params[0], ty));
        }
        if name != "description" && matches!(op, Op::Show) {
            return Ok(Flow::Value(
                b.emit(
                    Op::Call {
                        func: format!("rt.{name}"),
                    },
                    vec![recv],
                    ty.clone(),
                ),
                ty,
            ));
        }
        Ok(Flow::Value(b.emit(op, vec![recv], ty.clone()), ty))
    }

    fn emit_call(&mut self, b: &mut Builder, n: &Node, env: &mut VEnv) -> Result<Flow, FrontError> {
        let callee = n.node("fn").unwrap();
        let args = n.list("args");
        let ty = self.node_ty(n);
        if callee.k() == "name" {
            let name = callee.str("v").unwrap_or_default();
            if name == "print" {
                let Flow::Value(v, _) = self.emit_arg(b, &args[0], env)? else {
                    return Ok(Flow::Diverge);
                };
                return Ok(Flow::Value(
                    b.emit(Op::Print, vec![v], Ty::Nothing),
                    Ty::Nothing,
                ));
            }
            if name == "panic" {
                let Flow::Value(v, _) = self.emit_arg(b, &args[0], env)? else {
                    return Ok(Flow::Diverge);
                };
                if let Some(c) = callee.int("_col") {
                    if c > 0 {
                        b.col = c as u32;
                    }
                }
                b.term(Term::Panic {
                    code: 5000,
                    message: Some(v),
                    span: b.span_here(),
                });
                return Ok(Flow::Diverge);
            }
            let sig = self.fn_sig(&name);
            if sig.is_none() {
                if let Some((proto, method)) = self.unique_proto_method(&name) {
                    return self.emit_proto_call(b, &proto, &method, &args, env, &ty);
                }
            }
            let mut vals = Vec::new();
            for (i, a) in args.iter().enumerate() {
                let Flow::Value(v, vty) = self.emit_arg(b, a, env)? else {
                    return Ok(Flow::Diverge);
                };
                let v = if let Some((ps, _)) = &sig {
                    if let Some(p) = ps.get(i) {
                        self.coerce(b, v, &vty, p)
                    } else {
                        v
                    }
                } else {
                    v
                };
                vals.push(v);
            }
            if matches!(ty, Ty::Never) {
                let _ = b.emit(Op::Call { func: name }, vals, Ty::Nothing);
                b.term(Term::Panic {
                    code: 5000,
                    message: None,
                    span: b.span_here(),
                });
                return Ok(Flow::Diverge);
            }
            return Ok(Flow::Value(
                b.emit(Op::Call { func: name }, vals, ty.clone()),
                ty,
            ));
        }
        if callee.k() == "tref" {
            return self.emit_ctor(b, &callee.str("v").unwrap_or_default(), &args, env, &ty);
        }
        if callee.k() == "member" {
            let obj = callee.node("obj").unwrap();
            let name = callee.str("name").unwrap_or_default();
            if obj.k() == "tref" {
                return self.emit_type_call(
                    b,
                    &obj.str("v").unwrap_or_default(),
                    &name,
                    &args,
                    env,
                    &ty,
                );
            }
            let Flow::Value(recv, rty) = self.emit_expr(b, &obj, env)? else {
                return Ok(Flow::Diverge);
            };
            return self.emit_method(b, recv, &rty, &name, &args, env, &ty);
        }
        let Flow::Value(fun, fty) = self.emit_expr(b, &callee, env)? else {
            return Ok(Flow::Diverge);
        };
        let mut vals = vec![fun];
        for a in &args {
            let Flow::Value(v, _) = self.emit_arg(b, a, env)? else {
                return Ok(Flow::Diverge);
            };
            vals.push(v);
        }
        let _ = fty;
        Ok(Flow::Value(
            b.emit(
                Op::Call {
                    func: "value".into(),
                },
                vals,
                ty.clone(),
            ),
            ty,
        ))
    }

    fn emit_arg(
        &mut self,
        b: &mut Builder,
        arg: &Node,
        env: &mut VEnv,
    ) -> Result<Flow, FrontError> {
        self.emit_expr(b, &arg.node("value").unwrap(), env)
    }

    fn emit_ctor(
        &mut self,
        b: &mut Builder,
        tyname: &str,
        args: &[Node],
        env: &mut VEnv,
        ty: &Ty,
    ) -> Result<Flow, FrontError> {
        let fields = match self.noms.get(tyname).map(|n| n.def.body.clone()) {
            Some(TypeBody::Record { fields }) => fields,
            _ => return Err(self.err("JB2003", "not a record", b.line)),
        };
        let mut vals = Vec::new();
        for (name, _) in &fields {
            let arg = args
                .iter()
                .find(|a| a.str("label").as_deref() == Some(name.as_str()));
            let Some(arg) = arg else {
                return Err(self.err("JB2009", format!("missing field {name}"), b.line));
            };
            let Flow::Value(v, _) = self.emit_arg(b, arg, env)? else {
                return Ok(Flow::Diverge);
            };
            vals.push(v);
        }
        Ok(Flow::Value(
            b.emit(Op::RecordNew { ty: tyname.into() }, vals, ty.clone()),
            ty.clone(),
        ))
    }

    fn emit_type_call(
        &mut self,
        b: &mut Builder,
        tyname: &str,
        name: &str,
        args: &[Node],
        env: &mut VEnv,
        ty: &Ty,
    ) -> Result<Flow, FrontError> {
        if (tyname == "Int" || tyname == "Float") && name == "parse" {
            // Parsing is a runtime helper expressed as a call the backend owns.
            // The op stays a checked or-type constructor around a runtime call name that is
            // not a machine intrinsic: we use Call only for user functions, so parse lowers
            // as a method-shaped call.rt stand-in via Show? No. Use Call func "Int.parse".
            let Flow::Value(v, _) = self.emit_arg(b, &args[0], env)? else {
                return Ok(Flow::Diverge);
            };
            return Ok(Flow::Value(
                b.emit(
                    Op::Call {
                        func: format!("{tyname}.parse"),
                    },
                    vec![v],
                    ty.clone(),
                ),
                ty.clone(),
            ));
        }
        let fields = self.case_fields(
            tyname,
            name,
            match ty {
                Ty::Named { args, .. } => args,
                _ => &[],
            },
        );
        let mut vals = Vec::new();
        for (fname, _) in &fields {
            let arg = args
                .iter()
                .find(|a| a.str("label").as_deref() == Some(fname.as_str()));
            let Some(arg) = arg else {
                return Err(self.err("JB2003", format!("missing field {fname}"), b.line));
            };
            let Flow::Value(v, _) = self.emit_arg(b, arg, env)? else {
                return Ok(Flow::Diverge);
            };
            vals.push(v);
        }
        Ok(Flow::Value(
            b.emit(
                Op::EnumNew {
                    ty: tyname.into(),
                    case: name.into(),
                },
                vals,
                ty.clone(),
            ),
            ty.clone(),
        ))
    }

    fn emit_method(
        &mut self,
        b: &mut Builder,
        recv: Value,
        rty: &Ty,
        name: &str,
        args: &[Node],
        env: &mut VEnv,
        ty: &Ty,
    ) -> Result<Flow, FrontError> {
        let mut vals = vec![recv];
        let mut cap_vals = Vec::new();
        for (i, a) in args.iter().enumerate() {
            let value = a.node("value").unwrap();
            if value.k() == "lambda" {
                let Flow::Value(v, _) = self.emit_expr(b, &value, env)? else {
                    return Ok(Flow::Diverge);
                };
                vals.push(v);
                if let Some(lam) = self.lams.iter().find(|l| l.ptr == value.ptr()).cloned() {
                    for (cn, _) in &lam.captures {
                        let (cv, _) = env.get(cn).ok_or_else(|| {
                            self.err("JB2005", format!("unknown name {cn}"), b.line)
                        })?;
                        cap_vals.push(cv);
                    }
                }
            } else {
                let Flow::Value(v, _) = self.emit_expr(b, &value, env)? else {
                    return Ok(Flow::Diverge);
                };
                vals.push(v);
            }
            let _ = i;
        }
        vals.extend(cap_vals);
        let op = match (rty, name) {
            (Ty::List(_), "reduce") => Op::ListReduce,
            (Ty::List(_), "filter") => Op::ListFilter,
            (Ty::List(_), "map") => Op::ListMap,
            (Ty::List(_), "sortedBy") => Op::ListSortedBy,
            (Ty::List(_), "join") => Op::ListJoin,
            (Ty::Map(_, _), "set") => Op::MapSet,
            (Ty::Map(_, _), "get") => Op::MapGet,
            (Ty::Map(_, _), "remove") => Op::MapRemove,
            (Ty::Map(_, _), "contains") => Op::MapContains,
            (Ty::Set(_), "add") => Op::SetAdd,
            (Ty::Set(_), "remove") => Op::SetRemove,
            (Ty::Set(_), "contains") => Op::SetContains,
            (Ty::Named { name: tyname, .. }, _) => {
                return Ok(Flow::Value(
                    b.emit(
                        Op::Call {
                            func: format!("{tyname}.{name}"),
                        },
                        vals,
                        ty.clone(),
                    ),
                    ty.clone(),
                ));
            }
            _ => {
                return Ok(Flow::Value(
                    b.emit(Op::Call { func: name.into() }, vals, ty.clone()),
                    ty.clone(),
                ));
            }
        };
        Ok(Flow::Value(b.emit(op, vals, ty.clone()), ty.clone()))
    }

    fn emit_with(&mut self, b: &mut Builder, n: &Node, env: &mut VEnv) -> Result<Flow, FrontError> {
        let Flow::Value(mut cur, ty) = self.emit_expr(b, &n.node("obj").unwrap(), env)? else {
            return Ok(Flow::Diverge);
        };
        for f in n.list("fields") {
            let name = f.str("name").unwrap_or_default();
            let Flow::Value(v, _) = self.emit_expr(b, &f.node("value").unwrap(), env)? else {
                return Ok(Flow::Diverge);
            };
            cur = b.emit(Op::RecordWith { field: name }, vec![cur, v], ty.clone());
        }
        Ok(Flow::Value(cur, ty))
    }
}

fn apply_nom(def: &TypeDef, args: &[Ty]) -> Ty {
    Ty::named(
        &def.name,
        if def.params.is_empty() {
            vec![]
        } else {
            args.to_vec()
        },
    )
}

fn is_type_var(name: &str) -> bool {
    name.chars().count() == 1 && name.chars().next().is_some_and(|c| c.is_ascii_uppercase())
}

fn is_or(ty: &Ty) -> bool {
    matches!(ty, Ty::Or { .. })
}

fn show_as_text(ty: &Ty) -> bool {
    !matches!(
        ty,
        Ty::Text | Ty::Never | Ty::Nothing | Ty::Or { .. } | Ty::Func { .. } | Ty::Var(_)
    )
}

fn builtin_fn_ty(name: &str) -> Option<Ty> {
    match name {
        "print" => Some(Ty::func(vec![Ty::Text], Ty::Nothing)),
        "panic" => Some(Ty::func(vec![Ty::Text], Ty::Never)),
        "cryptoProve" => Some(Ty::func(vec![], Ty::Int)),
        _ => None,
    }
}

fn eq_ok(left: &Ty, right: &Ty) -> bool {
    if left == right && !matches!(left, Ty::Func { .. }) {
        return true;
    }
    matches!(
        (left, right),
        (Ty::Or { fail: None, .. }, Ty::Nothing) | (Ty::Nothing, Ty::Or { fail: None, .. })
    )
}

fn orelse_right_expected(left: &Ty) -> Option<Ty> {
    match left {
        Ty::Or { ok, .. } => Some(ok.as_ref().clone()),
        _ => None,
    }
}

fn narrows(n: &Node) -> Vec<Narrow> {
    if n.k() == "bin" && n.str("op").as_deref() == Some("and") {
        let mut v = narrows(&n.node("l").unwrap());
        v.extend(narrows(&n.node("r").unwrap()));
        return v;
    }
    if let Some((name, not_nothing)) = nothing_test(n) {
        vec![Narrow { name, not_nothing }]
    } else {
        vec![]
    }
}

fn nothing_test(n: &Node) -> Option<(String, bool)> {
    if n.k() != "bin" {
        return None;
    }
    let op = n.str("op")?;
    if op != "eq" && op != "ne" {
        return None;
    }
    let l = n.node("l")?;
    let r = n.node("r")?;
    let name = if l.k() == "name" && is_nothing_node(&r) {
        l.str("v")?
    } else if r.k() == "name" && is_nothing_node(&l) {
        r.str("v")?
    } else {
        return None;
    };
    Some((name, op == "ne"))
}

fn is_nothing_node(n: &Node) -> bool {
    n.k() == "nothing"
}

fn apply_narrow_types(narrows: &[Narrow], env: &mut Env, true_edge: bool) {
    for n in narrows {
        let Some(ty) = env.get(&n.name) else { continue };
        let Ty::Or { ok, fail: None } = ty else {
            continue;
        };
        let bind_inner = if n.not_nothing { true_edge } else { !true_edge };
        if bind_inner {
            env.insert(&n.name, *ok);
        } else if true_edge && !n.not_nothing {
            env.insert(&n.name, Ty::Nothing);
        }
    }
}

fn free_locals(n: &Node, bound: &mut Vec<String>, env: &Env, out: &mut Vec<(String, Ty)>) {
    match n.k().as_str() {
        "name" => {
            let name = n.str("v").unwrap_or_default();
            if bound.iter().any(|b| b == &name) {
                return;
            }
            if let Some(ty) = env.get(&name) {
                if !out.iter().any(|(n, _)| n == &name) {
                    out.push((name, ty));
                }
            }
        }
        "lambda" => {
            let mut bound = bound.clone();
            bound.extend(n.strs("params"));
            if let Some(body) = n.node("body") {
                free_locals(&body, &mut bound, env, out);
            }
        }
        _ => {
            for (_, slot) in n.fields() {
                match slot {
                    jb_check::node::Slot::Node(c) => free_locals(&c, bound, env, out),
                    jb_check::node::Slot::List(xs) => {
                        for c in xs {
                            free_locals(&c, bound, env, out);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

fn float_bits(lexeme: &str) -> u64 {
    let v: f64 = lexeme.parse().unwrap_or(0.0);
    if v.is_nan() {
        crate::ir::CANON_NAN
    } else {
        v.to_bits()
    }
}
