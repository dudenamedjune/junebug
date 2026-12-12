//! Path resolution and minimal version selection. Git and registry pins are parsed, not fetched.

use crate::diagnostic::{locate, Diagnostic, Report};
use crate::hash;
use crate::lock::{Lock, Locked};
use crate::manifest::{capability_granted, compose_rel, load_manifest, DepSource, Manifest};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

struct Node {
    manifest: Manifest,
    /// Source string relative to the package being resolved, `path:.` at the root.
    source: String,
    /// `junebug.toml` path relative to the resolve root, for diagnostics.
    manifest_file: String,
    dir: PathBuf,
    dependencies: Vec<String>,
}

pub fn resolve(dir: &Path) -> Result<Lock, Report> {
    let root = fs::canonicalize(dir).map_err(|_| {
        Report::one(Diagnostic::error(
            "junebug.toml",
            1,
            1,
            "JB4003",
            "the package directory was not found.",
        ))
    })?;
    let mut report = Report::new();
    let mut nodes: BTreeMap<String, Node> = BTreeMap::new();
    let mut by_canon: BTreeMap<PathBuf, String> = BTreeMap::new();
    let mut minima: BTreeMap<String, VersionNeed> = BTreeMap::new();
    let mut stack: Vec<PathBuf> = Vec::new();
    walk(
        &root,
        &root,
        ".",
        "junebug.toml",
        None,
        &mut nodes,
        &mut by_canon,
        &mut minima,
        &mut stack,
        &mut report,
    );
    if !report.is_empty() {
        return Err(report);
    }

    for (name, need) in &minima {
        let Some(node) = nodes.get(name) else {
            continue;
        };
        if node.manifest.version < need.minimum {
            report.push(Diagnostic::error(
                &need.file,
                need.line,
                need.col,
                "JB4003",
                format!(
                    "version `{}` of `{name}` is below the required minimum `{}`.",
                    node.manifest.version, need.minimum
                ),
            ));
        }
    }
    if !report.is_empty() {
        return Err(report);
    }

    let mut packages = Vec::new();
    for (name, node) in &nodes {
        let file = if node.manifest_file == "junebug.toml" {
            "junebug.toml"
        } else {
            node.manifest_file.as_str()
        };
        let digests = hash::digest_dir(&node.dir, file)?;
        let mut capabilities: Vec<String> = node.manifest.capabilities.iter().cloned().collect();
        capabilities.sort();
        let mut dependencies = node.dependencies.clone();
        dependencies.sort();
        packages.push(Locked {
            name: name.clone(),
            version: node.manifest.version,
            source: node.source.clone(),
            dependencies,
            capabilities,
            blake3: digests.blake3_hex(),
            sha3: digests.sha3_hex(),
            signature: None,
        });
    }
    packages.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Lock { packages })
}

struct VersionNeed {
    minimum: crate::version::Version,
    file: String,
    line: u32,
    col: u32,
}

