//! Canonical package bytes. Both digests cover this encoding, and nothing else.

use crate::diagnostic::{Diagnostic, Report};
use sha3::{Digest, Sha3_256};
use std::fs;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Digests {
    pub blake3: [u8; 32],
    pub sha3: [u8; 32],
}

impl Digests {
    pub fn message(self) -> [u8; 64] {
        let mut message = [0u8; 64];
        message[..32].copy_from_slice(&self.blake3);
        message[32..].copy_from_slice(&self.sha3);
        message
    }

    pub fn blake3_hex(self) -> String {
        crate::hexutil::encode(&self.blake3)
    }

    pub fn sha3_hex(self) -> String {
        crate::hexutil::encode(&self.sha3)
    }
}

pub fn digest_dir(dir: &Path, file: &str) -> Result<Digests, Report> {
    let mut files = Vec::new();
    collect(dir, "", file, &mut files)?;
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let bytes = canonical(&files);
    let blake3 = *blake3::hash(&bytes).as_bytes();
    let sha = Sha3_256::digest(&bytes);
    let mut sha3 = [0u8; 32];
    sha3.copy_from_slice(&sha);
    Ok(Digests { blake3, sha3 })
}

fn canonical(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (path, bytes) in files {
        out.extend(path.as_bytes());
        out.push(0);
        let len = u64::try_from(bytes.len()).expect("file length");
        out.extend(len.to_be_bytes());
        out.extend(bytes);
    }
    out
}

fn collect(
    dir: &Path,
    rel: &str,
    file: &str,
    out: &mut Vec<(String, Vec<u8>)>,
) -> Result<(), Report> {
    let entries = fs::read_dir(dir).map_err(|err| {
        Report::one(Diagnostic::error(
            file,
            1,
            1,
            "JB4003",
            format!("could not read the package tree: {err}."),
        ))
    })?;
    let mut entries: Vec<_> = entries.collect::<Result<Vec<_>, _>>().map_err(|err| {
        Report::one(Diagnostic::error(
            file,
            1,
            1,
            "JB4003",
            format!("could not read the package tree: {err}."),
        ))
    })?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            return Err(Report::one(Diagnostic::error(
                file,
                1,
                1,
                "JB4003",
                "a path in the package is not utf-8.",
            )));
        };
        if name.starts_with('.') || name == "target" || name == "junebug.lock" {
            continue;
        }
        let path = entry.path();
        let meta = fs::symlink_metadata(&path).map_err(|err| {
            Report::one(Diagnostic::error(
                file,
                1,
                1,
                "JB4003",
                format!("could not read `{name}`: {err}."),
            ))
        })?;
        if meta.file_type().is_symlink() {
            return Err(Report::one(Diagnostic::error(
                file,
                1,
                1,
                "JB4003",
                format!("symlinks are not hashed (`{name}`)."),
            )));
        }
        let child = if rel.is_empty() {
            name.to_string()
        } else {
            format!("{rel}/{name}")
        };
        if meta.is_dir() {
            collect(&path, &child, file, out)?;
        } else if meta.is_file() {
            let bytes = fs::read(&path).map_err(|err| {
                Report::one(Diagnostic::error(
                    file,
                    1,
                    1,
                    "JB4003",
                    format!("could not read `{child}`: {err}."),
                ))
            })?;
            out.push((child, bytes));
        }
    }
    Ok(())
}
