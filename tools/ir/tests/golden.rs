//! Frontend snapshots: tokens, parse tree, types, and textual IR.
//!
//! `JB_UPDATE=1` rewrites the files under `tests/golden/`.

use jb_ir::compile;
use std::fs;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

fn cases() -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let repo = root();
    for (name, rel) in [
        ("01-hello", "examples/01-hello/main.jb"),
        ("06-words", "examples/06-words/main.jb"),
    ] {
        let src = fs::read_to_string(repo.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
        out.push((name.into(), rel.into(), src));
    }
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut files: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    for path in files {
        if path.extension().and_then(|s| s.to_str()) != Some("jb") {
            continue;
        }
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let rel = format!("tools/ir/tests/fixtures/{name}.jb");
        let src = fs::read_to_string(&path).unwrap();
        out.push((name, rel, src));
    }
    out
}

fn check(name: &str, file: &str, src: &str) {
    let compiled = compile(src, file).unwrap_or_else(|e| panic!("{name}: {e}"));
    let update = std::env::var_os("JB_UPDATE").is_some();
    let dir = golden_dir();
    if update {
        fs::create_dir_all(&dir).unwrap();
    }
    let parts = [
        ("tok", compiled.tokens),
        ("tree", compiled.tree),
        ("types", compiled.types),
        ("ir", compiled.module.to_string()),
    ];
    for (suffix, got) in parts {
        let path = dir.join(format!("{name}.{suffix}"));
        if update {
            fs::write(&path, &got).unwrap();
            continue;
        }
        let want = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(want, got, "{}", path.display());
    }
}

#[test]
fn frontend_goldens() {
    for (name, file, src) in cases() {
        check(&name, &file, &src);
    }
}
