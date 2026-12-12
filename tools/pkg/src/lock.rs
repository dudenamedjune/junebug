//! Canonical `junebug.lock`. The writer is the only encoding verify accepts.

use crate::diagnostic::{locate, Diagnostic, Report};
use crate::hexutil;
use crate::version::Version;
use serde::Deserialize;
use std::fs;
use std::path::Path;

pub const ML_DSA_PUBLIC: usize = 1952;
pub const ML_DSA_SECRET: usize = 4032;
pub const ML_DSA_SIGNATURE: usize = 3309;
pub const SLH_PUBLIC: usize = 64;
pub const SLH_SECRET: usize = 128;
pub const SLH_SIGNATURE: usize = 29792;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignatureBlock {
    pub signer: String,
    pub verifying_key: String,
    pub signature: String,
    pub root_signature: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Locked {
    pub name: String,
    pub version: Version,
    pub source: String,
    pub dependencies: Vec<String>,
    pub capabilities: Vec<String>,
    pub blake3: String,
    pub sha3: String,
    pub signature: Option<SignatureBlock>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lock {
    pub packages: Vec<Locked>,
}

impl Lock {
    pub fn render(&self) -> String {
        let mut packages = self.packages.clone();
        packages.sort_by(|a, b| a.name.cmp(&b.name));
        let mut out = String::from("version = 1\n");
        for package in &packages {
            out.push('\n');
            out.push_str("[[package]]\n");
            push_string(&mut out, "name", &package.name);
            push_string(&mut out, "version", &package.version.to_string());
            push_string(&mut out, "source", &package.source);
            push_array(&mut out, "dependencies", &package.dependencies);
            push_array(&mut out, "capabilities", &package.capabilities);
            push_string(&mut out, "blake3", &package.blake3);
            push_string(&mut out, "sha3-256", &package.sha3);
            if let Some(signature) = &package.signature {
                push_string(&mut out, "signer", &signature.signer);
                push_string(&mut out, "verifying-key", &signature.verifying_key);
                push_string(&mut out, "signature", &signature.signature);
                push_string(&mut out, "root-signature", &signature.root_signature);
            }
        }
        out
    }

    pub fn get(&self, name: &str) -> Option<&Locked> {
        self.packages.iter().find(|package| package.name == name)
    }
}

pub fn parse_lock(text: &str) -> Result<Lock, Report> {
    let raw: RawLock = toml::from_str(text).map_err(|_| {
        Report::one(Diagnostic::error(
            "junebug.lock",
            1,
            1,
            "JB4005",
            "junebug.lock could not be parsed.",
        ))
    })?;
    if raw.version != 1 {
        return Err(Report::one(Diagnostic::error(
            "junebug.lock",
            1,
            1,
            "JB4005",
            "junebug.lock version is not 1.",
        )));
    }
    let mut report = Report::new();
    let mut packages = Vec::new();
    let mut names = Vec::new();
    for package in raw.package {
        let (line, col) = locate(text, &format!("name = \"{}\"", package.name));
        if names.contains(&package.name) {
            report.push(Diagnostic::error(
                "junebug.lock",
                line,
                col,
                "JB4005",
                format!("package `{}` is locked twice.", package.name),
            ));
            continue;
        }
        names.push(package.name.clone());
        let version = match Version::parse(&package.version) {
            Some(version) => version,
            None => {
                report.push(Diagnostic::error(
                    "junebug.lock",
                    line,
                    col,
                    "JB4005",
                    format!(
                        "version `{}` of `{}` is not a major.minor.patch version.",
                        package.version, package.name
                    ),
                ));
                continue;
            }
        };
        if !valid_source(&package.source) {
            report.push(Diagnostic::error(
                "junebug.lock",
                line,
                col,
                "JB4005",
                format!("the source of `{}` is not pinned.", package.name),
            ));
            continue;
        }
        if hexutil::decode_exact(&package.blake3, 32).is_none()
            || hexutil::decode_exact(&package.sha3, 32).is_none()
        {
            report.push(Diagnostic::error(
                "junebug.lock",
                line,
                col,
                "JB4006",
                format!(
                    "the digest of `{}` does not match junebug.lock.",
                    package.name
                ),
            ));
            continue;
        }
        let signature = match signature_block(&package, line, col, &mut report) {
            Some(block) => block,
            None => continue,
        };
        let mut dependencies = package.dependencies;
        dependencies.sort();
        let mut capabilities = package.capabilities;
        capabilities.sort();
        packages.push(Locked {
            name: package.name,
            version,
            source: package.source,
            dependencies,
            capabilities,
            blake3: package.blake3,
            sha3: package.sha3,
            signature,
        });
    }
    packages.sort_by(|a, b| a.name.cmp(&b.name));
    report.into_result(Lock { packages })
}

pub fn read_lock(dir: &Path) -> Result<(String, Lock), Report> {
    let path = dir.join("junebug.lock");
    let text = fs::read_to_string(&path).map_err(|_| {
        Report::one(Diagnostic::error(
            "junebug.lock",
            1,
            1,
            "JB4005",
            "junebug.lock was not found.",
        ))
    })?;
    let lock = parse_lock(&text)?;
    Ok((text, lock))
}

pub fn write_lock(dir: &Path, lock: &Lock) -> Result<(), Report> {
    let path = dir.join("junebug.lock");
    let body = lock.render();
    let tmp = dir.join("junebug.lock.tmp");
    fs::write(&tmp, &body).map_err(|err| {
        Report::one(Diagnostic::error(
            "junebug.lock",
            1,
            1,
            "JB4005",
            format!("could not write junebug.lock: {err}."),
        ))
    })?;
    fs::rename(&tmp, &path).map_err(|err| {
        Report::one(Diagnostic::error(
            "junebug.lock",
            1,
            1,
            "JB4005",
            format!("could not write junebug.lock: {err}."),
        ))
    })?;
    Ok(())
}

fn signature_block(
    package: &RawLocked,
    line: u32,
    col: u32,
    report: &mut Report,
) -> Option<Option<SignatureBlock>> {
    let fields = [
        package.signer.as_ref(),
        package.verifying_key.as_ref(),
        package.signature.as_ref(),
        package.root_signature.as_ref(),
    ];
    let present = fields.iter().filter(|field| field.is_some()).count();
    if present == 0 {
        return Some(None);
    }
    if present != 4 {
        report.push(Diagnostic::error(
            "junebug.lock",
            line,
            col,
            "JB4006",
            format!("the signature on `{}` is incomplete.", package.name),
        ));
        return None;
    }
    let signer = package.signer.clone().expect("signer");
    let verifying_key = package.verifying_key.clone().expect("key");
    let signature = package.signature.clone().expect("signature");
    let root_signature = package.root_signature.clone().expect("root");
    if hexutil::decode_exact(&signer, 32).is_none()
        || hexutil::decode_exact(&verifying_key, ML_DSA_PUBLIC).is_none()
        || hexutil::decode_exact(&signature, ML_DSA_SIGNATURE).is_none()
        || hexutil::decode_exact(&root_signature, SLH_SIGNATURE).is_none()
    {
        report.push(Diagnostic::error(
            "junebug.lock",
            line,
            col,
            "JB4006",
            format!("the signature on `{}` does not verify.", package.name),
        ));
        return None;
    }
    Some(Some(SignatureBlock {
        signer,
        verifying_key,
        signature,
        root_signature,
    }))
}

fn valid_source(source: &str) -> bool {
    if let Some(path) = source.strip_prefix("path:") {
        return !path.is_empty() && !path.contains(['"', ' ', '\\']);
    }
    if let Some(rest) = source.strip_prefix("git+") {
        let Some((url, rev)) = rest.rsplit_once('#') else {
            return false;
        };
        return url.starts_with("http") && rev.len() == 40;
    }
    if let Some(rest) = source.strip_prefix("registry+") {
        let Some((url, version)) = rest.rsplit_once('#') else {
            return false;
        };
        return url.starts_with("http") && Version::parse(version).is_some();
    }
    false
}

fn push_string(out: &mut String, key: &str, value: &str) {
    out.push_str(key);
    out.push_str(" = \"");
    out.push_str(value);
    out.push_str("\"\n");
}

fn push_array(out: &mut String, key: &str, values: &[String]) {
    out.push_str(key);
    out.push_str(" = [");
    for (index, value) in values.iter().enumerate() {
        if index > 0 {
            out.push_str(", ");
        }
        out.push('"');
        out.push_str(value);
        out.push('"');
    }
    out.push_str("]\n");
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLock {
    version: i64,
    #[serde(default)]
    package: Vec<RawLocked>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLocked {
    name: String,
    version: String,
    source: String,
    #[serde(default)]
    dependencies: Vec<String>,
    #[serde(default)]
    capabilities: Vec<String>,
    blake3: String,
    #[serde(rename = "sha3-256")]
    sha3: String,
    #[serde(default)]
    signer: Option<String>,
    #[serde(default, rename = "verifying-key")]
    verifying_key: Option<String>,
    #[serde(default)]
    signature: Option<String>,
    #[serde(default, rename = "root-signature")]
    root_signature: Option<String>,
}
