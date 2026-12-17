//! Lower a typed `jb-ir` module to LLVM IR text.

use jb_ir::{fmt_ty, Func, Module, Op, Span, Term, Ty, TypeBody, Value};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    X86_64PcLinuxGnu,
    Wasm32Wasip1,
    /// Browser module. No WASI imports.
    Wasm32Unknown,
}

impl Target {
    pub fn triple(self) -> &'static str {
        match self {
            Target::X86_64PcLinuxGnu => "x86_64-pc-linux-gnu",
            Target::Wasm32Wasip1 => "wasm32-unknown-wasip1",
            Target::Wasm32Unknown => "wasm32-unknown-unknown",
        }
    }

    pub fn datalayout(self) -> &'static str {
        match self {
            Target::X86_64PcLinuxGnu => {
                "e-m:e-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128"
            }
            Target::Wasm32Wasip1 | Target::Wasm32Unknown => {
                "e-m:e-p:32:32-p10:8:8-p20:8:8-i64:64-n32:64-S128-ni:1:10:20"
            }
        }
    }

    /// Flag passed to clang. `wasm32-wasip1` is the name clang 18 accepts;
    /// the LLVM triple it writes is `wasm32-unknown-wasip1`.
    pub fn clang_target(self) -> &'static str {
        match self {
            Target::X86_64PcLinuxGnu => "x86_64-pc-linux-gnu",
            Target::Wasm32Wasip1 => "wasm32-wasip1",
            Target::Wasm32Unknown => "wasm32-unknown-unknown",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodegenError {
    pub message: String,
}

impl std::fmt::Display for CodegenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

fn err(message: impl Into<String>) -> CodegenError {
    CodegenError {
        message: message.into(),
    }
}

pub struct EmitOpts {
    pub target: Target,
    pub debug: bool,
    /// Recorded on the compile unit when `debug` is set. The IR itself is
    /// unoptimized; clang applies `-O2` when this is true.
    pub optimized: bool,
}

pub fn emit_llvm(module: &Module, target: Target) -> Result<String, CodegenError> {
    emit_llvm_with(
        module,
        EmitOpts {
            target,
            debug: false,
            optimized: false,
        },
    )
}

pub(crate) struct StoreShape {
    pub(crate) state: Ty,
    pub(crate) action: Ty,
    pub(crate) request: Option<Ty>,
}

pub(crate) fn store_shape(module: &Module) -> Result<Option<StoreShape>, CodegenError> {
    let has = |name: &str| module.funcs.iter().any(|f| f.name == name);
    if has("main") || (!has("init") && !has("update")) {
        return Ok(None);
    }
    let init = module
        .funcs
        .iter()
        .find(|f| f.name == "init")
        .ok_or_else(|| err("a state module needs init"))?;
    let update = module
        .funcs
        .iter()
        .find(|f| f.name == "update")
        .ok_or_else(|| err("a state module needs update"))?;
    if !init.params.is_empty() {
        return Err(err("init takes no arguments"));
    }
    if update.params.len() != 2 {
        return Err(err("update takes the state and an action"));
    }
    if update.params[0].1 != init.ret || update.ret != init.ret {
        return Err(err("update must take the init state and give it back"));
    }
    let request = match module.funcs.iter().find(|f| f.name == "request") {
        Some(func) => {
            if func.params.len() != 1 {
                return Err(err("request takes the state"));
            }
            if func.params[0].1 != init.ret {
                return Err(err("request must take the init state"));
            }
            if !matches!(func.ret, Ty::List(_)) {
                return Err(err("request must give a list of effects"));
            }
            Some(func.ret.clone())
        }
        None => None,
    };
    Ok(Some(StoreShape {
        state: init.ret.clone(),
        action: update.params[1].1.clone(),
        request,
    }))
}

pub fn emit_llvm_with(module: &Module, opts: EmitOpts) -> Result<String, CodegenError> {
    let store = store_shape(module)?;
    if store.is_none() && !module.funcs.iter().any(|f| f.name == "main") {
        return Err(err("module has no main"));
    }
    let mut cg = Cg::new(module, opts.target, opts.debug, opts.optimized);
    let mut funcs = String::new();
    for func in &module.funcs {
        funcs.push_str(&cg.emit_func(func)?);
        funcs.push('\n');
    }
    if let Some(shape) = store {
        funcs.push_str(&cg.emit_store_driver(&shape)?);
    } else {
        funcs.push_str(&cg.emit_entry());
    }
    Ok(cg.finish(funcs))
}

struct Cg<'a> {
    module: &'a Module,
    target: Target,
    strings: BTreeMap<Vec<u8>, String>,
    texts: Vec<(String, usize, String)>,
    needed: BTreeMap<&'static str, &'static str>,
    intrinsics: BTreeMap<&'static str, ()>,
    dbg: Option<crate::dbg_ir::Dbg>,
}

struct FnEmit {
    prelude: String,
    body: String,
    tmp: u32,
    label: u32,
    scratch: Option<String>,
    sub_md: Option<u32>,
    span_marks: Vec<(usize, Span)>,
}

