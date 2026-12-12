use jb_fmt::format_source;
use std::fs;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn examples_01_through_06_are_canonical_and_idempotent() {
    for name in [
        "01-hello",
        "02-config",
        "03-shapes",
        "04-eval",
        "05-counter",
        "06-words",
    ] {
        let src =
            fs::read_to_string(root().join(format!("../../examples/{name}/main.jb"))).unwrap();
        let got =
            format_source(&src).unwrap_or_else(|e| panic!("{name}: {} {}", e.code, e.message));
        let golden = fs::read_to_string(root().join(format!("tests/golden/{name}.jb")))
            .unwrap_or_else(|e| panic!("golden {name}: {e}"));
        assert_eq!(got, golden, "{name}");
        assert_eq!(format_source(&got).unwrap(), got, "{name} idempotent");
        assert!(
            got.contains("to ") || got.contains("type ") || got.contains("let "),
            "{name} lost v0.2 spelling"
        );
        assert!(
            !got.contains("\nSay "),
            "{name} was rewritten into a sentence"
        );
    }
}

#[test]
fn screen_golden_is_idempotent() {
    let golden = fs::read_to_string(root().join("tests/golden/screen.jb")).unwrap();
    let got = format_source(&golden).unwrap();
    assert_eq!(got, golden);
    let messy = golden.replace("Start with count at 0.", "Start   with   count   at   0.");
    assert_eq!(format_source(&messy).unwrap(), golden);
}
