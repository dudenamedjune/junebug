//! Generate and check the junebug docs.
//!
//! ```text
//! cargo run --manifest-path tools/Cargo.toml -p jb-docs -- generate
//! cargo run --manifest-path tools/Cargo.toml -p jb-docs -- check
//! cargo run --manifest-path tools/Cargo.toml -p jb-conformance -- doctest
//! ```

use std::path::PathBuf;
use std::process::Command;
use std::time::Instant;

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cmd = std::env::args().nth(1).unwrap_or_else(|| "generate".into());
    match cmd.as_str() {
        "generate" => {
            let started = Instant::now();
            let files = jb_docs::site::files(&root).unwrap_or_else(|e| die(e));
            let generated = started.elapsed().as_millis();
            jb_docs::site::write(&root, &files).unwrap_or_else(|e| die(e));
            let mdbook_started = Instant::now();
            let mdbook = try_mdbook(&root);
            let mdbook_ms = mdbook_started.elapsed().as_millis();
            write_last_run(&root, generated, mdbook_ms, files.len(), &mdbook);
            println!("wrote {} files in {generated} ms", files.len());
            println!("{mdbook}");
        }
        "check" => match jb_docs::check::check(&root) {
            Ok(msg) => println!("{msg}"),
            Err(e) => die(e),
        },
        other => die(format!("use generate or check, not {other}")),
    }
}

fn try_mdbook(root: &std::path::Path) -> String {
    let dir = root.join("site-prototype/mdbook");
    match Command::new("mdbook")
        .arg("build")
        .current_dir(&dir)
        .output()
    {
        Ok(out) if out.status.success() => "mdbook build succeeded".into(),
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr);
            let tail: String = err
                .chars()
                .rev()
                .take(400)
                .collect::<String>()
                .chars()
                .rev()
                .collect();
            format!("mdbook build failed: {tail}")
        }
        Err(e) => format!("mdbook did not run: {e}"),
    }
}

fn write_last_run(
    root: &std::path::Path,
    generated_ms: u128,
    mdbook_ms: u128,
    files: usize,
    mdbook: &str,
) {
    let path = root.join("docs/prototype/last-run.txt");
    let body =
        format!("generate_ms: {generated_ms}\nmdbook_ms: {mdbook_ms}\nfiles: {files}\n{mdbook}\n");
    if let Err(e) = std::fs::write(&path, body) {
        eprintln!("last-run: {e}");
    }
}

fn die(msg: String) -> ! {
    eprintln!("{msg}");
    std::process::exit(1);
}