const DECLARES: &[(&str, &str)] = &[
    (
        "jb_rt_panic",
        "declare void @jb_rt_panic(i32, ptr, i32, i32) noreturn",
    ),
    (
        "jb_rt_panic_msg",
        "declare void @jb_rt_panic_msg(ptr, i32, i32, ptr) noreturn",
    ),
    ("jb_rt_print", "declare void @jb_rt_print(ptr)"),
    ("jb_rt_show", "declare void @jb_rt_show(ptr, ptr)"),
    (
        "jb_rt_text_concat",
        "declare void @jb_rt_text_concat(ptr, ptr, ptr)",
    ),
    (
        "jb_rt_text_words",
        "declare void @jb_rt_text_words(ptr, ptr)",
    ),
    ("jb_rt_list_empty", "declare void @jb_rt_list_empty(ptr)"),
    (
        "jb_rt_list_push",
        "declare void @jb_rt_list_push(ptr, ptr, ptr)",
    ),
    (
        "jb_rt_list_concat",
        "declare void @jb_rt_list_concat(ptr, ptr, ptr)",
    ),
    ("jb_rt_list_len", "declare void @jb_rt_list_len(ptr, ptr)"),
    (
        "jb_rt_list_get",
        "declare void @jb_rt_list_get(ptr, ptr, ptr, ptr, i32, i32)",
    ),
    (
        "jb_rt_list_join",
        "declare void @jb_rt_list_join(ptr, ptr, ptr)",
    ),
    (
        "jb_rt_list_reduce",
        "declare void @jb_rt_list_reduce(ptr, ptr, ptr, ptr)",
    ),
    (
        "jb_rt_list_filter",
        "declare void @jb_rt_list_filter(ptr, ptr, ptr)",
    ),
    (
        "jb_rt_list_map",
        "declare void @jb_rt_list_map(ptr, ptr, ptr)",
    ),
    (
        "jb_rt_list_sorted_by",
        "declare void @jb_rt_list_sorted_by(ptr, ptr, ptr)",
    ),
    ("jb_rt_map_empty", "declare void @jb_rt_map_empty(ptr)"),
    (
        "jb_rt_map_set",
        "declare void @jb_rt_map_set(ptr, ptr, ptr, ptr)",
    ),
    (
        "jb_rt_map_get",
        "declare void @jb_rt_map_get(ptr, ptr, ptr)",
    ),
    (
        "jb_rt_map_remove",
        "declare void @jb_rt_map_remove(ptr, ptr, ptr)",
    ),
    ("jb_rt_map_keys", "declare void @jb_rt_map_keys(ptr, ptr)"),
    (
        "jb_rt_map_values",
        "declare void @jb_rt_map_values(ptr, ptr)",
    ),
    (
        "jb_rt_map_entries",
        "declare void @jb_rt_map_entries(ptr, ptr)",
    ),
    ("jb_rt_map_len", "declare void @jb_rt_map_len(ptr, ptr)"),
    (
        "jb_rt_map_contains",
        "declare void @jb_rt_map_contains(ptr, ptr, ptr)",
    ),
    ("jb_rt_set_empty", "declare void @jb_rt_set_empty(ptr)"),
    (
        "jb_rt_set_add",
        "declare void @jb_rt_set_add(ptr, ptr, ptr)",
    ),
    (
        "jb_rt_set_remove",
        "declare void @jb_rt_set_remove(ptr, ptr, ptr)",
    ),
    ("jb_rt_set_items", "declare void @jb_rt_set_items(ptr, ptr)"),
    ("jb_rt_set_len", "declare void @jb_rt_set_len(ptr, ptr)"),
    (
        "jb_rt_set_contains",
        "declare void @jb_rt_set_contains(ptr, ptr, ptr)",
    ),
    (
        "jb_rt_record_new",
        "declare void @jb_rt_record_new(ptr, i32, ptr)",
    ),
    (
        "jb_rt_field_get",
        "declare void @jb_rt_field_get(ptr, ptr, i32)",
    ),
    (
        "jb_rt_record_with",
        "declare void @jb_rt_record_with(ptr, ptr, i32, ptr)",
    ),
    (
        "jb_rt_or_success",
        "declare void @jb_rt_or_success(ptr, ptr)",
    ),
    ("jb_rt_or_nothing", "declare void @jb_rt_or_nothing(ptr)"),
    (
        "jb_rt_or_failure",
        "declare void @jb_rt_or_failure(ptr, ptr)",
    ),
    ("jb_rt_shutdown", "declare void @jb_rt_shutdown()"),
    ("jb_rt_eprint", "declare void @jb_rt_eprint(ptr)"),
    (
        "jb_rt_enum_new",
        "declare void @jb_rt_enum_new(ptr, i32, i32, ptr)",
    ),
    ("jb_rt_enum_tag", "declare void @jb_rt_enum_tag(ptr, ptr)"),
    (
        "jb_rt_enum_field",
        "declare void @jb_rt_enum_field(ptr, ptr, i32)",
    ),
    (
        "jb_rt_text_count",
        "declare void @jb_rt_text_count(ptr, ptr)",
    ),
    (
        "jb_rt_text_empty",
        "declare void @jb_rt_text_empty(ptr, ptr)",
    ),
    ("jb_rt_int_parse", "declare void @jb_rt_int_parse(ptr, ptr)"),
    (
        "jb_rt_float_parse",
        "declare void @jb_rt_float_parse(ptr, ptr)",
    ),
    ("jb_rt_min", "declare void @jb_rt_min(ptr, ptr, ptr)"),
    ("jb_rt_max", "declare void @jb_rt_max(ptr, ptr, ptr)"),
    (
        "jb_rt_text_split",
        "declare void @jb_rt_text_split(ptr, ptr, ptr)",
    ),
    (
        "jb_rt_text_starts",
        "declare void @jb_rt_text_starts(ptr, ptr, ptr)",
    ),
    (
        "jb_rt_text_ends",
        "declare void @jb_rt_text_ends(ptr, ptr, ptr)",
    ),
    (
        "jb_rt_contains",
        "declare void @jb_rt_contains(ptr, ptr, ptr)",
    ),
    (
        "jb_rt_text_replace",
        "declare void @jb_rt_text_replace(ptr, ptr, ptr, ptr)",
    ),
    (
        "jb_rt_list_at",
        "declare void @jb_rt_list_at(ptr, ptr, ptr)",
    ),
    ("jb_rt_or_map", "declare void @jb_rt_or_map(ptr, ptr, ptr)"),
    ("jb_rt_abs", "declare void @jb_rt_abs(ptr, ptr)"),
    ("jb_rt_as_float", "declare void @jb_rt_as_float(ptr, ptr)"),
    ("jb_rt_as_text", "declare void @jb_rt_as_text(ptr, ptr)"),
    ("jb_rt_floor", "declare void @jb_rt_floor(ptr, ptr)"),
    ("jb_rt_ceil", "declare void @jb_rt_ceil(ptr, ptr)"),
    ("jb_rt_rounded", "declare void @jb_rt_rounded(ptr, ptr)"),
    (
        "jb_rt_is_nothing",
        "declare void @jb_rt_is_nothing(ptr, ptr)",
    ),
    (
        "jb_rt_text_trimmed",
        "declare void @jb_rt_text_trimmed(ptr, ptr)",
    ),
    (
        "jb_rt_text_lines",
        "declare void @jb_rt_text_lines(ptr, ptr)",
    ),
    (
        "jb_rt_list_indexed",
        "declare void @jb_rt_list_indexed(ptr, ptr)",
    ),
    (
        "jb_rt_list_trymap",
        "declare void @jb_rt_list_trymap(ptr, ptr, ptr)",
    ),
    (
        "jb_rt_list_scan",
        "declare void @jb_rt_list_scan(ptr, ptr, ptr, ptr)",
    ),
    (
        "jb_rt_float_fixed",
        "declare void @jb_rt_float_fixed(ptr, ptr, ptr)",
    ),
    (
        "jb_rt_crypto_prove",
        "declare void @jb_rt_crypto_prove(ptr)",
    ),
    ("jb_rt_event", "declare void @jb_rt_event(ptr)"),
    ("jb_rt_scratch_reset", "declare void @jb_rt_scratch_reset()"),
    (
        "jb_rt_store_retain",
        "declare void @jb_rt_store_retain(ptr)",
    ),
    ("jb_rt_store_load", "declare void @jb_rt_store_load(ptr)"),
    (
        "jb_rt_text_from_ptr",
        "declare void @jb_rt_text_from_ptr(ptr, ptr, i32)",
    ),
    (
        "jb_rt_action_name_set",
        "declare void @jb_rt_action_name_set(i32, ptr, i32)",
    ),
    (
        "jb_rt_action_from_name",
        "declare void @jb_rt_action_from_name(ptr, ptr, i32)",
    ),
    (
        "jb_rt_emit_state",
        "declare void @jb_rt_emit_state(ptr, i32)",
    ),
    (
        "jb_rt_emit_effects",
        "declare void @jb_rt_emit_effects(ptr, i32)",
    ),
    (
        "jb_rt_contract",
        "declare void @jb_rt_contract(i32, i32, i32)",
    ),
    ("jb_schema_name", "declare void @jb_schema_name(i32, ptr)"),
    ("jb_schema_reset", "declare void @jb_schema_reset()"),
    ("jb_schema_prim", "declare void @jb_schema_prim(i32, i32)"),
    ("jb_schema_list", "declare void @jb_schema_list(i32, i32)"),
    (
        "jb_schema_map",
        "declare void @jb_schema_map(i32, i32, i32)",
    ),
    ("jb_schema_set", "declare void @jb_schema_set(i32, i32)"),
    ("jb_schema_or", "declare void @jb_schema_or(i32, i32, i32)"),
    (
        "jb_schema_record",
        "declare void @jb_schema_record(i32, i32)",
    ),
    (
        "jb_schema_field",
        "declare void @jb_schema_field(i32, i32, ptr, i32)",
    ),
    ("jb_schema_enum", "declare void @jb_schema_enum(i32, i32)"),
    (
        "jb_schema_case",
        "declare void @jb_schema_case(i32, i32, ptr, i32)",
    ),
    (
        "jb_schema_case_field",
        "declare void @jb_schema_case_field(i32, i32, i32, ptr, i32)",
    ),
    (
        "jb_rt_or_is_success",
        "declare void @jb_rt_or_is_success(ptr, ptr)",
    ),
    (
        "jb_rt_or_success_value",
        "declare void @jb_rt_or_success_value(ptr, ptr)",
    ),
    (
        "jb_rt_or_failure_value",
        "declare void @jb_rt_or_failure_value(ptr, ptr)",
    ),
    ("jb_rt_cmp", "declare i32 @jb_rt_cmp(ptr, ptr)"),
    (
        "jb_fmod_trunc",
        "declare double @jb_fmod_trunc(double, double)",
    ),
];

impl<'a> Cg<'a> {
    fn new(module: &'a Module, target: Target, debug: bool, optimized: bool) -> Self {
        Cg {
            module,
            target,
            strings: BTreeMap::new(),
            texts: Vec::new(),
            needed: BTreeMap::new(),
            intrinsics: BTreeMap::new(),
            dbg: debug.then(|| crate::dbg_ir::Dbg::new(&module.name, optimized)),
        }
    }

    fn need(&mut self, name: &'static str) {
        if let Some(decl) = DECLARES.iter().find(|(n, _)| *n == name) {
            self.needed.insert(decl.0, decl.1);
        }
    }

    fn cstr(&mut self, s: &str) -> String {
        let bytes = s.as_bytes().to_vec();
        if let Some(name) = self.strings.get(&bytes) {
            return name.clone();
        }
        let name = format!("@c{}", self.strings.len());
        self.strings.insert(bytes, name.clone());
        name
    }

    fn text_global(&mut self, s: &str) -> String {
        let bytes_name = self.cstr(s);
        if let Some((name, _, _)) = self
            .texts
            .iter()
            .find(|(_, len, b)| *len == s.len() && b == &bytes_name)
        {
            return name.clone();
        }
        let name = format!("@txt{}", self.texts.len());
        self.texts.push((name.clone(), s.len(), bytes_name));
        name
    }

    fn finish(&self, funcs: String) -> String {
        let mut out = String::new();
        out.push_str("; junebug llvm ir\n");
        out.push_str(&format!("; module {}\n", self.module.name));
        out.push_str(
            "; checked int add, sub, mul, and neg use llvm.*.with.overflow.i64 and trap JB5001\n",
        );
        out.push_str("; checked int div traps JB5003 on a zero divisor and JB5001 on minimum Int divided by -1, then sdiv\n");
        out.push_str("; checked int mod traps JB5003 on a zero divisor, yields 0 for minimum Int modulo -1, then srem\n");
        out.push_str("; float ops are ieee binary64 with no fast-math flags\n");
        out.push_str("; a nan result is stored as quiet nan 0x7ff8000000000000\n");
        if self.dbg.is_some() {
            out.push_str("source_filename = ");
            out.push_str(&crate::dbg_ir::md_str(&self.module.name));
            out.push('\n');
        }
        out.push_str(&format!(
            "target datalayout = \"{}\"\n",
            self.target.datalayout()
        ));
        out.push_str(&format!("target triple = \"{}\"\n\n", self.target.triple()));
        out.push_str("%jb.val = type { i32, i64 }\n\n");
        for decl in DECLARES {
            if self.needed.contains_key(decl.0) {
                out.push_str(decl.1);
                out.push('\n');
            }
        }
        for name in [
            "llvm.sadd.with.overflow.i64",
            "llvm.ssub.with.overflow.i64",
            "llvm.smul.with.overflow.i64",
        ] {
            if self.intrinsics.contains_key(name) {
                out.push_str(&format!("declare {{ i64, i1 }} @{name}(i64, i64)\n"));
            }
        }
        out.push('\n');
        let mut strings: Vec<_> = self.strings.iter().collect();
        strings.sort_by_key(|(_, name)| *name);
        for (bytes, name) in strings {
            out.push_str(&format!(
                "{name} = private unnamed_addr constant [{} x i8] c\"{}\", align 1\n",
                bytes.len() + 1,
                llvm_cstr(bytes)
            ));
        }
        for (name, len, bytes_name) in &self.texts {
            out.push_str(&format!(
                "{name} = private constant {{ i64, ptr }} {{ i64 {len}, ptr {bytes_name} }}, align 8\n"
            ));
        }
        out.push('\n');
        out.push_str(&funcs);
        if let Some(dbg) = &self.dbg {
            out.push('\n');
            out.push_str(&dbg.render());
        }
        out
    }

