//! Where each operator would land in LLVM and Wasm, and whether that
//! instruction is undefined or poison if the junebug panic checks are omitted.
//! Citations are the LLVM Language Reference (sdiv, srem, poison, the
//! sadd.with.overflow family) and the WebAssembly 3.0 numeric spec
//! (idiv_s, irem_s, wrapping add/sub/mul, f64 operators).

#[derive(Clone, Debug)]
pub struct Lowering {
    pub op: &'static str,
    pub llvm: &'static str,
    pub wasm: &'static str,
    /// True when the obvious instruction is UB or poison on an input junebug must reject or define.
    pub ub_or_poison: bool,
    pub note: &'static str,
}

pub fn table() -> Vec<Lowering> {
    vec![
        Lowering {
            op: "add",
            llvm: "llvm.sadd.with.overflow.i64, then a branch to the panic. Plain `add` wraps. `add nsw` is poison on overflow.",
            wasm: "i64.add, which wraps mod 2^64 and does not trap",
            ub_or_poison: true,
            note: "The C/clang lowering of signed `+` is `add nsw`, poison on overflow, which is not a catchable panic. Wasm `i64.add` is defined and wrong for JB5001 unless a check is emitted in front of it. Checked lowering is not UB.",
        },
        Lowering {
            op: "sub",
            llvm: "llvm.ssub.with.overflow.i64. `sub nsw` is poison on overflow.",
            wasm: "i64.sub, wrapping",
            ub_or_poison: true,
            note: "Same split as add. `sub nsw` of 0 and Int.min is the unary-minus case.",
        },
        Lowering {
            op: "mul",
            llvm: "llvm.smul.with.overflow.i64. `mul nsw` is poison on overflow.",
            wasm: "i64.mul, wrapping",
            ub_or_poison: true,
            note: "Same split as add.",
        },
        Lowering {
            op: "neg",
            llvm: "llvm.ssub.with.overflow.i64(0, x). `sub nsw` is poison when x is Int.min.",
            wasm: "no i64.neg. i64.sub of 0 and x wraps, so Int.min stays Int.min",
            ub_or_poison: true,
            note: "§8.1 makes -Int.min JB5001. Both targets need an explicit check. Wasm wraps; it does not trap.",
        },
        Lowering {
            op: "div",
            llvm: "sdiv. Division by zero is undefined behavior. Overflow, the example being Int.min / -1, is also undefined behavior.",
            wasm: "i64.div_s. Traps on divisor 0 and on Int.min / -1. The trap reasons differ (divide by zero vs overflow).",
            ub_or_poison: true,
            note: "LLVM sdiv is UB, not a trap, so it cannot implement JB5003 or JB5001 without a check in front. Wasm's trap is defined. It still cannot name JB5001 versus JB5003 unless the embedder reads the trap reason. The spec itself leaves Int.min / -1 ambiguous (int-div-min).",
        },
        Lowering {
            op: "mod",
            llvm: "srem. Division by zero is undefined behavior. LangRef also makes Int.min % -1 undefined behavior, so srem can be lowered to an instruction that returns both quotient and remainder.",
            wasm: "i64.rem_s. Traps only on divisor 0. Int.min rem -1 is 0 and does not trap.",
            ub_or_poison: true,
            note: "Unchecked srem is UB on both holes the spec leaves open (mod 0, Int.min mod -1). Wasm is defined on Int.min mod -1 and returns 0, which is reading A of int-mod-min. If reading B (JB5001) is chosen, Wasm needs an explicit check because it does not trap.",
        },
        Lowering {
            op: "lt/le/gt/ge on Int",
            llvm: "icmp slt / sle / sgt / sge",
            wasm: "i64.lt_s / le_s / gt_s / ge_s",
            ub_or_poison: false,
            note: "Total signed order. No overflow.",
        },
        Lowering {
            op: "is/isnot on Int",
            llvm: "icmp eq / ne",
            wasm: "i64.eq / ne",
            ub_or_poison: false,
            note: "No overflow.",
        },
        Lowering {
            op: "is/isnot on Float",
            llvm: "fcmp oeq / une. oeq is false if either operand is NaN. ueq would make `nan is nan` true, which §9.6 forbids.",
            wasm: "f64.eq / ne. Both are false when either operand is NaN. f64.eq of -0.0 and 0.0 is 1.",
            ub_or_poison: false,
            note: "Not UB. The wrong fcmp predicate (ueq, uno) violates §9.6 without being poison. This is the one float comparison the spec actually states.",
        },
        Lowering {
            op: "lt/le/gt/ge on Float",
            llvm: "fcmp olt / ole / ogt / oge if the IEEE unordered reading is chosen. NaN yields false. olt of -0.0 and 0.0 is false.",
            wasm: "f64.lt / le / gt / ge, same IEEE unordered compare",
            ub_or_poison: false,
            note: "Not UB. The spec does not say this is the operation (float-cmp). `fcmp ult` would treat NaN as ordered and would be a silent wrong answer, not poison.",
        },
        Lowering {
            op: "Float + - * /",
            llvm: "fadd / fsub / fmul / fdiv. No undefined behavior. Overflow is ±inf. Division by zero is ±inf.",
            wasm: "f64.add / sub / mul / div. Same IEEE defaults. No trap.",
            ub_or_poison: false,
            note: "Not UB or poison. If §9.8 is read as panicking on float overflow and division by zero, both instructions are the wrong semantics unless a check is added. NaN payloads differ between x86, SoftFloat and Wasm's canonical NaN; the spec says nothing about payloads.",
        },
        Lowering {
            op: "and/or",
            llvm: "a conditional branch. `and`/`or` on i1 evaluates both operands, because both are already values.",
            wasm: "br_if. i32.and / i32.or also evaluate both.",
            ub_or_poison: false,
            note: "The bitwise instructions are not UB, and they violate §9.3. If the right operand contains an sdiv, forcing it to run turns a skipped panic into LLVM undefined behavior. The branch is the check.",
        },
        Lowering {
            op: "not",
            llvm: "xor i1, true",
            wasm: "i32.eqz, or i32.xor with 1",
            ub_or_poison: false,
            note: "No overflow. Operand must already be Bool; that check is in the type checker (the bool-operand gap).",
        },
        Lowering {
            op: "orelse / try / fail",
            llvm: "conditional branch and return. No arithmetic instruction.",
            wasm: "br_if and return",
            ub_or_poison: false,
            note: "Control transfers. No poison. The type rules are the orelse and try gaps, not the instructions.",
        },
        Lowering {
            op: "Text + and ordered compare",
            llvm: "no arithmetic instruction. A length-checked copy, then icmp of scalar values.",
            wasm: "memory copy and a loop of i32 comparisons of scalars",
            ub_or_poison: false,
            note: "A missing length check is a memory-safety bug in the runtime, not an instruction that is poison on a defined input. Scalar order is not a locale compare and not a UTF-16 code-unit compare.",
        },
        Lowering {
            op: "List +",
            llvm: "allocate and copy. No arithmetic flag.",
            wasm: "memory copy",
            ub_or_poison: false,
            note: "§14.3. Map and Set have no `+`.",
        },
        Lowering {
            op: "structural is",
            llvm: "field-wise icmp / fcmp oeq / memcmp of scalars. No single instruction.",
            wasm: "the same, in a loop",
            ub_or_poison: false,
            note: "Map and Set are the equality gaps. A function value is rejected before lowering (JB2003, §9.6).",
        },
    ]
}

pub fn markdown() -> String {
    let mut out = String::from("| op | llvm | wasm | UB or poison if unchecked | note |\n|---|---|---|---|---|\n");
    for row in table() {
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} |\n",
            row.op,
            row.llvm.replace('|', "/"),
            row.wasm.replace('|', "/"),
            if row.ub_or_poison { "yes" } else { "no" },
            row.note.replace('|', "/")
        ));
    }
    out
}
