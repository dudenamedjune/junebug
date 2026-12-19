use jb_codegen::{emit_llvm, Target};
use jb_ir::{compile, Block, Func, Inst, Module, Op, Span, Term, Ty, Value};
use std::fs;
use std::path::PathBuf;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn emit_example(rel: &str) -> String {
    let path = repo().join(rel);
    let src = fs::read_to_string(&path).unwrap();
    let compiled = compile(&src, rel).unwrap();
    emit_llvm(&compiled.module, Target::X86_64PcLinuxGnu).unwrap()
}

fn golden(name: &str, rel: &str) {
    let ll = emit_example(rel);
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(format!("{name}.ll"));
    if std::env::var("JB_UPDATE_GOLDEN").is_ok() {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, &ll).unwrap();
    }
    let want = fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "missing golden {} ({e}). re-run with JB_UPDATE_GOLDEN=1",
            path.display()
        )
    });
    assert_eq!(ll, want, "llvm ir for {name} drifted");
}

#[test]
fn hello_llvm_matches_golden() {
    golden("01-hello", "examples/01-hello/main.jb");
}

#[test]
fn words_llvm_matches_golden() {
    let ll = emit_example("examples/06-words/main.jb");
    assert!(ll.contains("call { i64, i1 } @llvm.sadd.with.overflow.i64"));
    assert!(ll.contains("call { i64, i1 } @llvm.ssub.with.overflow.i64"));
    assert!(!ll.contains(" sdiv "));
    assert!(!ll.contains(" srem "));
    assert!(!ll.contains(" add nsw "));
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden/06-words.ll");
    if std::env::var("JB_UPDATE_GOLDEN").is_ok() {
        fs::write(&path, &ll).unwrap();
    }
    let want = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("missing golden {} ({e})", path.display()));
    assert_eq!(ll, want);
}

#[test]
fn browser_triple_is_unknown() {
    let path = repo().join("examples/01-hello/main.jb");
    let src = fs::read_to_string(&path).unwrap();
    let compiled = compile(&src, "examples/01-hello/main.jb").unwrap();
    let ll = emit_llvm(&compiled.module, Target::Wasm32Unknown).unwrap();
    assert!(ll.contains("target triple = \"wasm32-unknown-unknown\""));
    assert!(ll.contains("call void @jb_rt_shutdown()"));
    assert!(!ll.contains("wasi"));
    assert!(!ll.contains("jb_rt_paint"));
    assert!(!ll.contains("jb_rt_emit_state"));
    assert!(!ll.contains("jb_rt_event"));
}

#[test]
fn enum_llvm_lowers_cases() {
    let path = repo().join("tools/ir/tests/fixtures/enums.jb");
    let src = fs::read_to_string(&path).unwrap();
    let compiled = compile(&src, "enums.jb").unwrap();
    let ll = emit_llvm(&compiled.module, Target::X86_64PcLinuxGnu).unwrap();
    assert!(ll.contains("call void @jb_rt_enum_new("));
    assert!(ll.contains("call void @jb_rt_enum_tag("));
    assert!(ll.contains("call void @jb_rt_enum_field("));
    assert!(ll.contains("i32 2"));
}

#[test]
fn wasm_triple_is_wasip1() {
    let ll = {
        let path = repo().join("examples/01-hello/main.jb");
        let src = fs::read_to_string(path).unwrap();
        let compiled = compile(&src, "examples/01-hello/main.jb").unwrap();
        emit_llvm(&compiled.module, Target::Wasm32Wasip1).unwrap()
    };
    assert!(ll.contains("target triple = \"wasm32-unknown-wasip1\""));
    assert!(ll.contains("define i32 @jb_entry()"));
}

#[test]
fn div_and_mod_check_before_the_instruction() {
    let module = divmod_module();
    let ll = emit_llvm(&module, Target::X86_64PcLinuxGnu).unwrap();
    let div = slice_fn(&ll, "jb.user.div");
    assert!(div.contains("icmp eq i64"));
    assert!(div.contains("call void @jb_rt_panic(i32 5003"));
    assert!(div.contains("u0x8000000000000000"));
    assert!(div.contains("call void @jb_rt_panic(i32 5001"));
    let sdiv_at = div.find(" sdiv ").expect("sdiv");
    let check_at = div.find("u0x8000000000000000").unwrap();
    assert!(check_at < sdiv_at, "the min/-1 check is before sdiv");
    let rem = slice_fn(&ll, "jb.user.mod");
    assert!(rem.contains("call void @jb_rt_panic(i32 5003"));
    assert!(rem.contains("u0x8000000000000000"));
    let srem_at = rem.find(" srem ").expect("srem");
    let zero_store = rem.find("i64 0, 1").expect("zero result");
    assert!(
        zero_store < srem_at,
        "minimum Int modulo -1 stores 0 and does not take srem first"
    );
}

fn slice_fn(ll: &str, name: &str) -> String {
    let start = ll.find(&format!("define void @\"{name}\"")).unwrap();
    let rest = &ll[start..];
    let end = rest.find("\ndefine ").unwrap_or(rest.len());
    rest[..end].to_string()
}

fn divmod_module() -> Module {
    Module {
        name: "divmod.jb".into(),
        adapters: vec![],
        types: vec![],
        funcs: vec![
            bin_fn("div", Op::IntDiv),
            bin_fn("mod", Op::IntMod),
            Func {
                name: "main".into(),
                type_params: vec![],
                params: vec![],
                ret: Ty::Nothing,
                value_tys: vec![Ty::Nothing],
                blocks: vec![Block {
                    params: vec![],
                    insts: vec![Inst {
                        dst: Value(0),
                        op: Op::ConstNothing,
                        args: vec![],
                        span: Span::new("divmod.jb", 1),
                    }],
                    term: Term::Return(Value(0)),
                }],
                span: Span::new("divmod.jb", 1),
            },
        ],
    }
}

fn bin_fn(name: &str, op: Op) -> Func {
    Func {
        name: name.into(),
        type_params: vec![],
        params: vec![("a".into(), Ty::Int), ("b".into(), Ty::Int)],
        ret: Ty::Int,
        value_tys: vec![Ty::Int, Ty::Int, Ty::Int],
        blocks: vec![Block {
            params: vec![],
            insts: vec![Inst {
                dst: Value(2),
                op,
                args: vec![Value(0), Value(1)],
                span: Span {
                    file: "divmod.jb".into(),
                    line: 2,
                    col: 3,
                },
            }],
            term: Term::Return(Value(2)),
        }],
        span: Span::new("divmod.jb", 1),
    }
}