    fn emit_func(&mut self, func: &Func) -> Result<String, CodegenError> {
        if func.blocks.is_empty() {
            return Err(err(format!("fn {} has no blocks", func.name)));
        }
        if !func.blocks[0].params.is_empty() {
            return Err(err(format!(
                "fn {} entry block has parameters, which this backend does not lower",
                func.name
            )));
        }
        let sub_md = self.subprogram(func);
        let mut fe = FnEmit {
            prelude: String::new(),
            body: String::new(),
            tmp: 0,
            label: 0,
            scratch: None,
            sub_md,
            span_marks: Vec::new(),
        };
        for i in 0..func.value_tys.len() {
            fe.prelude
                .push_str(&format!("  %v{i} = alloca %jb.val, align 8\n"));
        }
        for (i, _) in func.params.iter().enumerate() {
            let ptr = fe.tmp();
            let loaded = fe.tmp();
            fe.body.push_str(&format!(
                "  {ptr} = getelementptr inbounds %jb.val, ptr %args, i64 {i}\n"
            ));
            fe.body
                .push_str(&format!("  {loaded} = load %jb.val, ptr {ptr}, align 8\n"));
            fe.body
                .push_str(&format!("  store %jb.val {loaded}, ptr %v{i}, align 8\n"));
        }
        fe.body.push_str("  br label %b0\n");
        for (i, block) in func.blocks.iter().enumerate() {
            fe.body.push_str(&format!("b{i}:\n"));
            for inst in &block.insts {
                self.emit_inst(&mut fe, func, inst)?;
            }
            self.emit_term(&mut fe, func, &block.term)?;
        }
        let dbg_at = self.finish_debug(func, &mut fe);
        let mut out = String::new();
        let attr = match dbg_at {
            Some((sub, _)) => format!(" !dbg !{sub}"),
            None => String::new(),
        };
        out.push_str(&format!(
            "define void {}(ptr %out, ptr %args, i32 %argc){attr} {{\n",
            llvm_fn(&func.name)?
        ));
        out.push_str("entry:\n");
        out.push_str(&fe.prelude);
        if let Some(scratch) = &fe.scratch {
            let line = format!("  {scratch} = alloca i64, align 8\n");
            if let Some((_, head)) = dbg_at {
                out.push_str(&crate::dbg_ir::tag_instructions(&line, head));
            } else {
                out.push_str(&line);
            }
        }
        out.push_str(&fe.body);
        out.push_str("}\n");
        Ok(out)
    }

    fn subprogram(&mut self, func: &Func) -> Option<u32> {
        if self.dbg.is_none() {
            return None;
        }
        let file = span_file(self.module, &func.span);
        let linkage = format!("jb.user.{}", func.name);
        Some(
            self.dbg
                .as_mut()
                .unwrap()
                .subprogram(&func.name, &linkage, &file, func.span.line),
        )
    }

    fn finish_debug(&mut self, func: &Func, fe: &mut FnEmit) -> Option<(u32, u32)> {
        let sub = fe.sub_md?;
        let file = span_file(self.module, &func.span);
        let head = self
            .dbg
            .as_mut()
            .unwrap()
            .location(sub, &file, func.span.line, func.span.col);
        let marks: Vec<(usize, Span)> = fe.span_marks.clone();
        let mut locs = Vec::with_capacity(marks.len());
        for (start, span) in &marks {
            let loc = self.dbg.as_mut().unwrap().location(
                sub,
                &span_file(self.module, span),
                span.line,
                span.col,
            );
            locs.push((*start, loc));
        }
        fe.body = crate::dbg_ir::apply_ranges(&fe.body, &locs, head);
        fe.prelude = crate::dbg_ir::tag_instructions(&fe.prelude, head);
        Some((sub, head))
    }

