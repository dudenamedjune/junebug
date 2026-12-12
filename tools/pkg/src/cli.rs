//! `jb-pkg` command line. Diagnostics are json lines on stdout when stdout is not a terminal.

use crate::diagnostic::Report;
use crate::lock;
use crate::manifest::{self, Kind};
use crate::resolve;
use crate::trust;
use std::collections::BTreeMap;
use std::io::{self, IsTerminal, Write};
use std::path::Path;

pub fn entry() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(text) => {
            let mut stdout = io::stdout().lock();
            let _ = stdout.write_all(text.as_bytes());
            0
        }
        Err(CliError::Usage(message)) => {
            eprintln!("{message}");
            2
        }
        Err(CliError::Failed(report)) => {
            let body = if json_diagnostics(&args) {
                report.to_json_lines()
            } else {
                report.to_text()
            };
            let mut stdout = io::stdout().lock();
            let _ = stdout.write_all(body.as_bytes());
            1
        }
    }
}

pub(crate) fn run(args: &[String]) -> Result<String, CliError> {
    let (diagnostics, args) = split_diagnostics(args)?;
    let _ = diagnostics;
    if args.is_empty() || args[0] == "help" || args[0] == "--help" {
        return Ok(USAGE.to_string());
    }
    let (rest, flags) = parse_flags(&args)?;
    match rest.first().map(String::as_str) {
        Some("init") => cmd_init(&rest, &flags),
        Some("resolve") => cmd_resolve(&rest, &flags),
        Some("verify") => cmd_verify(&rest, &flags),
        Some("sign") => cmd_sign(&rest, &flags),
        Some("keygen") => cmd_keygen(&rest, &flags),
        _ => Err(usage(USAGE)),
    }
}

fn cmd_init(rest: &[String], flags: &BTreeMap<String, Vec<String>>) -> Result<String, CliError> {
    allow(flags, &["name", "kind"])?;
    let dir = one_dir(&rest[1..])?;
    let name = optional(flags, "name")?.unwrap_or("app");
    let kind = match optional(flags, "kind")?.unwrap_or("lib") {
        "lib" => Kind::Lib,
        "bin" => Kind::Bin,
        other => return Err(usage(&format!("--kind is lib or bin, not {other}."))),
    };
    manifest::init(dir, name, kind)?;
    Ok("created junebug.toml\n".to_string())
}

fn cmd_resolve(rest: &[String], flags: &BTreeMap<String, Vec<String>>) -> Result<String, CliError> {
    allow(flags, &[])?;
    let dir = one_dir(&rest[1..])?;
    let lock = resolve::resolve(dir)?;
    lock::write_lock(dir, &lock)?;
    Ok("wrote junebug.lock\n".to_string())
}

fn cmd_verify(rest: &[String], flags: &BTreeMap<String, Vec<String>>) -> Result<String, CliError> {
    allow(flags, &["root", "revocation"])?;
    let dir = one_dir(&rest[1..])?;
    let root_args = flags.get("root").cloned().unwrap_or_default();
    if root_args.is_empty() {
        return Err(usage("--root is required."));
    }
    let mut roots = Vec::new();
    for path in &root_args {
        roots.extend(trust::load_roots(Path::new(path))?);
    }
    let mut revocations = Vec::new();
    for path in flags.get("revocation").cloned().unwrap_or_default() {
        revocations.push(trust::load_revocation(Path::new(&path))?);
    }
    let count = trust::verify(dir, &roots, &revocations)?;
    Ok(format!("verified {count} packages\n"))
}

fn cmd_sign(rest: &[String], flags: &BTreeMap<String, Vec<String>>) -> Result<String, CliError> {
    match rest.get(1).map(String::as_str) {
        Some("package") => {
            allow(flags, &["key", "cert"])?;
            let dir = one_dir(&rest[2..])?;
            let secret = trust::load_release_secret(Path::new(required(flags, "key")?))?;
            let cert = trust::load_cert(Path::new(required(flags, "cert")?))?;
            let lock = trust::sign_lock(dir, &secret, &cert)?;
            Ok(format!("signed {} packages\n", lock.packages.len()))
        }
        Some("release-key") => {
            allow(flags, &["root-key", "public", "out"])?;
            if rest.len() != 2 {
                return Err(usage("sign release-key does not take a directory."));
            }
            let root = trust::load_root_secret(Path::new(required(flags, "root-key")?))?;
            let public = trust::load_release_public(Path::new(required(flags, "public")?))?;
            let cert = trust::sign_release_cert(&root, &public)?;
            let out = required(flags, "out")?;
            trust::write_cert(Path::new(out), &cert)?;
            Ok(format!("wrote {out}\n"))
        }
        Some("revocation") => {
            allow(flags, &["root-key", "key-id", "out"])?;
            if rest.len() != 2 {
                return Err(usage("sign revocation does not take a directory."));
            }
            let root = trust::load_root_secret(Path::new(required(flags, "root-key")?))?;
            let key_id = required(flags, "key-id")?;
            let revocation = trust::sign_revocation(&root, key_id)?;
            let out = required(flags, "out")?;
            trust::write_revocation(Path::new(out), &revocation)?;
            Ok(format!("wrote {out}\n"))
        }
        _ => Err(usage("sign needs package, release-key, or revocation.\n")),
    }
}

