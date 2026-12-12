//! `jb-fmt` reprints a junebug file in canonical layout.
//!
//! `jb-fmt FILE` writes the formatted text to stdout.
//! `jb-fmt --write FILE` replaces the file.
//! `jb-fmt --check FILE` exits 1 when the file is not already canonical.

use jb_fmt::{format_source, FmtError};
use std::env;
use std::fs;
use std::io::{self, Read, Write};
use std::process::exit;

fn main() {
    let mut check = false;
    let mut write = false;
    let mut files = Vec::new();
    for arg in env::args().skip(1) {
        match arg.as_str() {
            "--check" => check = true,
            "--write" | "-w" => write = true,
            "-h" | "--help" => {
                println!("usage: jb-fmt [--check | --write] [FILE...]");
                return;
            }
            other if other.starts_with('-') => {
                eprintln!("unknown flag {other}");
                exit(2);
            }
            other => files.push(other.to_string()),
        }
    }
    if files.is_empty() {
        let mut src = String::new();
        io::stdin().read_to_string(&mut src).unwrap_or_else(|e| {
            eprintln!("{e}");
            exit(1);
        });
        match format_source(&src) {
            Ok(out) => finish_stdout(&src, &out, check),
            Err(e) => fail(e),
        }
        return;
    }
    if files.len() > 1 && !check && !write {
        eprintln!("pass --write or --check when formatting more than one file");
        exit(2);
    }
    let mut dirty = false;
    for path in &files {
        let src = fs::read_to_string(path).unwrap_or_else(|e| {
            eprintln!("{path}: {e}");
            exit(1);
        });
        let out = match format_source(&src) {
            Ok(out) => out,
            Err(e) => {
                eprintln!("{path}:{}: {} {}", e.line, e.code, e.message);
                exit(1);
            }
        };
        if check {
            if out != src {
                eprintln!("{path} is not formatted");
                dirty = true;
            }
        } else if write {
            if out != src {
                fs::write(path, &out).unwrap_or_else(|e| {
                    eprintln!("{path}: {e}");
                    exit(1);
                });
            }
        } else {
            print!("{out}");
            let _ = io::stdout().flush();
        }
    }
    if dirty {
        exit(1);
    }
}

fn finish_stdout(src: &str, out: &str, check: bool) {
    if check {
        if out != src {
            eprintln!("stdin is not formatted");
            exit(1);
        }
        return;
    }
    print!("{out}");
    let _ = io::stdout().flush();
}

fn fail(e: FmtError) -> ! {
    eprintln!("{}: {} {}", e.line, e.code, e.message);
    exit(1);
}