    fn emit_inst(
        &mut self,
        fe: &mut FnEmit,
        func: &Func,
        inst: &jb_ir::Inst,
    ) -> Result<(), CodegenError> {
        fe.note(inst.span.clone());
        let dst = inst.dst;
        match &inst.op {
            Op::ConstInt(n) => {
                fe.store_imm(dst, 1, &i64_lit(*n));
            }
            Op::ConstFloat(bits) => {
                fe.store_imm(dst, 2, &format!("u0x{bits:016x}"));
            }
            Op::ConstBool(b) => {
                fe.store_imm(dst, 3, if *b { "1" } else { "0" });
            }
            Op::ConstText(s) => {
                let g = self.text_global(s);
                let p = fe.tmp();
                fe.body
                    .push_str(&format!("  {p} = ptrtoint ptr {g} to i64\n"));
                fe.store_reg(dst, 4, &p);
            }
            Op::ConstNothing => fe.store_nothing(dst),
            Op::IntAdd => self.overflow(
                fe,
                "llvm.sadd.with.overflow.i64",
                dst,
                &inst.args,
                &inst.span,
            )?,
            Op::IntSub => self.overflow(
                fe,
                "llvm.ssub.with.overflow.i64",
                dst,
                &inst.args,
                &inst.span,
            )?,
            Op::IntMul => self.overflow(
                fe,
                "llvm.smul.with.overflow.i64",
                dst,
                &inst.args,
                &inst.span,
            )?,
            Op::IntNeg => self.neg(fe, dst, inst.args[0], &inst.span)?,
            Op::IntDiv => self.div(fe, dst, &inst.args, &inst.span, false)?,
            Op::IntMod => self.div(fe, dst, &inst.args, &inst.span, true)?,
            Op::FloatAdd => self.fbinop(fe, "fadd", dst, &inst.args)?,
            Op::FloatSub => self.fbinop(fe, "fsub", dst, &inst.args)?,
            Op::FloatMul => self.fbinop(fe, "fmul", dst, &inst.args)?,
            Op::FloatDiv => self.fbinop(fe, "fdiv", dst, &inst.args)?,
            Op::FloatNeg => self.fneg(fe, dst, inst.args[0])?,
            Op::FloatMod => self.fmod(fe, dst, &inst.args)?,
            Op::CmpEq => self.cmp(fe, func, "eq", dst, &inst.args)?,
            Op::CmpNe => self.cmp(fe, func, "ne", dst, &inst.args)?,
            Op::CmpLt => self.cmp(fe, func, "lt", dst, &inst.args)?,
            Op::CmpLe => self.cmp(fe, func, "le", dst, &inst.args)?,
            Op::CmpGt => self.cmp(fe, func, "gt", dst, &inst.args)?,
            Op::CmpGe => self.cmp(fe, func, "ge", dst, &inst.args)?,
            Op::Not => {
                let v = fe.load(inst.args[0]);
                let bits = fe.payload(&v);
                let n = fe.tmp();
                fe.body.push_str(&format!("  {n} = xor i64 {bits}, 1\n"));
                fe.store_reg(dst, 3, &n);
            }
            Op::TextConcat => {
                self.need("jb_rt_text_concat");
                fe.call_void(
                    "jb_rt_text_concat",
                    &format!(
                        "ptr %v{}, ptr %v{}, ptr %v{}",
                        dst.0, inst.args[0].0, inst.args[1].0
                    ),
                );
            }
            Op::Show => {
                self.need("jb_rt_show");
                fe.call_void(
                    "jb_rt_show",
                    &format!("ptr %v{}, ptr %v{}", dst.0, inst.args[0].0),
                );
            }
            Op::ListEmpty => {
                self.need("jb_rt_list_empty");
                fe.call_void("jb_rt_list_empty", &format!("ptr %v{}", dst.0));
            }
            Op::ListPush => {
                self.need("jb_rt_list_push");
                fe.call_void(
                    "jb_rt_list_push",
                    &format!(
                        "ptr %v{}, ptr %v{}, ptr %v{}",
                        dst.0, inst.args[0].0, inst.args[1].0
                    ),
                );
            }
            Op::ListConcat => {
                self.need("jb_rt_list_concat");
                fe.call_void(
                    "jb_rt_list_concat",
                    &format!(
                        "ptr %v{}, ptr %v{}, ptr %v{}",
                        dst.0, inst.args[0].0, inst.args[1].0
                    ),
                );
            }
            Op::ListLen => {
                self.need("jb_rt_list_len");
                fe.call_void(
                    "jb_rt_list_len",
                    &format!("ptr %v{}, ptr %v{}", dst.0, inst.args[0].0),
                );
            }
            Op::ListGet => {
                self.need("jb_rt_list_get");
                self.need("jb_rt_panic");
                let file = self.cstr(&inst.span.file);
                fe.call_void(
                    "jb_rt_list_get",
                    &format!(
                        "ptr %v{}, ptr %v{}, ptr %v{}, ptr {file}, i32 {}, i32 {}",
                        dst.0, inst.args[0].0, inst.args[1].0, inst.span.line, inst.span.col
                    ),
                );
            }
            Op::MapEmpty => {
                self.need("jb_rt_map_empty");
                fe.call_void("jb_rt_map_empty", &format!("ptr %v{}", dst.0));
            }
            Op::MapSet => {
                self.need("jb_rt_map_set");
                fe.call_void(
                    "jb_rt_map_set",
                    &format!(
                        "ptr %v{}, ptr %v{}, ptr %v{}, ptr %v{}",
                        dst.0, inst.args[0].0, inst.args[1].0, inst.args[2].0
                    ),
                );
            }
            Op::MapGet => {
                self.need("jb_rt_map_get");
                fe.call_void(
                    "jb_rt_map_get",
                    &format!(
                        "ptr %v{}, ptr %v{}, ptr %v{}",
                        dst.0, inst.args[0].0, inst.args[1].0
                    ),
                );
            }
            Op::MapRemove => {
                self.need("jb_rt_map_remove");
                fe.call_void(
                    "jb_rt_map_remove",
                    &format!(
                        "ptr %v{}, ptr %v{}, ptr %v{}",
                        dst.0, inst.args[0].0, inst.args[1].0
                    ),
                );
            }
            Op::MapKeys => {
                self.need("jb_rt_map_keys");
                fe.call_void(
                    "jb_rt_map_keys",
                    &format!("ptr %v{}, ptr %v{}", dst.0, inst.args[0].0),
                );
            }
            Op::MapValues => {
                self.need("jb_rt_map_values");
                fe.call_void(
                    "jb_rt_map_values",
                    &format!("ptr %v{}, ptr %v{}", dst.0, inst.args[0].0),
                );
            }
            Op::MapEntries => {
                self.need("jb_rt_map_entries");
                self.need("jb_rt_record_new");
                fe.call_void(
                    "jb_rt_map_entries",
                    &format!("ptr %v{}, ptr %v{}", dst.0, inst.args[0].0),
                );
            }
            Op::MapLen => {
                self.need("jb_rt_map_len");
                fe.call_void(
                    "jb_rt_map_len",
                    &format!("ptr %v{}, ptr %v{}", dst.0, inst.args[0].0),
                );
            }
            Op::MapContains => {
                self.need("jb_rt_map_contains");
                fe.call_void(
                    "jb_rt_map_contains",
                    &format!(
                        "ptr %v{}, ptr %v{}, ptr %v{}",
                        dst.0, inst.args[0].0, inst.args[1].0
                    ),
                );
            }
            Op::SetEmpty => {
                self.need("jb_rt_set_empty");
                fe.call_void("jb_rt_set_empty", &format!("ptr %v{}", dst.0));
            }
            Op::SetAdd => {
                self.need("jb_rt_set_add");
                fe.call_void(
                    "jb_rt_set_add",
                    &format!(
                        "ptr %v{}, ptr %v{}, ptr %v{}",
                        dst.0, inst.args[0].0, inst.args[1].0
                    ),
                );
            }
            Op::SetRemove => {
                self.need("jb_rt_set_remove");
                fe.call_void(
                    "jb_rt_set_remove",
                    &format!(
                        "ptr %v{}, ptr %v{}, ptr %v{}",
                        dst.0, inst.args[0].0, inst.args[1].0
                    ),
                );
            }
            Op::SetItems => {
                self.need("jb_rt_set_items");
                fe.call_void(
                    "jb_rt_set_items",
                    &format!("ptr %v{}, ptr %v{}", dst.0, inst.args[0].0),
                );
            }
            Op::SetLen => {
                self.need("jb_rt_set_len");
                fe.call_void(
                    "jb_rt_set_len",
                    &format!("ptr %v{}, ptr %v{}", dst.0, inst.args[0].0),
                );
            }
            Op::SetContains => {
                self.need("jb_rt_set_contains");
                fe.call_void(
                    "jb_rt_set_contains",
                    &format!(
                        "ptr %v{}, ptr %v{}, ptr %v{}",
                        dst.0, inst.args[0].0, inst.args[1].0
                    ),
                );
            }
            Op::RecordNew { .. } => {
                self.need("jb_rt_record_new");
                let n = inst.args.len();
                if n == 0 {
                    fe.call_void(
                        "jb_rt_record_new",
                        &format!("ptr %v{}, i32 0, ptr null", dst.0),
                    );
                } else {
                    let arr = fe.alloca_n(n);
                    for (i, arg) in inst.args.iter().enumerate() {
                        let loaded = fe.load(*arg);
                        let p = fe.tmp();
                        fe.body.push_str(&format!(
                            "  {p} = getelementptr inbounds %jb.val, ptr {arr}, i64 {i}\n"
                        ));
                        fe.body
                            .push_str(&format!("  store %jb.val {loaded}, ptr {p}, align 8\n"));
                    }
                    fe.call_void(
                        "jb_rt_record_new",
                        &format!("ptr %v{}, i32 {n}, ptr {arr}", dst.0),
                    );
                }
            }
            Op::FieldGet { name } => {
                self.need("jb_rt_field_get");
                let ty = &func.value_tys[inst.args[0].0 as usize];
                let index = field_index(self.module, ty, name)?;
                fe.call_void(
                    "jb_rt_field_get",
                    &format!("ptr %v{}, ptr %v{}, i32 {index}", dst.0, inst.args[0].0),
                );
            }
            Op::RecordWith { field } => {
                self.need("jb_rt_record_with");
                let ty = &func.value_tys[inst.args[0].0 as usize];
                let index = field_index(self.module, ty, field)?;
                fe.call_void(
                    "jb_rt_record_with",
                    &format!(
                        "ptr %v{}, ptr %v{}, i32 {index}, ptr %v{}",
                        dst.0, inst.args[0].0, inst.args[1].0
                    ),
                );
            }
            Op::OrSuccess => {
                self.need("jb_rt_or_success");
                fe.call_void(
                    "jb_rt_or_success",
                    &format!("ptr %v{}, ptr %v{}", dst.0, inst.args[0].0),
                );
            }
            Op::OrNothing => {
                self.need("jb_rt_or_nothing");
                fe.call_void("jb_rt_or_nothing", &format!("ptr %v{}", dst.0));
            }
            Op::OrFailure => {
                self.need("jb_rt_or_failure");
                fe.call_void(
                    "jb_rt_or_failure",
                    &format!("ptr %v{}, ptr %v{}", dst.0, inst.args[0].0),
                );
            }
            Op::OrIsSuccess => {
                self.need("jb_rt_or_is_success");
                fe.call_void(
                    "jb_rt_or_is_success",
                    &format!("ptr %v{}, ptr %v{}", dst.0, inst.args[0].0),
                );
            }
            Op::OrSuccessValue => {
                self.need("jb_rt_or_success_value");
                fe.call_void(
                    "jb_rt_or_success_value",
                    &format!("ptr %v{}, ptr %v{}", dst.0, inst.args[0].0),
                );
            }
            Op::OrFailureValue => {
                self.need("jb_rt_or_failure_value");
                fe.call_void(
                    "jb_rt_or_failure_value",
                    &format!("ptr %v{}, ptr %v{}", dst.0, inst.args[0].0),
                );
            }
            Op::FuncRef { name } => {
                let fname = llvm_fn(name)?;
                if !self.module.funcs.iter().any(|f| f.name == *name) {
                    return Err(err(format!("func ref @{name} is not in the module")));
                }
                let p = fe.tmp();
                fe.body
                    .push_str(&format!("  {p} = ptrtoint ptr {fname} to i64\n"));
                fe.store_reg(dst, 10, &p);
            }
            Op::Call { func: name } => {
                if self.module.funcs.iter().any(|f| f.name == *name) {
                    let fname = llvm_fn(name)?;
                    fe.call_direct(&fname, dst, &inst.args);
                } else if name == "value" {
                    self.emit_indirect(fe, dst, &inst.args)?;
                } else if let Some(rt) = prelude_fn(name) {
                    if inst.args.len() != rt.1 {
                        return Err(err(format!(
                            "call to {name} has {} values; the runtime helper takes {}",
                            inst.args.len(),
                            rt.1
                        )));
                    }
                    self.need(rt.0);
                    let mut args = format!("ptr %v{}", dst.0);
                    for arg in &inst.args {
                        args.push_str(&format!(", ptr %v{}", arg.0));
                    }
                    fe.call_void(rt.0, &args);
                } else {
                    return Err(err(format!(
                        "call to {name} is not lowered; it is not a function in this module"
                    )));
                }
            }
            Op::Print => {
                self.need("jb_rt_print");
                fe.call_void("jb_rt_print", &format!("ptr %v{}", inst.args[0].0));
                fe.store_nothing(dst);
            }
            Op::TextWords => {
                self.need("jb_rt_text_words");
                fe.call_void(
                    "jb_rt_text_words",
                    &format!("ptr %v{}, ptr %v{}", dst.0, inst.args[0].0),
                );
            }
            Op::ListReduce => {
                self.need("jb_rt_list_reduce");
                fe.call_void(
                    "jb_rt_list_reduce",
                    &format!(
                        "ptr %v{}, ptr %v{}, ptr %v{}, ptr %v{}",
                        dst.0, inst.args[0].0, inst.args[1].0, inst.args[2].0
                    ),
                );
            }
            Op::ListFilter => {
                self.need("jb_rt_list_filter");
                fe.call_void(
                    "jb_rt_list_filter",
                    &format!(
                        "ptr %v{}, ptr %v{}, ptr %v{}",
                        dst.0, inst.args[0].0, inst.args[1].0
                    ),
                );
            }
            Op::ListMap => {
                self.need("jb_rt_list_map");
                fe.call_void(
                    "jb_rt_list_map",
                    &format!(
                        "ptr %v{}, ptr %v{}, ptr %v{}",
                        dst.0, inst.args[0].0, inst.args[1].0
                    ),
                );
            }
            Op::ListSortedBy => {
                self.need("jb_rt_list_sorted_by");
                fe.call_void(
                    "jb_rt_list_sorted_by",
                    &format!(
                        "ptr %v{}, ptr %v{}, ptr %v{}",
                        dst.0, inst.args[0].0, inst.args[1].0
                    ),
                );
            }
            Op::ListJoin => {
                self.need("jb_rt_list_join");
                fe.call_void(
                    "jb_rt_list_join",
                    &format!(
                        "ptr %v{}, ptr %v{}, ptr %v{}",
                        dst.0, inst.args[0].0, inst.args[1].0
                    ),
                );
            }
            Op::EnumNew { ty, case } => {
                self.need("jb_rt_enum_new");
                let tag = enum_case_index(self.module, ty, case)?;
                let n = inst.args.len();
                if n == 0 {
                    fe.call_void(
                        "jb_rt_enum_new",
                        &format!("ptr %v{}, i32 {tag}, i32 0, ptr null", dst.0),
                    );
                } else {
                    let arr = fe.alloca_n(n);
                    for (i, arg) in inst.args.iter().enumerate() {
                        let loaded = fe.load(*arg);
                        let p = fe.tmp();
                        fe.body.push_str(&format!(
                            "  {p} = getelementptr inbounds %jb.val, ptr {arr}, i64 {i}\n"
                        ));
                        fe.body
                            .push_str(&format!("  store %jb.val {loaded}, ptr {p}, align 8\n"));
                    }
                    fe.call_void(
                        "jb_rt_enum_new",
                        &format!("ptr %v{}, i32 {tag}, i32 {n}, ptr {arr}", dst.0),
                    );
                }
            }
            Op::EnumTag => {
                self.need("jb_rt_enum_tag");
                fe.call_void(
                    "jb_rt_enum_tag",
                    &format!("ptr %v{}, ptr %v{}", dst.0, inst.args[0].0),
                );
            }
            Op::EnumField { case, name } => {
                self.need("jb_rt_enum_field");
                let ty = &func.value_tys[inst.args[0].0 as usize];
                let index = enum_field_index(self.module, ty, case, name)?;
                fe.call_void(
                    "jb_rt_enum_field",
                    &format!("ptr %v{}, ptr %v{}, i32 {index}", dst.0, inst.args[0].0),
                );
            }
        }
        Ok(())
    }