fn cmd_keygen(rest: &[String], flags: &BTreeMap<String, Vec<String>>) -> Result<String, CliError> {
    allow(flags, &["secret", "public"])?;
    let secret_path = required(flags, "secret")?;
    let public_path = required(flags, "public")?;
    match rest.get(1).map(String::as_str) {
        Some("root") => {
            if rest.len() != 2 {
                return Err(usage("keygen root does not take a directory."));
            }
            let (secret, public) = trust::generate_root();
            trust::write_root_secret(Path::new(secret_path), &secret)?;
            trust::write_root_public(Path::new(public_path), &public)?;
            Ok(format!("wrote {secret_path} and {public_path}\n"))
        }
        Some("release") => {
            if rest.len() != 2 {
                return Err(usage("keygen release does not take a directory."));
            }
            let (secret, public) = trust::generate_release();
            trust::write_release_secret(Path::new(secret_path), &secret)?;
            trust::write_release_public(Path::new(public_path), &public)?;
            Ok(format!("wrote {secret_path} and {public_path}\n"))
        }
        _ => Err(usage("keygen needs root or release.\n")),
    }
}

fn json_diagnostics(args: &[String]) -> bool {
    match split_diagnostics(args) {
        Ok((Some(mode), _)) => mode == "json",
        Ok((None, _)) => !io::stdout().is_terminal(),
        Err(_) => !io::stdout().is_terminal(),
    }
}

fn split_diagnostics(args: &[String]) -> Result<(Option<String>, Vec<String>), CliError> {
    let mut mode = None;
    let mut rest = Vec::new();
    let mut index = 0;
    while index < args.len() {
        if args[index] == "--diagnostics" {
            let Some(value) = args.get(index + 1) else {
                return Err(usage("--diagnostics is json or text."));
            };
            if value != "json" && value != "text" {
                return Err(usage("--diagnostics is json or text."));
            }
            if mode.is_some() {
                return Err(usage("--diagnostics was given twice."));
            }
            mode = Some(value.clone());
            index += 2;
        } else {
            rest.push(args[index].clone());
            index += 1;
        }
    }
    Ok((mode, rest))
}

fn parse_flags(args: &[String]) -> Result<(Vec<String>, BTreeMap<String, Vec<String>>), CliError> {
    let mut rest = Vec::new();
    let mut flags: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if let Some(name) = arg.strip_prefix("--") {
            if name.is_empty() || name.contains('=') {
                return Err(usage(&format!("unknown flag {arg}.")));
            }
            let Some(value) = args.get(index + 1) else {
                return Err(usage(&format!("--{name} needs a value.")));
            };
            if value.starts_with("--") {
                return Err(usage(&format!("--{name} needs a value.")));
            }
            flags
                .entry(name.to_string())
                .or_default()
                .push(value.clone());
            index += 2;
        } else {
            rest.push(arg.clone());
            index += 1;
        }
    }
    Ok((rest, flags))
}

fn allow(flags: &BTreeMap<String, Vec<String>>, names: &[&str]) -> Result<(), CliError> {
    for key in flags.keys() {
        if !names.contains(&key.as_str()) {
            return Err(usage(&format!("unknown flag --{key}.")));
        }
    }
    Ok(())
}

fn required<'a>(flags: &'a BTreeMap<String, Vec<String>>, name: &str) -> Result<&'a str, CliError> {
    match flags.get(name).map(Vec::as_slice) {
        Some([value]) => Ok(value),
        Some(_) => Err(usage(&format!("--{name} was given twice."))),
        None => Err(usage(&format!("--{name} is required."))),
    }
}

fn optional<'a>(
    flags: &'a BTreeMap<String, Vec<String>>,
    name: &str,
) -> Result<Option<&'a str>, CliError> {
    match flags.get(name).map(Vec::as_slice) {
        Some([value]) => Ok(Some(value)),
        Some(_) => Err(usage(&format!("--{name} was given twice."))),
        None => Ok(None),
    }
}

fn one_dir(rest: &[String]) -> Result<&Path, CliError> {
    match rest {
        [] => Ok(Path::new(".")),
        [dir] => Ok(Path::new(dir)),
        _ => Err(usage("too many arguments.")),
    }
}

fn usage(message: &str) -> CliError {
    CliError::Usage(message.trim_end().to_string())
}

pub(crate) enum CliError {
    Usage(String),
    Failed(Report),
}

impl From<Report> for CliError {
    fn from(report: Report) -> Self {
        Self::Failed(report)
    }
}

const USAGE: &str = "\
jb-pkg init [--name NAME] [--kind lib|bin] [DIR]
jb-pkg resolve [DIR]
jb-pkg verify --root FILE [--root FILE] [--revocation FILE] [DIR]
jb-pkg sign package --key FILE --cert FILE [DIR]
jb-pkg sign release-key --root-key FILE --public FILE --out FILE
jb-pkg sign revocation --root-key FILE --key-id HEX --out FILE
jb-pkg keygen root --secret FILE --public FILE
jb-pkg keygen release --secret FILE --public FILE
";
