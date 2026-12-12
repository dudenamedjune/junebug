// Protocol dispatch, forward nominals, and the last prelude helpers.
// Included from `lower.rs`. Protocols are closed-world enums: each conformer
// is a case holding the concrete value, and a dispatch function switches on
// the tag.

impl Cx {
    fn collect_protocol(&mut self, n: &Node, line: u32) -> Result<(), FrontError> {
        let name = n.str("name").unwrap_or_default();
        if self.noms.contains_key(&name) {
            return Err(self.err("JB2003", format!("{name} is already declared"), line));
        }
        let mut fields = Vec::new();
        let mut methods = Vec::new();
        for m in n.list("members") {
            if matches!(m.k().as_str(), "blank" | "comment") {
                continue;
            }
            let ml = self.line_of(&m, line);
            match m.k().as_str() {
                "field" => {
                    let ty = self.ty_of(&m.node("type").unwrap(), &[], &mut Vec::new(), false, ml)?;
                    fields.push((m.str("name").unwrap_or_default(), ty));
                }
                "fn" => {
                    let mut tparams = Vec::new();
                    let mut mparams = Vec::new();
                    for p in m.list("params") {
                        let ty = self.ty_of(&p.node("type").unwrap(), &[], &mut tparams, true, ml)?;
                        mparams.push((p.str("name").unwrap_or_default(), ty));
                    }
                    let ret = if let Some(g) = m.node("gives") {
                        self.ty_of(&g, &[], &mut tparams, true, ml)?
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
                other => {
                    return Err(self.err(
                        "JB1001",
                        format!("a protocol requirement is a field or a method, not {other}"),
                        ml,
                    ))
                }
            }
        }
        self.type_order.push(name.clone());
        self.noms.insert(
            name.clone(),
            Nom {
                def: TypeDef {
                    name: name.clone(),
                    params: vec![],
                    body: TypeBody::Enum { cases: vec![] },
                },
                derived: vec![],
                methods: vec![],
                conforms: vec![],
            },
        );
        let self_ty = Ty::named(&name, vec![]);
        for m in &methods {
            if m.body.is_empty() {
                continue;
            }
            let mut params = vec![("self".into(), self_ty.clone())];
            params.extend(m.params.clone());
            self.fns.push(FnItem {
                name: format!("{name}.{}.default", m.name),
                type_params: vec![],
                params,
                ret: m.ret.clone(),
                body: m.body.clone(),
                derived: None,
                owner: Some(name.clone()),
                locals: vec![],
                line: m.line,
                is_let: false,
            });
        }
        self.protos.insert(
            name.clone(),
            ProtoDef {
                fields,
                methods,
                line,
            },
        );
        Ok(())
    }

    fn check_nominals(&self) -> Result<(), FrontError> {
        for nom in self.noms.values() {
            self.walk_def(&nom.def, 1)?;
        }
        for f in &self.fns {
            for (_, t) in &f.params {
                self.known_ty(t, f.line)?;
            }
            self.known_ty(&f.ret, f.line)?;
        }
        for p in self.protos.values() {
            for (_, t) in &p.fields {
                self.known_ty(t, p.line)?;
            }
        }
        Ok(())
    }

    fn walk_def(&self, def: &TypeDef, line: u32) -> Result<(), FrontError> {
        match &def.body {
            TypeBody::Record { fields } => {
                for (_, t) in fields {
                    self.known_ty(t, line)?;
                }
            }
            TypeBody::Enum { cases } => {
                for c in cases {
                    for (_, t) in &c.fields {
                        self.known_ty(t, line)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn known_ty(&self, ty: &Ty, line: u32) -> Result<(), FrontError> {
        match ty {
            Ty::Named { name, args } => {
                if !self.noms.contains_key(name) {
                    return Err(self.err("JB2005", format!("unknown type {name}"), line));
                }
                for a in args {
                    self.known_ty(a, line)?;
                }
            }
            Ty::List(t) | Ty::Set(t) => self.known_ty(t, line)?,
            Ty::Map(k, v) => {
                self.known_ty(k, line)?;
                self.known_ty(v, line)?;
            }
            Ty::Or { ok, fail } => {
                self.known_ty(ok, line)?;
                if let Some(e) = fail {
                    self.known_ty(e, line)?;
                }
            }
            Ty::Func { params, ret } => {
                for p in params {
                    self.known_ty(p, line)?;
                }
                self.known_ty(ret, line)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn materialize_protocols(&mut self) -> Result<(), FrontError> {
        let names: Vec<String> = self.protos.keys().cloned().collect();
        for pname in names {
            let conformers = self.conformers_of(&pname);
            let cases = conformers
                .iter()
                .map(|c| ty::EnumCase {
                    name: c.clone(),
                    fields: vec![("value".into(), Ty::named(c, vec![]))],
                })
                .collect();
            if let Some(nom) = self.noms.get_mut(&pname) {
                nom.def.body = TypeBody::Enum { cases };
            }
            let proto = self.protos.get(&pname).unwrap().clone();
            for (fname, fty) in &proto.fields {
                self.dispatches.push(Dispatch {
                    proto: pname.clone(),
                    name: fname.clone(),
                    ret: fty.clone(),
                    extra: vec![],
                    line: proto.line,
                });
            }
            for m in &proto.methods {
                self.dispatches.push(Dispatch {
                    proto: pname.clone(),
                    name: m.name.clone(),
                    ret: m.ret.clone(),
                    extra: m.params.clone(),
                    line: m.line,
                });
            }
        }
        Ok(())
    }

    fn conformers_of(&self, proto: &str) -> Vec<String> {
        self.type_order
            .iter()
            .filter(|n| {
                self.noms
                    .get(*n)
                    .is_some_and(|nom| nom.conforms.iter().any(|c| c == proto))
            })
            .cloned()
            .collect()
    }

    fn conforms_to(&self, ty: &str, proto: &str) -> bool {
        self.noms
            .get(ty)
            .is_some_and(|n| n.conforms.iter().any(|c| c == proto))
    }

    /// `got` may be used where `expected` is required: equal types, or a
    /// conformer (or a list of them) passed as the protocol.
    fn accepts(&self, expected: &Ty, got: &Ty) -> bool {
        if expected == got || matches!(got, Ty::Never) {
            return true;
        }
        match (got, expected) {
            (Ty::Named { name: g, .. }, Ty::Named { name: e, .. }) => {
                g == e || self.conforms_to(g, e)
            }
            (Ty::List(g), Ty::List(e)) | (Ty::Set(g), Ty::Set(e)) => self.accepts(e, g),
            (Ty::Map(gk, gv), Ty::Map(ek, ev)) => self.accepts(ek, gk) && self.accepts(ev, gv),
            (
                Ty::Or { ok: g, fail: gf },
                Ty::Or { ok: e, fail: ef },
            ) if gf == ef => self.accepts(e, g),
            _ => false,
        }
    }

    fn ensure_indexed(&mut self) {
        self.used_indexed = true;
    }

    /// A bare name that is a field of exactly one record in scope.
    /// English says "the count" inside `update(counter: Counter)`.
    fn field_on(&self, ty: &Ty, name: &str) -> Option<FieldHit> {
        let Ty::Named { name: tyname, args } = ty else {
            return None;
        };
        if self.protos.contains_key(tyname) {
            let proto = self.protos.get(tyname)?;
            let t = proto.fields.iter().find(|(n, _)| n == name)?.1.clone();
            return Some(FieldHit::Call {
                func: format!("{tyname}.{name}"),
                ty: t,
            });
        }
        let nom = self.noms.get(tyname)?;
        if let TypeBody::Record { fields } = &nom.def.body {
            if let Some((_, t)) = fields.iter().find(|(n, _)| n == name) {
                return Some(FieldHit::Field {
                    name: name.to_string(),
                    ty: subst_params(t, &nom.def.params, args),
                });
            }
        }
        if let Some(d) = nom.derived.iter().find(|d| d.name == name) {
            return Some(FieldHit::Call {
                func: format!("{tyname}.{}", d.name),
                ty: subst_params(&d.ty, &nom.def.params, args),
            });
        }
        if let Some(m) = nom.methods.iter().find(|m| m.name == name && m.params.is_empty()) {
            return Some(FieldHit::Call {
                func: format!("{tyname}.{}", m.name),
                ty: subst_params(&m.ret, &nom.def.params, args),
            });
        }
        None
    }

    fn unique_field_ty(&mut self, env: &Env, name: &str) -> Result<Option<Ty>, FrontError> {
        let mut found: Option<Ty> = None;
        let mut seen = Vec::new();
        for (n, ty) in env.bindings.iter().rev() {
            if seen.iter().any(|s: &String| s == n) {
                continue;
            }
            seen.push(n.clone());
            let ty = self.store.resolve(ty);
            let Some(hit) = self.field_on(&ty, name) else {
                continue;
            };
            if found.is_some() {
                return Err(self.err(
                    "JB2005",
                    format!("{name} is a field of more than one value in scope"),
                    1,
                ));
            }
            found = Some(match hit {
                FieldHit::Field { ty, .. } | FieldHit::Call { ty, .. } => ty,
            });
        }
        Ok(found)
    }

    fn unique_field_val(&self, env: &VEnv, name: &str) -> Option<(Value, FieldHit)> {
        let mut found = None;
        let mut seen = Vec::new();
        for (n, v, ty) in env.bindings.iter().rev() {
            if seen.iter().any(|s: &String| s == n) {
                continue;
            }
            seen.push(n.clone());
            let Some(hit) = self.field_on(ty, name) else {
                continue;
            };
            if found.is_some() {
                return None;
            }
            found = Some((*v, hit));
        }
        found
    }

    fn emit_field_hit(&self, b: &mut Builder, recv: Value, hit: FieldHit) -> (Value, Ty) {
        match hit {
            FieldHit::Field { name, ty } => {
                let v = b.emit(Op::FieldGet { name }, vec![recv], ty.clone());
                (v, ty)
            }
            FieldHit::Call { func, ty } => {
                let v = b.emit(Op::Call { func }, vec![recv], ty.clone());
                (v, ty)
            }
        }
    }

    /// `match reading / nothing => fail` leaves the rest of the block on the
    /// success path, with the name narrowed to the payload.
    fn open_maybe_nothing(&self, subject: &Ty, seen: &[String]) -> bool {
        matches!(subject, Ty::Or { fail: None, .. }) && seen == ["nothing"]
    }

    fn open_maybe_shape(&self, n: &Node, sty: &Ty) -> bool {
        if !matches!(sty, Ty::Or { fail: None, .. }) {
            return false;
        }
        let arms: Vec<Node> = n
            .list("arms")
            .into_iter()
            .filter(|a| !matches!(a.k().as_str(), "blank" | "comment"))
            .collect();
        arms.len() == 1 && arms[0].node("pattern").is_some_and(|p| p.k() == "pnothing")
    }

    fn narrow_open_maybe(&mut self, n: &Node, env: &mut Env) {
        let subject = n.node("subject").unwrap();
        if subject.k() != "name" {
            return;
        }
        let name = subject.str("v").unwrap_or_default();
        let Some(ty) = env.get(&name) else {
            return;
        };
        let ty = self.store.resolve(&ty);
        if !self.open_maybe_shape(n, &ty) {
            return;
        }
        let Ty::Or { ok, fail: None } = ty else {
            return;
        };
        env.insert(name, *ok);
    }

    fn emit_open_maybe(
        &mut self,
        b: &mut Builder,
        n: &Node,
        env: &mut VEnv,
        sub: Value,
        sty: &Ty,
    ) -> Result<Flow, FrontError> {
        let Ty::Or { ok, fail: None } = sty else {
            return Err(self.err("JB2002", "nothing matches a maybe", b.line));
        };
        let is_ok = b.emit(Op::OrIsSuccess, vec![sub], Ty::Bool);
        let is_nothing = b.emit(Op::Not, vec![is_ok], Ty::Bool);
        let stop_b = b.add_block(&[]).0;
        let go_b = b.add_block(&[]).0;
        b.term(Term::Branch {
            cond: is_nothing,
            then_b: stop_b,
            else_b: go_b,
        });
        b.switch(stop_b);
        let arm = n
            .list("arms")
            .into_iter()
            .find(|a| !matches!(a.k().as_str(), "blank" | "comment"))
            .unwrap();
        let mut aenv = env.clone();
        let body_flow = if let Some(v) = arm.node("value") {
            self.emit_expr(b, &v, &mut aenv)?
        } else {
            self.emit_stmts(b, &arm.list("block"), &mut aenv)?
        };
        if matches!(body_flow, Flow::Value(_, _)) && !b.sealed() {
            let msg = b.emit(
                Op::ConstText("missing result".into()),
                vec![],
                Ty::Text,
            );
            b.term(Term::Panic {
                code: 5000,
                message: Some(msg),
                span: b.span_here(),
            });
        }
        b.switch(go_b);
        let payload = b.emit(Op::OrSuccessValue, vec![sub], ok.as_ref().clone());
        let subject = n.node("subject").unwrap();
        if subject.k() == "name" {
            env.insert(
                subject.str("v").unwrap_or_default(),
                payload,
                ok.as_ref().clone(),
            );
        }
        Ok(Flow::Value(
            b.emit(Op::ConstNothing, vec![], Ty::Nothing),
            Ty::Nothing,
        ))
    }

    fn common_protocol(&self, tys: &[Ty]) -> Option<String> {
        let mut shared: Option<Vec<String>> = None;
        for ty in tys {
            let Ty::Named { name, .. } = ty else {
                return None;
            };
            let conforms = self.noms.get(name)?.conforms.clone();
            if conforms.is_empty() {
                return None;
            }
            shared = Some(match shared {
                None => conforms,
                Some(prev) => prev
                    .into_iter()
                    .filter(|p| conforms.iter().any(|c| c == p))
                    .collect(),
            });
        }
        let shared = shared?;
        if shared.len() == 1 {
            Some(shared[0].clone())
        } else {
            None
        }
    }

    fn unique_proto_method(&self, name: &str) -> Option<(String, Method)> {
        let mut found = None;
        for (pname, proto) in &self.protos {
            if let Some(m) = proto.methods.iter().find(|m| m.name == name) {
                if found.is_some() {
                    return None;
                }
                found = Some((pname.clone(), m.clone()));
            }
        }
        found
    }

    fn infer_proto_call(
        &mut self,
        proto: &str,
        method: &Method,
        args: &[Node],
        env: &Env,
        line: u32,
    ) -> Result<Ty, FrontError> {
        if args.len() != method.params.len() + 1 {
            return Err(self.err(
                "JB2003",
                format!("expected {} arguments", method.params.len() + 1),
                line,
            ));
        }
        let expect_self = Ty::named(proto, vec![]);
        let got = self.infer_arg(&args[0], Some(&expect_self), env, line)?;
        let got = self.store.resolve(&got);
        if !self.accepts(&expect_self, &got) {
            return Err(self.err(
                "JB2003",
                format!("expected {}, got {}", fmt_ty(&expect_self), fmt_ty(&got)),
                line,
            ));
        }
        let pts: Vec<Ty> = method.params.iter().map(|(_, t)| t.clone()).collect();
        self.infer_fixed(&args[1..], &pts, env, line)?;
        Ok(method.ret.clone())
    }

    fn emit_proto_call(
        &mut self,
        b: &mut Builder,
        proto: &str,
        method: &Method,
        args: &[Node],
        env: &mut VEnv,
        ty: &Ty,
    ) -> Result<Flow, FrontError> {
        let expect_self = Ty::named(proto, vec![]);
        let mut vals = Vec::new();
        for (i, a) in args.iter().enumerate() {
            let Flow::Value(v, vty) = self.emit_arg(b, a, env)? else {
                return Ok(Flow::Diverge);
            };
            let want = if i == 0 {
                expect_self.clone()
            } else {
                method.params[i - 1].1.clone()
            };
            vals.push(self.coerce(b, v, &vty, &want));
        }
        Ok(Flow::Value(
            b.emit(
                Op::Call {
                    func: format!("{proto}.{}", method.name),
                },
                vals,
                ty.clone(),
            ),
            ty.clone(),
        ))
    }

    fn check_protocols(&self) -> Result<(), FrontError> {
        let rows: Vec<(String, Vec<String>, Vec<(String, Ty)>, Vec<(String, Ty)>, Vec<String>)> =
            self.noms
                .iter()
                .map(|(name, nom)| {
                    let fields = match &nom.def.body {
                        TypeBody::Record { fields } => fields.clone(),
                        TypeBody::Enum { .. } => vec![],
                    };
                    let derived = nom
                        .derived
                        .iter()
                        .map(|d| (d.name.clone(), d.ty.clone()))
                        .collect();
                    let methods = nom.methods.iter().map(|m| m.name.clone()).collect();
                    (name.clone(), nom.conforms.clone(), fields, derived, methods)
                })
                .collect();
        for (ty, conforms, fields, derived, methods) in rows {
            for proto in conforms {
                let Some(p) = self.protos.get(&proto) else {
                    return Err(self.err("JB2005", format!("unknown type {proto}"), 1));
                };
                let mut missing = Vec::new();
                for (fname, fty) in &p.fields {
                    let got = fields
                        .iter()
                        .find(|(n, _)| n == fname)
                        .map(|(_, t)| t.clone())
                        .or_else(|| derived.iter().find(|(n, _)| n == fname).map(|(_, t)| t.clone()));
                    match got {
                        Some(t) if t == *fty => {}
                        Some(t) => missing.push(format!(
                            "{fname} is {}, and {proto} requires {}",
                            fmt_ty(&t),
                            fmt_ty(fty)
                        )),
                        None => missing.push(fname.clone()),
                    }
                }
                for m in &p.methods {
                    if m.body.is_empty() && !methods.iter().any(|n| n == &m.name) {
                        missing.push(m.name.clone());
                    }
                }
                if !missing.is_empty() {
                    return Err(self.err(
                        "JB2010",
                        format!("{ty} is missing {} for {proto}", missing.join(", ")),
                        p.line,
                    ));
                }
            }
        }
        Ok(())
    }

    fn bind_protocol_members(&self, owner: &str, env: &mut Env) -> bool {
        let Some(proto) = self.protos.get(owner) else {
            return false;
        };
        for (name, ty) in &proto.fields {
            env.insert(name, ty.clone());
        }
        true
    }

    fn emit_protocol_binds(
        &self,
        b: &mut Builder,
        owner: &str,
        self_v: Value,
        self_ty: &Ty,
        env: &mut VEnv,
        current: &str,
    ) -> bool {
        let Some(proto) = self.protos.get(owner) else {
            return false;
        };
        for (name, ty) in &proto.fields {
            let fname = format!("{owner}.{name}");
            if current == fname {
                continue;
            }
            let v = b.emit(Op::Call { func: fname }, vec![self_v], ty.clone());
            env.insert(name, v, ty.clone());
        }
        env.insert("self", self_v, self_ty.clone());
        true
    }

    fn protocol_field(&self, tyname: &str, name: &str) -> bool {
        self.protos.get(tyname).is_some_and(|p| {
            p.fields.iter().any(|(n, _)| n == name) || p.methods.iter().any(|m| m.name == name)
        })
    }

    fn emit_maybe_member(
        &mut self,
        b: &mut Builder,
        recv: Value,
        inner_ty: Ty,
        name: String,
        ty: Ty,
    ) -> Result<Flow, FrontError> {
        let payload_ty = match &ty {
            Ty::Or { ok, fail: None } => ok.as_ref().clone(),
            other => other.clone(),
        };
        let is_ok = b.emit(Op::OrIsSuccess, vec![recv], Ty::Bool);
        let (merge, params) = b.add_block(&[ty.clone()]);
        let some_b = b.add_block(&[]).0;
        let none_b = b.add_block(&[]).0;
        b.term(Term::Branch {
            cond: is_ok,
            then_b: some_b,
            else_b: none_b,
        });
        b.switch(some_b);
        let payload = b.emit(Op::OrSuccessValue, vec![recv], inner_ty.clone());
        let Flow::Value(inner, ity) =
            self.emit_loaded_member(b, payload, inner_ty, name, payload_ty)?
        else {
            return Ok(Flow::Diverge);
        };
        let some = self.coerce(b, inner, &ity, &ty);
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
        Ok(Flow::Value(params[0], ty))
    }

    fn build_dispatch(&mut self, d: &Dispatch) -> Result<Func, FrontError> {
        let conformers = self.conformers_of(&d.proto);
        let mut params = vec![("self".into(), Ty::named(&d.proto, vec![]))];
        params.extend(d.extra.iter().cloned());
        let mut b = Builder::new(&self.file, params, d.ret.clone());
        b.line = d.line;
        if !conformers.is_empty() {
            let self_v = Value(0);
            let tag = b.emit(Op::EnumTag, vec![self_v], Ty::Int);
            for (i, conf) in conformers.iter().enumerate() {
                let idx = b.emit(Op::ConstInt(i as i64), vec![], Ty::Int);
                let eq = b.emit(Op::CmpEq, vec![tag, idx], Ty::Bool);
                let body = b.add_block(&[]).0;
                let else_b = b.add_block(&[]).0;
                b.term(Term::Branch {
                    cond: eq,
                    then_b: body,
                    else_b,
                });
                b.switch(body);
                let (produced, pty) = self.dispatch_arm(&mut b, d, conf, self_v)?;
                let produced = self.coerce(&mut b, produced, &pty, &d.ret);
                b.term(Term::Return(produced));
                b.switch(else_b);
            }
        }
        let msg = b.emit(
            Op::ConstText("bad protocol value".into()),
            vec![],
            Ty::Text,
        );
        b.term(Term::Panic {
            code: 5000,
            message: Some(msg),
            span: b.span_here(),
        });
        b.finish(
            format!("{}.{}", d.proto, d.name),
            vec![],
            Span::new(&self.file, d.line),
        )
        .map_err(|m| self.err("JB2003", m, d.line))
    }

    fn dispatch_arm(
        &mut self,
        b: &mut Builder,
        d: &Dispatch,
        conf: &str,
        self_v: Value,
    ) -> Result<(Value, Ty), FrontError> {
        let inner_ty = Ty::named(conf, vec![]);
        let inner = b.emit(
            Op::EnumField {
                case: conf.into(),
                name: "value".into(),
            },
            vec![self_v],
            inner_ty,
        );
        let mut args = vec![inner];
        for i in 0..d.extra.len() {
            args.push(Value((i + 1) as u32));
        }
        if let Some(member) = self.concrete_member(conf, &d.name) {
            return match member {
                Concrete::Field(ty) => {
                    let v = b.emit(
                        Op::FieldGet {
                            name: d.name.clone(),
                        },
                        vec![inner],
                        ty.clone(),
                    );
                    Ok((v, ty))
                }
                Concrete::Call(fname, ty) => {
                    let v = b.emit(Op::Call { func: fname }, args, ty.clone());
                    Ok((v, ty))
                }
            };
        }
        let wrapped = b.emit(
            Op::EnumNew {
                ty: d.proto.clone(),
                case: conf.into(),
            },
            vec![inner],
            Ty::named(&d.proto, vec![]),
        );
        args[0] = wrapped;
        let v = b.emit(
            Op::Call {
                func: format!("{}.{}.default", d.proto, d.name),
            },
            args,
            d.ret.clone(),
        );
        Ok((v, d.ret.clone()))
    }

    fn concrete_member(&self, conf: &str, name: &str) -> Option<Concrete> {
        let nom = self.noms.get(conf)?;
        if let TypeBody::Record { fields } = &nom.def.body {
            if let Some((_, t)) = fields.iter().find(|(n, _)| n == name) {
                return Some(Concrete::Field(t.clone()));
            }
        }
        if let Some(d) = nom.derived.iter().find(|d| d.name == name) {
            return Some(Concrete::Call(format!("{conf}.{}", d.name), d.ty.clone()));
        }
        if let Some(m) = nom.methods.iter().find(|m| m.name == name) {
            return Some(Concrete::Call(format!("{conf}.{}", m.name), m.ret.clone()));
        }
        None
    }
}

enum Concrete {
    Field(Ty),
    Call(String, Ty),
}

enum FieldHit {
    Field { name: String, ty: Ty },
    Call { func: String, ty: Ty },
}