    fn emit_term(&mut self, fe: &mut FnEmit, func: &Func, term: &Term) -> Result<(), CodegenError> {
        let span = match term {
            Term::Panic { span, .. } => span.clone(),
            _ => func.span.clone(),
        };
        fe.note(span);
        match term {
            Term::Return(v) => {
                let r = fe.load(*v);
                fe.body
                    .push_str(&format!("  store %jb.val {r}, ptr %out, align 8\n"));
                fe.body.push_str("  ret void\n");
            }
            Term::Branch {
                cond,
                then_b,
                else_b,
            } => {
                let c = fe.load(*cond);
                let bits = fe.payload(&c);
                let t = fe.tmp();
                fe.body
                    .push_str(&format!("  {t} = icmp ne i64 {bits}, 0\n"));
                fe.body.push_str(&format!(
                    "  br i1 {t}, label %b{}, label %b{}\n",
                    then_b.0, else_b.0
                ));
            }
            Term::Jump { target, args } => {
                let block = func
                    .blocks
                    .get(target.0 as usize)
                    .ok_or_else(|| err(format!("jump to missing block b{}", target.0)))?;
                if args.len() != block.params.len() {
                    return Err(err(format!(
                        "jump to b{} passes {} values for {} parameters",
                        target.0,
                        args.len(),
                        block.params.len()
                    )));
                }
                let regs: Vec<String> = args.iter().map(|a| fe.load(*a)).collect();
                for (param, reg) in block.params.iter().zip(regs) {
                    fe.body.push_str(&format!(
                        "  store %jb.val {reg}, ptr %v{}, align 8\n",
                        param.0
                    ));
                }
                fe.body.push_str(&format!("  br label %b{}\n", target.0));
            }
            Term::Panic {
                code,
                message,
                span,
            } => {
                self.emit_panic(fe, *code, message.as_ref(), span)?;
            }
        }
        Ok(())
    }

    fn emit_panic(
        &mut self,
        fe: &mut FnEmit,
        code: u16,
        message: Option<&Value>,
        span: &Span,
    ) -> Result<(), CodegenError> {
        let file = self.cstr(&span.file);
        if let Some(msg) = message {
            self.need("jb_rt_panic_msg");
            fe.body.push_str(&format!(
                "  call void @jb_rt_panic_msg(ptr {file}, i32 {}, i32 {}, ptr %v{})\n",
                span.line, span.col, msg.0
            ));
        } else {
            self.need("jb_rt_panic");
            fe.body.push_str(&format!(
                "  call void @jb_rt_panic(i32 {code}, ptr {file}, i32 {}, i32 {})\n",
                span.line, span.col
            ));
        }
        fe.body.push_str("  unreachable\n");
        Ok(())
    }

    fn overflow(
        &mut self,
        fe: &mut FnEmit,
        intrinsic: &'static str,
        dst: Value,
        args: &[Value],
        span: &Span,
    ) -> Result<(), CodegenError> {
        self.intrinsics.insert(intrinsic, ());
        self.need("jb_rt_panic");
        let la = fe.load(args[0]);
        let lb = fe.load(args[1]);
        let a = fe.payload(&la);
        let b = fe.payload(&lb);
        let pair = fe.tmp();
        fe.body.push_str(&format!(
            "  {pair} = call {{ i64, i1 }} @{intrinsic}(i64 {a}, i64 {b})\n"
        ));
        let sum = fe.tmp();
        let ov = fe.tmp();
        fe.body
            .push_str(&format!("  {sum} = extractvalue {{ i64, i1 }} {pair}, 0\n"));
        fe.body
            .push_str(&format!("  {ov} = extractvalue {{ i64, i1 }} {pair}, 1\n"));
        let bad = fe.label("ov");
        let ok = fe.label("ok");
        fe.body
            .push_str(&format!("  br i1 {ov}, label %{bad}, label %{ok}\n"));
        fe.body.push_str(&format!("{bad}:\n"));
        self.emit_panic(fe, 5001, None, span)?;
        fe.body.push_str(&format!("{ok}:\n"));
        fe.store_reg(dst, 1, &sum);
        Ok(())
    }

    fn neg(
        &mut self,
        fe: &mut FnEmit,
        dst: Value,
        arg: Value,
        span: &Span,
    ) -> Result<(), CodegenError> {
        self.intrinsics.insert("llvm.ssub.with.overflow.i64", ());
        self.need("jb_rt_panic");
        let loaded = fe.load(arg);
        let a = fe.payload(&loaded);
        let pair = fe.tmp();
        fe.body.push_str(&format!(
            "  {pair} = call {{ i64, i1 }} @llvm.ssub.with.overflow.i64(i64 0, i64 {a})\n"
        ));
        let sum = fe.tmp();
        let ov = fe.tmp();
        fe.body
            .push_str(&format!("  {sum} = extractvalue {{ i64, i1 }} {pair}, 0\n"));
        fe.body
            .push_str(&format!("  {ov} = extractvalue {{ i64, i1 }} {pair}, 1\n"));
        let bad = fe.label("ov");
        let ok = fe.label("ok");
        fe.body
            .push_str(&format!("  br i1 {ov}, label %{bad}, label %{ok}\n"));
        fe.body.push_str(&format!("{bad}:\n"));
        self.emit_panic(fe, 5001, None, span)?;
        fe.body.push_str(&format!("{ok}:\n"));
        fe.store_reg(dst, 1, &sum);
        Ok(())
    }

    fn div(
        &mut self,
        fe: &mut FnEmit,
        dst: Value,
        args: &[Value],
        span: &Span,
        modulo: bool,
    ) -> Result<(), CodegenError> {
        self.need("jb_rt_panic");
        let la = fe.load(args[0]);
        let lb = fe.load(args[1]);
        let a = fe.payload(&la);
        let b = fe.payload(&lb);
        let is0 = fe.tmp();
        fe.body.push_str(&format!("  {is0} = icmp eq i64 {b}, 0\n"));
        let zlab = fe.label(if modulo { "mod0" } else { "div0" });
        let minlab = fe.label(if modulo { "modmin" } else { "divmin" });
        fe.body
            .push_str(&format!("  br i1 {is0}, label %{zlab}, label %{minlab}\n"));
        fe.body.push_str(&format!("{zlab}:\n"));
        self.emit_panic(fe, 5003, None, span)?;
        fe.body.push_str(&format!("{minlab}:\n"));
        let ismin = fe.tmp();
        let isn1 = fe.tmp();
        let both = fe.tmp();
        fe.body.push_str(&format!(
            "  {ismin} = icmp eq i64 {a}, u0x8000000000000000\n"
        ));
        fe.body
            .push_str(&format!("  {isn1} = icmp eq i64 {b}, -1\n"));
        fe.body
            .push_str(&format!("  {both} = and i1 {ismin}, {isn1}\n"));
        let bad = fe.label(if modulo { "modmin0" } else { "divov" });
        let ok = fe.label(if modulo { "modok" } else { "divok" });
        fe.body
            .push_str(&format!("  br i1 {both}, label %{bad}, label %{ok}\n"));
        if modulo {
            let cont = fe.label("modcont");
            fe.body.push_str(&format!("{bad}:\n"));
            fe.store_imm(dst, 1, "0");
            fe.body.push_str(&format!("  br label %{cont}\n"));
            fe.body.push_str(&format!("{ok}:\n"));
            let q = fe.tmp();
            fe.body.push_str(&format!("  {q} = srem i64 {a}, {b}\n"));
            fe.store_reg(dst, 1, &q);
            fe.body.push_str(&format!("  br label %{cont}\n"));
            fe.body.push_str(&format!("{cont}:\n"));
        } else {
            fe.body.push_str(&format!("{bad}:\n"));
            self.emit_panic(fe, 5001, None, span)?;
            fe.body.push_str(&format!("{ok}:\n"));
            let q = fe.tmp();
            fe.body.push_str(&format!("  {q} = sdiv i64 {a}, {b}\n"));
            fe.store_reg(dst, 1, &q);
        }
        Ok(())
    }