#[allow(clippy::too_many_arguments)]
fn walk(
    root: &Path,
    dir: &Path,
    rel: &str,
    manifest_file: &str,
    expected_name: Option<&str>,
    nodes: &mut BTreeMap<String, Node>,
    by_canon: &mut BTreeMap<PathBuf, String>,
    minima: &mut BTreeMap<String, VersionNeed>,
    stack: &mut Vec<PathBuf>,
    report: &mut Report,
) -> Option<String> {
    let canon = match fs::canonicalize(dir) {
        Ok(path) => path,
        Err(_) => {
            let label = expected_name.unwrap_or("package");
            report.push(Diagnostic::error(
                manifest_file,
                1,
                1,
                "JB4003",
                format!("path dependency `{label}` was not found."),
            ));
            return None;
        }
    };
    if stack.iter().any(|path| path == &canon) {
        report.push(Diagnostic::error(
            manifest_file,
            1,
            1,
            "JB4002",
            format!(
                "package cycle through `{}`.",
                expected_name.unwrap_or("package")
            ),
        ));
        return None;
    }
    if let Some(existing) = by_canon.get(&canon) {
        return Some(existing.clone());
    }

    let manifest = match load_manifest(dir) {
        Ok(manifest) => manifest,
        Err(err) => {
            let mut shifted = Report::new();
            for diagnostic in err.diagnostics() {
                let mut diagnostic = diagnostic;
                diagnostic.file = manifest_file.to_string();
                shifted.push(diagnostic);
            }
            report.extend(shifted);
            return None;
        }
    };
    if let Some(expected) = expected_name {
        if manifest.name != expected {
            report.push(Diagnostic::error(
                manifest_file,
                1,
                1,
                "JB4003",
                format!(
                    "path dependency `{expected}` is package `{}`.",
                    manifest.name
                ),
            ));
            return None;
        }
    }
    if let Some(previous) = nodes.get(&manifest.name) {
        if previous.dir != canon {
            report.push(Diagnostic::error(
                manifest_file,
                1,
                1,
                "JB4003",
                format!("package `{}` resolves to two directories.", manifest.name),
            ));
            return None;
        }
    }

    let name = manifest.name.clone();
    by_canon.insert(canon.clone(), name.clone());
    stack.push(canon.clone());

    let mut dependencies = Vec::new();
    let dep_items: Vec<(String, crate::manifest::Dep)> = manifest
        .dependencies
        .iter()
        .map(|(dep_name, dep)| (dep_name.clone(), dep.clone()))
        .collect();
    for (dep_name, dep) in dep_items {
        let text = fs::read_to_string(dir.join("junebug.toml")).unwrap_or_default();
        let (line, col) = locate(&text, &dep_name);
        match &dep.source {
            DepSource::Path(path) => {
                let child_rel = compose_rel(rel, path);
                let child_dir = join_rel(root, &child_rel);
                let child_file = if child_rel == "." {
                    "junebug.toml".to_string()
                } else {
                    format!("{child_rel}/junebug.toml")
                };
                let Some(child_name) = walk(
                    root,
                    &child_dir,
                    &child_rel,
                    &child_file,
                    Some(&dep_name),
                    nodes,
                    by_canon,
                    minima,
                    stack,
                    report,
                ) else {
                    continue;
                };
                if let Some(child) = nodes.get(&child_name) {
                    for capability in &child.manifest.capabilities {
                        if !capability_granted(&manifest, &dep_name, capability) {
                            report.push(Diagnostic::error(
                                manifest_file,
                                line,
                                col,
                                "JB4001",
                                format!(
                                    "capability `{capability}` is not granted to `{dep_name}`."
                                ),
                            ));
                        }
                    }
                }
                record_minimum(
                    minima,
                    &child_name,
                    dep.minimum,
                    manifest_file,
                    &text,
                    &dep_name,
                );
                dependencies.push(child_name);
            }
            DepSource::Git { .. } => {
                report.push(Diagnostic::error(
                    manifest_file,
                    line,
                    col,
                    "JB4003",
                    format!("resolve does not fetch git dependency `{dep_name}`."),
                ));
            }
            DepSource::Registry { .. } => {
                report.push(Diagnostic::error(
                    manifest_file,
                    line,
                    col,
                    "JB4003",
                    format!("resolve does not fetch registry dependency `{dep_name}`."),
                ));
            }
        }
    }
    stack.pop();

    let source = format!("path:{rel}");
    nodes.insert(
        name.clone(),
        Node {
            manifest,
            source,
            manifest_file: manifest_file.to_string(),
            dir: canon,
            dependencies,
        },
    );
    Some(name)
}

fn record_minimum(
    minima: &mut BTreeMap<String, VersionNeed>,
    name: &str,
    minimum: crate::version::Version,
    file: &str,
    text: &str,
    dep_name: &str,
) {
    let (line, col) = locate(text, dep_name);
    match minima.get_mut(name) {
        Some(existing) if existing.minimum >= minimum => {}
        Some(existing) => {
            existing.minimum = minimum;
            existing.file = file.to_string();
            existing.line = line;
            existing.col = col;
        }
        None => {
            minima.insert(
                name.to_string(),
                VersionNeed {
                    minimum,
                    file: file.to_string(),
                    line,
                    col,
                },
            );
        }
    }
}

fn join_rel(root: &Path, rel: &str) -> PathBuf {
    let mut out = root.to_path_buf();
    if rel == "." {
        return out;
    }
    for segment in rel.split('/') {
        if segment == ".." {
            out.pop();
        } else {
            out.push(segment);
        }
    }
    out
}
