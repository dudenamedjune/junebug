//! The column fixture is wrong on purpose. The suite does not walk this directory.
use jb_conformance::{check_source, run_negative, Export, Vocabulary};
use std::fs;
use std::path::PathBuf;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn fixture() -> PathBuf {
    repo().join("tools/conformance/tests/fixtures/wrong-column.jb")
}

fn assert_golden(name: &str, actual: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    if std::env::var_os("JB_UPDATE").is_some() {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, actual).unwrap();
        return;
    }
    let expected = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(expected, actual, "golden {name}");
}

#[test]
fn existing_negatives_still_pass() {
    let root = repo();
    let last = fs::read_to_string(root.join("conformance/last-run.txt")).unwrap();
    let mut files: Vec<_> = fs::read_dir(root.join("conformance/negative"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("jb"))
        .collect();
    files.sort();
    assert!(!files.is_empty());
    for path in files {
        let report = run_negative(&path, &root).unwrap();
        assert!(report.ok, "{}", report.line);
        assert!(report.vocabulary.is_none());
        assert!(
            last.lines().any(|l| l == report.line),
            "line drifted: {}",
            report.line
        );
    }
}

#[test]
fn wrong_column_fails_and_the_package_passes_through() {
    let root = repo();
    let path = fixture();
    let wrong = run_negative(&path, &root).unwrap();
    assert!(!wrong.ok, "{}", wrong.line);
    let vocab = wrong.vocabulary.clone().expect("sidecar loaded");
    assert_eq!(
        vocab,
        Vocabulary {
            schema: 1,
            name: "counter".into(),
            version: "0.1.0".into(),
            exports: vec![Export {
                english: "increment".into(),
                kind: "action".into(),
                symbol: "increment".into(),
            }],
        }
    );

    let src = fs::read_to_string(&path).unwrap();
    let file = "tools/conformance/tests/fixtures/wrong-column.jb";
    // `var` is at column 3. The fixture says column 1.
    let right_src = src.replacen("-- expect: JB1003 3:1\n", "-- expect: JB1003 3:3\n", 1);
    assert_ne!(right_src, src);
    let right = check_source(&right_src, "wrong-column.jb", file, Some(vocab.clone()));
    assert!(right.ok, "{}", right.line);
    assert_eq!(right.vocabulary.as_ref(), Some(&vocab));

    let code_src = src.replacen("-- expect: JB1003 3:1\n", "-- expect: JB1003\n", 1);
    let code = check_source(&code_src, "wrong-column.jb", file, Some(vocab));
    assert!(code.ok, "{}", code.line);

    let actual = format!("{}\n{}\n{}\n", wrong.line, right.line, code.line);
    assert_golden("column.txt", &actual);
}