    fn fbinop(
        &mut self,
        fe: &mut FnEmit,
        op: &str,
        dst: Value,
        args: &[Value],
    ) -> Result<(), CodegenError> {
        let a = self.as_double(fe, args[0]);
        let b = self.as_double(fe, args[1]);
        let r = fe.tmp();
        fe.body.push_str(&format!("  {r} = {op} double {a}, {b}\n"));
        let bits = self.canon_bits(fe, &r);
        fe.store_reg(dst, 2, &bits);
        Ok(())
    }

    fn fneg(&mut self, fe: &mut FnEmit, dst: Value, arg: Value) -> Result<(), CodegenError> {
        let a = self.as_double(fe, arg);
        let r = fe.tmp();
        fe.body.push_str(&format!("  {r} = fneg double {a}\n"));
        let bits = self.canon_bits(fe, &r);
        fe.store_reg(dst, 2, &bits);
        Ok(())
    }

    fn fmod(&mut self, fe: &mut FnEmit, dst: Value, args: &[Value]) -> Result<(), CodegenError> {
        self.need("jb_fmod_trunc");
        let a = self.as_double(fe, args[0]);
        let b = self.as_double(fe, args[1]);
        let r = fe.tmp();
        fe.body.push_str(&format!(
            "  {r} = call double @jb_fmod_trunc(double {a}, double {b})\n"
        ));
        let bits = self.canon_bits(fe, &r);
        fe.store_reg(dst, 2, &bits);
        Ok(())
    }

    fn as_double(&mut self, fe: &mut FnEmit, v: Value) -> String {
        let loaded = fe.load(v);
        let bits = fe.payload(&loaded);
        let slot = fe.scratch();
        fe.body
            .push_str(&format!("  store i64 {bits}, ptr {slot}, align 8\n"));
        let d = fe.tmp();
        fe.body
            .push_str(&format!("  {d} = load double, ptr {slot}, align 8\n"));
        d
    }

    fn canon_bits(&mut self, fe: &mut FnEmit, d: &str) -> String {
        let slot = fe.scratch();
        fe.body
            .push_str(&format!("  store double {d}, ptr {slot}, align 8\n"));
        let bits = fe.tmp();
        fe.body
            .push_str(&format!("  {bits} = load i64, ptr {slot}, align 8\n"));
        let nan = fe.tmp();
        fe.body
            .push_str(&format!("  {nan} = fcmp uno double {d}, {d}\n"));
        let canon = fe.tmp();
        fe.body.push_str(&format!(
            "  {canon} = select i1 {nan}, i64 u0x7ff8000000000000, i64 {bits}\n"
        ));
        canon
    }

    fn cmp(
        &mut self,
        fe: &mut FnEmit,
        func: &Func,
        kind: &str,
        dst: Value,
        args: &[Value],
    ) -> Result<(), CodegenError> {
        let ty = &func.value_tys[args[0].0 as usize];
        let i1 = match ty {
            Ty::Int | Ty::Bool => {
                let pred = match kind {
                    "eq" => "eq",
                    "ne" => "ne",
                    "lt" => "slt",
                    "le" => "sle",
                    "gt" => "sgt",
                    "ge" => "sge",
                    _ => "eq",
                };
                let la = fe.load(args[0]);
                let lb = fe.load(args[1]);
                let a = fe.payload(&la);
                let b = fe.payload(&lb);
                let t = fe.tmp();
                fe.body
                    .push_str(&format!("  {t} = icmp {pred} i64 {a}, {b}\n"));
                t
            }
            Ty::Float => {
                let pred = match kind {
                    "eq" => "oeq",
                    "ne" => "une",
                    "lt" => "olt",
                    "le" => "ole",
                    "gt" => "ogt",
                    "ge" => "oge",
                    _ => "oeq",
                };
                let a = self.as_double(fe, args[0]);
                let b = self.as_double(fe, args[1]);
                let t = fe.tmp();
                fe.body
                    .push_str(&format!("  {t} = fcmp {pred} double {a}, {b}\n"));
                t
            }
            _ => {
                self.need("jb_rt_cmp");
                let c = fe.tmp();
                fe.body.push_str(&format!(
                    "  {c} = call i32 @jb_rt_cmp(ptr %v{}, ptr %v{})\n",
                    args[0].0, args[1].0
                ));
                let pred = match kind {
                    "eq" => format!("icmp eq i32 {c}, 0"),
                    "ne" => format!("icmp ne i32 {c}, 0"),
                    "lt" => format!("icmp slt i32 {c}, 0"),
                    "le" => format!("icmp sle i32 {c}, 0"),
                    "gt" => format!("icmp sgt i32 {c}, 0"),
                    "ge" => format!("icmp sge i32 {c}, 0"),
                    _ => format!("icmp eq i32 {c}, 0"),
                };
                let t = fe.tmp();
                fe.body.push_str(&format!("  {t} = {pred}\n"));
                t
            }
        };
        fe.store_bool(dst, &i1);
        Ok(())
    }
}

impl FnEmit {
    fn note(&mut self, span: Span) {
        if self.sub_md.is_some() {
            self.span_marks.push((self.body.len(), span));
        }
    }

    fn tmp(&mut self) -> String {
        let n = self.tmp;
        self.tmp += 1;
        format!("%t{n}")
    }

    fn label(&mut self, prefix: &str) -> String {
        let n = self.label;
        self.label += 1;
        format!("{prefix}.{n}")
    }

    fn scratch(&mut self) -> String {
        if self.scratch.is_none() {
            self.scratch = Some("%fscratch".into());
        }
        self.scratch.clone().unwrap()
    }

    fn alloca_n(&mut self, n: usize) -> String {
        let name = format!("%arr{}", self.tmp);
        self.tmp += 1;
        self.prelude
            .push_str(&format!("  {name} = alloca [{n} x %jb.val], align 8\n"));
        name
    }

    fn load(&mut self, v: Value) -> String {
        let t = self.tmp();
        self.body
            .push_str(&format!("  {t} = load %jb.val, ptr %v{}, align 8\n", v.0));
        t
    }

    fn payload(&mut self, reg: &str) -> String {
        let t = self.tmp();
        self.body
            .push_str(&format!("  {t} = extractvalue %jb.val {reg}, 1\n"));
        t
    }

    fn store_imm(&mut self, dst: Value, tag: i32, bits: &str) {
        let t = self.tmp();
        self.body.push_str(&format!(
            "  {t} = insertvalue %jb.val {{ i32 {tag}, i64 0 }}, i64 {bits}, 1\n"
        ));
        self.body
            .push_str(&format!("  store %jb.val {t}, ptr %v{}, align 8\n", dst.0));
    }

    fn store_reg(&mut self, dst: Value, tag: i32, bits: &str) {
        let t = self.tmp();
        self.body.push_str(&format!(
            "  {t} = insertvalue %jb.val {{ i32 {tag}, i64 0 }}, i64 {bits}, 1\n"
        ));
        self.body
            .push_str(&format!("  store %jb.val {t}, ptr %v{}, align 8\n", dst.0));
    }

    fn store_nothing(&mut self, dst: Value) {
        self.body.push_str(&format!(
            "  store %jb.val {{ i32 0, i64 0 }}, ptr %v{}, align 8\n",
            dst.0
        ));
    }

    fn store_bool(&mut self, dst: Value, i1: &str) {
        let z = self.tmp();
        self.body
            .push_str(&format!("  {z} = zext i1 {i1} to i64\n"));
        self.store_reg(dst, 3, &z);
    }

    fn call_void(&mut self, name: &str, args: &str) {
        self.body
            .push_str(&format!("  call void @{name}({args})\n"));
    }

    fn call_direct(&mut self, fname: &str, dst: Value, args: &[Value]) {
        if args.is_empty() {
            self.body.push_str(&format!(
                "  call void {fname}(ptr %v{}, ptr null, i32 0)\n",
                dst.0
            ));
            return;
        }
        let arr = self.alloca_n(args.len());
        for (i, arg) in args.iter().enumerate() {
            let loaded = self.load(*arg);
            let p = self.tmp();
            self.body.push_str(&format!(
                "  {p} = getelementptr inbounds %jb.val, ptr {arr}, i64 {i}\n"
            ));
            self.body
                .push_str(&format!("  store %jb.val {loaded}, ptr {p}, align 8\n"));
        }
        self.body.push_str(&format!(
            "  call void {fname}(ptr %v{}, ptr {arr}, i32 {})\n",
            dst.0,
            args.len()
        ));
    }
}

impl<'a> Cg<'a> {
    fn emit_indirect(
        &mut self,
        fe: &mut FnEmit,
        dst: Value,
        args: &[Value],
    ) -> Result<(), CodegenError> {
        if args.is_empty() {
            return Err(err("indirect call is missing the function value"));
        }
        let loaded = fe.load(args[0]);
        let bits = fe.payload(&loaded);
        let fp = fe.tmp();
        fe.body
            .push_str(&format!("  {fp} = inttoptr i64 {bits} to ptr\n"));
        let rest = &args[1..];
        if rest.is_empty() {
            fe.body.push_str(&format!(
                "  call void {fp}(ptr %v{}, ptr null, i32 0)\n",
                dst.0
            ));
            return Ok(());
        }
        let arr = fe.alloca_n(rest.len());
        for (i, arg) in rest.iter().enumerate() {
            let reg = fe.load(*arg);
            let p = fe.tmp();
            fe.body.push_str(&format!(
                "  {p} = getelementptr inbounds %jb.val, ptr {arr}, i64 {i}\n"
            ));
            fe.body
                .push_str(&format!("  store %jb.val {reg}, ptr {p}, align 8\n"));
        }
        fe.body.push_str(&format!(
            "  call void {fp}(ptr %v{}, ptr {arr}, i32 {})\n",
            dst.0,
            rest.len()
        ));
        Ok(())
    }

