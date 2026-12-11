//! The parser fuzz target's deterministic slice.
//!
//! Every `cargo test` run feeds the corpus and 64 proptest cases through
//! `jb_check::fuzz_parse`. A panic fails the test.

use proptest::prelude::*;
use proptest::test_runner::{Config, FileFailurePersistence, TestRunner};
use std::fs;
use std::path::PathBuf;

fn corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fuzz/corpus/parser")
}

#[test]
fn corpus_is_parsed() {
    let dir = corpus_dir();
    let mut files: Vec<_> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_file())
        .collect();
    files.sort();
    assert!(files.len() >= 8, "parser corpus has {} files", files.len());
    for path in files {
        let bytes = fs::read(&path).unwrap();
        jb_check::fuzz_parse(&bytes);
    }
}

#[test]
fn proptest_smoke() {
    let strategy = prop::collection::vec(any::<u8>(), 0..80);
    let mut runner = TestRunner::new(Config {
        cases: 64,
        failure_persistence: Some(Box::new(FileFailurePersistence::Off)),
        ..Config::default()
    });
    runner
        .run(&strategy, |bytes| {
            jb_check::fuzz_parse(&bytes);
            Ok(())
        })
        .unwrap_or_else(|e| panic!("parser fuzz smoke failed: {e}"));
}