    fn emit_entry(&mut self) -> String {
        // The process entry is `main` in rt/entry.c for hosted targets.
        // WASI clang rewrites an LLVM `main`, so the symbol stays `jb_entry`.
        // Browser wasm exports `jb_entry` and does not link entry.c.
        self.need("jb_rt_shutdown");
        let main = self
            .module
            .funcs
            .iter()
            .find(|f| f.name == "main")
            .expect("main");
        let can_fail = matches!(main.ret, Ty::Or { fail: Some(_), .. });
        let raw = if !can_fail {
            "define i32 @jb_entry() {\nentry:\n  %out = alloca %jb.val, align 8\n  call void @\"jb.user.main\"(ptr %out, ptr null, i32 0)\n  call void @jb_rt_shutdown()\n  ret i32 0\n}\n".to_string()
        } else {
            self.need("jb_rt_eprint");
            "define i32 @jb_entry() {\nentry:\n  %out = alloca %jb.val, align 8\n  call void @\"jb.user.main\"(ptr %out, ptr null, i32 0)\n  %ret = load %jb.val, ptr %out, align 8\n  %tag = extractvalue %jb.val %ret, 0\n  %is_or = icmp eq i32 %tag, 9\n  br i1 %is_or, label %chk, label %done\nchk:\n  %bits = extractvalue %jb.val %ret, 1\n  %op = inttoptr i64 %bits to ptr\n  %kind = load i32, ptr %op, align 4\n  %bad = icmp eq i32 %kind, 2\n  br i1 %bad, label %fail, label %done\nfail:\n  %pl = getelementptr inbounds i8, ptr %op, i64 8\n  call void @jb_rt_eprint(ptr %pl)\n  call void @jb_rt_shutdown()\n  ret i32 1\ndone:\n  call void @jb_rt_shutdown()\n  ret i32 0\n}\n".to_string()
        };
        self.tag_entry(raw)
    }

    fn emit_store_driver(&mut self, shape: &StoreShape) -> Result<String, CodegenError> {
        self.need("jb_rt_shutdown");
        self.need("jb_rt_scratch_reset");
        self.need("jb_rt_store_retain");
        self.need("jb_rt_store_load");
        self.need("jb_rt_emit_state");
        self.need("jb_rt_action_name_set");
        self.need("jb_rt_action_from_name");
        self.need("jb_rt_contract");
        self.need("jb_schema_reset");
        let mut ids = BTreeMap::new();
        let mut next = 0i32;
        let mut schema = String::new();
        let root = self.schema_id(&shape.state, &mut ids, &mut next, &mut schema)?;
        let action_root = self.schema_id(&shape.action, &mut ids, &mut next, &mut schema)?;
        let request_root = match &shape.request {
            Some(request) => self.schema_id(request, &mut ids, &mut next, &mut schema)?,
            None => -1,
        };
        let cases = action_cases(self.module, &shape.action)?;
        let mut names = String::new();
        for (i, (name, nfields)) in cases.iter().enumerate() {
            let g = self.cstr(name);
            names.push_str(&format!(
                "  call void @jb_rt_action_name_set(i32 {i}, ptr {g}, i32 {nfields})\n"
            ));
        }
        let init = llvm_fn("init")?;
        let update = llvm_fn("update")?;
        let effects = match &shape.request {
            Some(_) => {
                self.need("jb_rt_emit_effects");
                let request = llvm_fn("request")?;
                format!(
                    "  %req_args = alloca [1 x %jb.val], align 8\n\
  %req_a0 = getelementptr inbounds %jb.val, ptr %req_args, i64 0\n\
  %req_s0 = load %jb.val, ptr %state, align 8\n\
  store %jb.val %req_s0, ptr %req_a0, align 8\n\
  %req_out = alloca %jb.val, align 8\n\
  call void {request}(ptr %req_out, ptr %req_args, i32 1)\n\
  call void @jb_rt_emit_effects(ptr %req_out, i32 {request_root})\n"
                )
            }
            None => String::new(),
        };
        Ok(format!(
            "define i32 @jb_entry() {{\n\
entry:\n\
  call void @jb_schema_reset()\n\
{schema}\
{names}\
  call void @jb_rt_contract(i32 {root}, i32 {action_root}, i32 {request_root})\n\
  %init = alloca %jb.val, align 8\n\
  call void {init}(ptr %init, ptr null, i32 0)\n\
  call void @jb_rt_store_retain(ptr %init)\n\
  call void @jb_store_emit()\n\
  call void @jb_rt_shutdown()\n\
  ret i32 0\n\
}}\n\
\n\
define void @jb_store_dispatch(ptr %bytes, i32 %len) {{\n\
entry:\n\
  call void @jb_rt_scratch_reset()\n\
  %action = alloca %jb.val, align 8\n\
  call void @jb_rt_action_from_name(ptr %action, ptr %bytes, i32 %len)\n\
  %state = alloca %jb.val, align 8\n\
  call void @jb_rt_store_load(ptr %state)\n\
  %args = alloca [2 x %jb.val], align 8\n\
  %a0 = getelementptr inbounds %jb.val, ptr %args, i64 0\n\
  %s0 = load %jb.val, ptr %state, align 8\n\
  store %jb.val %s0, ptr %a0, align 8\n\
  %a1 = getelementptr inbounds %jb.val, ptr %args, i64 1\n\
  %e0 = load %jb.val, ptr %action, align 8\n\
  store %jb.val %e0, ptr %a1, align 8\n\
  %out = alloca %jb.val, align 8\n\
  call void {update}(ptr %out, ptr %args, i32 2)\n\
  call void @jb_rt_store_retain(ptr %out)\n\
  call void @jb_store_emit()\n\
  call void @jb_rt_scratch_reset()\n\
  ret void\n\
}}\n\
\n\
define void @jb_store_emit() {{\n\
entry:\n\
  %state = alloca %jb.val, align 8\n\
  call void @jb_rt_store_load(ptr %state)\n\
  call void @jb_rt_emit_state(ptr %state, i32 {root})\n\
{effects}\
  ret void\n\
}}\n"
        ))
    }

    fn schema_id(
        &mut self,
        ty: &Ty,
        ids: &mut BTreeMap<String, i32>,
        next: &mut i32,
        calls: &mut String,
    ) -> Result<i32, CodegenError> {
        let key = fmt_ty(ty);
        if let Some(id) = ids.get(&key).copied() {
            return Ok(id);
        }
        if *next >= 64 {
            return Err(err("state type is too large"));
        }
        let id = *next;
        *next += 1;
        ids.insert(key, id);
        self.emit_schema(id, ty, ids, next, calls)?;
        Ok(id)
    }

    fn emit_schema(
        &mut self,
        id: i32,
        ty: &Ty,
        ids: &mut BTreeMap<String, i32>,
        next: &mut i32,
        calls: &mut String,
    ) -> Result<(), CodegenError> {
        match ty {
            Ty::Int => self.schema_prim(id, 1, calls),
            Ty::Float => self.schema_prim(id, 2, calls),
            Ty::Bool => self.schema_prim(id, 3, calls),
            Ty::Text => self.schema_prim(id, 4, calls),
            Ty::Nothing => self.schema_prim(id, 5, calls),
            Ty::List(inner) => {
                let elem = self.schema_id(inner, ids, next, calls)?;
                self.need("jb_schema_list");
                calls.push_str(&format!(
                    "  call void @jb_schema_list(i32 {id}, i32 {elem})\n"
                ));
            }
            Ty::Set(inner) => {
                let elem = self.schema_id(inner, ids, next, calls)?;
                self.need("jb_schema_set");
                calls.push_str(&format!(
                    "  call void @jb_schema_set(i32 {id}, i32 {elem})\n"
                ));
            }
            Ty::Map(key, val) => {
                let k = self.schema_id(key, ids, next, calls)?;
                let v = self.schema_id(val, ids, next, calls)?;
                self.need("jb_schema_map");
                calls.push_str(&format!(
                    "  call void @jb_schema_map(i32 {id}, i32 {k}, i32 {v})\n"
                ));
            }
            Ty::Or { ok, fail } => {
                let ok_id = self.schema_id(ok, ids, next, calls)?;
                let fail_id = match fail {
                    Some(e) => self.schema_id(e, ids, next, calls)?,
                    None => -1,
                };
                self.need("jb_schema_or");
                calls.push_str(&format!(
                    "  call void @jb_schema_or(i32 {id}, i32 {ok_id}, i32 {fail_id})\n"
                ));
            }
            Ty::Named { name, args } => {
                let (params, body) = {
                    let def = self
                        .module
                        .types
                        .iter()
                        .find(|t| t.name == *name && t.params.len() == args.len())
                        .ok_or_else(|| {
                            err(format!("state type {name} is not a record or an enum"))
                        })?;
                    (def.params.clone(), def.body.clone())
                };
                self.need("jb_schema_name");
                let type_name = self.cstr(name);
                calls.push_str(&format!(
                    "  call void @jb_schema_name(i32 {id}, ptr {type_name})\n"
                ));
                match body {
                    TypeBody::Record { fields } => {
                        if fields.len() > 256 {
                            return Err(err("state type is too large"));
                        }
                        let mut kids = Vec::new();
                        for (n, t) in fields {
                            let st = subst_ty(&t, &params, args);
                            let cid = self.schema_id(&st, ids, next, calls)?;
                            kids.push((n, cid));
                        }
                        self.need("jb_schema_record");
                        calls.push_str(&format!(
                            "  call void @jb_schema_record(i32 {id}, i32 {})\n",
                            kids.len()
                        ));
                        self.need("jb_schema_field");
                        for (i, (n, cid)) in kids.iter().enumerate() {
                            let g = self.cstr(n);
                            calls.push_str(&format!(
                                "  call void @jb_schema_field(i32 {id}, i32 {i}, ptr {g}, i32 {cid})\n"
                            ));
                        }
                    }
                    TypeBody::Enum { cases } => {
                        if cases.len() > 128 {
                            return Err(err("state type is too large"));
                        }
                        let mut prepared = Vec::new();
                        for case in cases {
                            if case.fields.len() > 256 {
                                return Err(err("state type is too large"));
                            }
                            let mut kids = Vec::new();
                            for (n, t) in &case.fields {
                                let st = subst_ty(t, &params, args);
                                let cid = self.schema_id(&st, ids, next, calls)?;
                                kids.push((n.clone(), cid));
                            }
                            prepared.push((case.name, kids));
                        }
                        self.need("jb_schema_enum");
                        calls.push_str(&format!(
                            "  call void @jb_schema_enum(i32 {id}, i32 {})\n",
                            prepared.len()
                        ));
                        self.need("jb_schema_case");
                        self.need("jb_schema_case_field");
                        for (i, (name, kids)) in prepared.iter().enumerate() {
                            let g = self.cstr(name);
                            calls.push_str(&format!(
                                "  call void @jb_schema_case(i32 {id}, i32 {i}, ptr {g}, i32 {})\n",
                                kids.len()
                            ));
                            for (f, (n, cid)) in kids.iter().enumerate() {
                                let fg = self.cstr(n);
                                calls.push_str(&format!(
                                    "  call void @jb_schema_case_field(i32 {id}, i32 {i}, i32 {f}, ptr {fg}, i32 {cid})\n"
                                ));
                            }
                        }
                    }
                }
            }
            Ty::Never | Ty::Func { .. } | Ty::Param(_) | Ty::Var(_) => {
                return Err(err("state type cannot be serialized"));
            }
        };
        Ok(())
    }

    fn schema_prim(&mut self, id: i32, kind: i32, calls: &mut String) {
        self.need("jb_schema_prim");
        calls.push_str(&format!(
            "  call void @jb_schema_prim(i32 {id}, i32 {kind})\n"
        ));
    }

    fn tag_entry(&mut self, raw: String) -> String {
        if self.dbg.is_none() {
            return raw;
        }
        let (file, line, col) = {
            let main = self
                .module
                .funcs
                .iter()
                .find(|f| f.name == "main")
                .expect("main");
            (
                span_file(self.module, &main.span),
                main.span.line,
                main.span.col,
            )
        };
        let sub = self
            .dbg
            .as_mut()
            .unwrap()
            .subprogram("jb_entry", "jb_entry", &file, line);
        let loc = self.dbg.as_mut().unwrap().location(sub, &file, line, col);
        let raw = raw.replacen(
            "define i32 @jb_entry() {",
            &format!("define i32 @jb_entry() !dbg !{sub} {{"),
            1,
        );
        crate::dbg_ir::tag_instructions(&raw, loc)
    }
}

fn span_file(module: &Module, span: &Span) -> String {
    if span.file.is_empty() {
        module.name.clone()
    } else {
        span.file.clone()
    }
}

fn prelude_fn(name: &str) -> Option<(&'static str, usize)> {
    Some(match name {
        "Text.count" => ("jb_rt_text_count", 1),
        "Text.isEmpty" => ("jb_rt_text_empty", 1),
        "Int.parse" => ("jb_rt_int_parse", 1),
        "Float.parse" => ("jb_rt_float_parse", 1),
        "min" => ("jb_rt_min", 2),
        "max" => ("jb_rt_max", 2),
        "split" => ("jb_rt_text_split", 2),
        "startsWith" => ("jb_rt_text_starts", 2),
        "endsWith" => ("jb_rt_text_ends", 2),
        "contains" => ("jb_rt_contains", 2),
        "replace" => ("jb_rt_text_replace", 3),
        "at" => ("jb_rt_list_at", 2),
        "map" => ("jb_rt_or_map", 2),
        "rt.abs" => ("jb_rt_abs", 1),
        "rt.asFloat" => ("jb_rt_as_float", 1),
        "rt.asText" => ("jb_rt_as_text", 1),
        "rt.floor" => ("jb_rt_floor", 1),
        "rt.ceil" => ("jb_rt_ceil", 1),
        "rt.rounded" => ("jb_rt_rounded", 1),
        "rt.isNothing" => ("jb_rt_is_nothing", 1),
        "Text.trimmed" => ("jb_rt_text_trimmed", 1),
        "Text.lines" => ("jb_rt_text_lines", 1),
        "List.indexed" => ("jb_rt_list_indexed", 1),
        "tryMap" => ("jb_rt_list_trymap", 2),
        "scan" => ("jb_rt_list_scan", 3),
        "fixed" => ("jb_rt_float_fixed", 2),
        "cryptoProve" => ("jb_rt_crypto_prove", 0),
        _ => return None,
    })
}

fn action_cases(module: &Module, ty: &Ty) -> Result<Vec<(String, usize)>, CodegenError> {
    let Ty::Named { name, args } = ty else {
        return Err(err("the action type must be an enum"));
    };
    if !args.is_empty() {
        return Err(err("the action type must be an enum"));
    }
    let def = module
        .types
        .iter()
        .find(|t| t.name == *name && t.params.is_empty())
        .ok_or_else(|| err(format!("unknown action type {name}")))?;
    let TypeBody::Enum { cases } = &def.body else {
        return Err(err("the action type must be an enum"));
    };
    if cases.len() > 256 {
        return Err(err("state type is too large"));
    }
    Ok(cases
        .iter()
        .map(|c| (c.name.clone(), c.fields.len()))
        .collect())
}

fn subst_ty(ty: &Ty, params: &[String], args: &[Ty]) -> Ty {
    match ty {
        Ty::Param(name) => params
            .iter()
            .position(|p| p == name)
            .map(|i| args[i].clone())
            .unwrap_or_else(|| ty.clone()),
        Ty::List(t) => Ty::list(subst_ty(t, params, args)),
        Ty::Map(k, v) => Ty::map(subst_ty(k, params, args), subst_ty(v, params, args)),
        Ty::Set(t) => Ty::set(subst_ty(t, params, args)),
        Ty::Or { ok, fail } => Ty::Or {
            ok: Box::new(subst_ty(ok, params, args)),
            fail: fail.as_ref().map(|e| Box::new(subst_ty(e, params, args))),
        },
        Ty::Named { name, args: inner } => Ty::named(
            name.clone(),
            inner.iter().map(|t| subst_ty(t, params, args)).collect(),
        ),
        Ty::Func { params: ps, ret } => Ty::func(
            ps.iter().map(|t| subst_ty(t, params, args)).collect(),
            subst_ty(ret, params, args),
        ),
        other => other.clone(),
    }
}

fn llvm_fn(name: &str) -> Result<String, CodegenError> {
    if name.contains('"') || name.contains('\\') {
        return Err(err(format!(
            "function name {name} cannot be an llvm identifier"
        )));
    }
    Ok(format!("@\"jb.user.{name}\""))
}

fn i64_lit(n: i64) -> String {
    if n == i64::MIN {
        "u0x8000000000000000".into()
    } else {
        n.to_string()
    }
}

fn llvm_cstr(bytes: &[u8]) -> String {
    let mut out = String::new();
    for &b in bytes {
        match b {
            b'\\' => out.push_str("\\\\"),
            b'"' => out.push_str("\\22"),
            b'\n' => out.push_str("\\0A"),
            b'\t' => out.push_str("\\09"),
            b'\r' => out.push_str("\\0D"),
            32..=126 => out.push(b as char),
            other => out.push_str(&format!("\\{other:02X}")),
        }
    }
    out.push_str("\\00");
    out
}

fn field_index(module: &Module, ty: &Ty, field: &str) -> Result<i32, CodegenError> {
    let Ty::Named { name, .. } = ty else {
        return Err(err(format!("field {field} is not on a named record")));
    };
    let def = module
        .types
        .iter()
        .find(|t| t.name == *name)
        .ok_or_else(|| err(format!("unknown type {name}")))?;
    let TypeBody::Record { fields } = &def.body else {
        return Err(err(format!("{name} is not a record")));
    };
    let index = fields
        .iter()
        .position(|(n, _)| n == field)
        .ok_or_else(|| err(format!("{name} has no field {field}")))?;
    Ok(index as i32)
}

fn enum_case_index(module: &Module, ty: &str, case: &str) -> Result<i32, CodegenError> {
    let def = module
        .types
        .iter()
        .find(|t| t.name == ty)
        .ok_or_else(|| err(format!("unknown type {ty}")))?;
    let TypeBody::Enum { cases } = &def.body else {
        return Err(err(format!("{ty} is not an enum")));
    };
    let index = cases
        .iter()
        .position(|c| c.name == case)
        .ok_or_else(|| err(format!("{ty} has no case {case}")))?;
    Ok(index as i32)
}

fn enum_field_index(
    module: &Module,
    ty: &Ty,
    case: &str,
    field: &str,
) -> Result<i32, CodegenError> {
    let Ty::Named { name, .. } = ty else {
        return Err(err(format!("enum field {field} is not on a named type")));
    };
    let def = module
        .types
        .iter()
        .find(|t| t.name == *name)
        .ok_or_else(|| err(format!("unknown type {name}")))?;
    let TypeBody::Enum { cases } = &def.body else {
        return Err(err(format!("{name} is not an enum")));
    };
    let found = cases
        .iter()
        .find(|c| c.name == case)
        .ok_or_else(|| err(format!("{name} has no case {case}")))?;
    let index = found
        .fields
        .iter()
        .position(|(n, _)| n == field)
        .ok_or_else(|| err(format!("{case} has no field {field}")))?;
    Ok(index as i32)
}
