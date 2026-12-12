//! `junebug.toml`. Capabilities default to empty. Install and build scripts are rejected.

use crate::diagnostic::{line_col_at, locate, Diagnostic, Report};
use crate::version::Version;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// SPEC §12.4, plus `network` and `vault`.
/// The list is sorted so lookup can use binary search.
const KNOWN_CAPABILITIES: &[&str] = &[
    "clock", "env", "fs", "network", "process", "stdin", "stdout", "vault",
];

const SCRIPT_KEYS: &[&str] = &[
    "build",
    "build-script",
    "install",
    "install-script",
    "postinstall",
    "preinstall",
    "prepare",
    "script",
    "scripts",
];

const RESERVED: &[&str] = &[
    "and", "as", "be", "else", "export", "fail", "false", "gives", "guard", "has", "if", "in",
    "is", "let", "match", "mod", "not", "nothing", "of", "or", "protocol", "self", "test", "then",
    "to", "true", "try", "type", "use", "where", "with",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bin,
    Lib,
}

impl Kind {
    fn parse(text: &str) -> Option<Self> {
        match text {
            "bin" => Some(Self::Bin),
            "lib" => Some(Self::Lib),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bin => "bin",
            Self::Lib => "lib",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DepSource {
    Path(String),
    Git { url: String, rev: String },
    Registry { url: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dep {
    pub source: DepSource,
    pub minimum: Version,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    pub name: String,
    pub version: Version,
    pub junebug: Option<String>,
    pub kind: Kind,
    /// Capabilities this package itself declares. Empty means pure.
    pub capabilities: BTreeSet<String>,
    pub test_capabilities: BTreeSet<String>,
    /// When the manifest used `capabilities = [...]`, every dependency is
    /// capped by that same list. The table form grants a dependency only
    /// what `allow-deps` names for it.
    pub flat_capabilities: bool,
    pub allow_deps: BTreeMap<String, BTreeSet<String>>,
    pub dependencies: BTreeMap<String, Dep>,
}

pub fn load_manifest(dir: &Path) -> Result<Manifest, Report> {
    let path = dir.join("junebug.toml");
    let text = fs::read_to_string(&path).map_err(|_| {
        Report::one(Diagnostic::error(
            "junebug.toml",
            1,
            1,
            "JB4003",
            "junebug.toml was not found.",
        ))
    })?;
    parse_manifest_str(&text, "junebug.toml")
}

pub fn parse_manifest_str(src: &str, file: &str) -> Result<Manifest, Report> {
    let value: toml::Value = toml::from_str(src).map_err(|err| toml_report(src, file, err))?;
    let mut report = Report::new();
    if let toml::Value::Table(table) = &value {
        reject_scripts(src, file, table, true, &mut report);
        if let Some(toml::Value::Table(package)) = table.get("package") {
            reject_scripts(src, file, package, false, &mut report);
        }
    }
    if !report.is_empty() {
        return Err(report);
    }

    let raw: RawManifest = RawManifest::deserialize(value).map_err(|err| {
        let mut mapped = toml_report(src, file, err);
        if mapped.diagnostics().len() == 1 {
            let diagnostic = &mapped.diagnostics()[0];
            if let Some(name) = unknown_field(&diagnostic.message) {
                if is_script_key(name) {
                    let (line, col) = locate(src, name);
                    mapped = Report::one(Diagnostic::error(
                        file,
                        line,
                        col,
                        "JB4003",
                        "install and build scripts are not allowed.",
                    ));
                }
            }
        }
        mapped
    })?;
    _profiles_are_ignored(&raw);

    let mut report = Report::new();
    let name = if valid_lname(&raw.package.name) {
        raw.package.name.clone()
    } else if RESERVED.contains(&raw.package.name.as_str()) {
        let (line, col) = locate(src, &format!("\"{}\"", raw.package.name));
        report.push(Diagnostic::error(
            file,
            line,
            col,
            "JB4003",
            format!("package name `{}` is a reserved word.", raw.package.name),
        ));
        String::new()
    } else {
        let (line, col) = locate(src, &format!("\"{}\"", raw.package.name));
        report.push(Diagnostic::error(
            file,
            line,
            col,
            "JB4003",
            format!("package name `{}` is not an lname.", raw.package.name),
        ));
        String::new()
    };

    let version = match Version::parse(&raw.package.version) {
        Some(version) => version,
        None => {
            let (line, col) = locate(src, &raw.package.version);
            report.push(Diagnostic::error(
                file,
                line,
                col,
                "JB4003",
                format!(
                    "version `{}` is not a major.minor.patch version.",
                    raw.package.version
                ),
            ));
            Version {
                major: 0,
                minor: 0,
                patch: 0,
            }
        }
    };

    if let Some(junebug) = &raw.package.junebug {
        if junebug.is_empty() || junebug.chars().any(|ch| ch.is_whitespace()) {
            let (line, col) = locate(src, "junebug");
            report.push(Diagnostic::error(
                file,
                line,
                col,
                "JB4003",
                "junebug version is empty.",
            ));
        }
    }

    let kind = match &raw.package.kind {
        None => Kind::Lib,
        Some(text) => match Kind::parse(text) {
            Some(kind) => kind,
            None => {
                let (line, col) = locate(src, text);
                report.push(Diagnostic::error(
                    file,
                    line,
                    col,
                    "JB4003",
                    format!("package kind `{text}` is not bin or lib."),
                ));
                Kind::Lib
            }
        },
    };

    let mut dependencies = BTreeMap::new();
    for (dep_name, dep_value) in &raw.dependencies {
        match parse_dep(src, file, dep_name, dep_value) {
            Ok(dep) => {
                dependencies.insert(dep_name.clone(), dep);
            }
            Err(diagnostic) => report.push(diagnostic),
        }
    }

    let (capabilities, test_capabilities, allow_deps, flat) = match &raw.capabilities {
        None => (BTreeSet::new(), BTreeSet::new(), BTreeMap::new(), false),
        Some(CapsField::List(list)) => {
            let set = collect_caps(src, file, list, &mut report);
            (set, BTreeSet::new(), BTreeMap::new(), true)
        }
        Some(CapsField::Table(table)) => {
            let require = collect_caps(src, file, &table.require, &mut report);
            let tests = collect_caps(src, file, &table.test_capabilities, &mut report);
            let mut allow = BTreeMap::new();
            for (dep_name, caps) in &table.allow_deps {
                if !dependencies.contains_key(dep_name) {
                    let (line, col) = locate(src, dep_name);
                    report.push(Diagnostic::error(
                        file,
                        line,
                        col,
                        "JB4003",
                        format!("allow-deps names `{dep_name}`, which is not a dependency."),
                    ));
                }
                allow.insert(dep_name.clone(), collect_caps(src, file, caps, &mut report));
            }
            (require, tests, allow, false)
        }
    };

    let manifest = Manifest {
        name,
        version,
        junebug: raw.package.junebug,
        kind,
        capabilities,
        test_capabilities,
        flat_capabilities: flat,
        allow_deps,
        dependencies,
    };
    report.into_result(manifest)
}

pub fn init(dir: &Path, name: &str, kind: Kind) -> Result<(), Report> {
    if !valid_lname(name) {
        let code = if RESERVED.contains(&name) {
            "package name `{name}` is a reserved word."
        } else {
            "package name `{name}` is not an lname."
        };
        return Err(Report::one(Diagnostic::error(
            "junebug.toml",
            1,
            1,
            "JB4003",
            code.replace("{name}", name),
        )));
    }
    let path = dir.join("junebug.toml");
    if path.exists() {
        return Err(Report::one(Diagnostic::error(
            "junebug.toml",
            1,
            1,
            "JB4003",
            "junebug.toml already exists.",
        )));
    }
    fs::create_dir_all(dir).map_err(|err| {
        Report::one(Diagnostic::error(
            "junebug.toml",
            1,
            1,
            "JB4003",
            format!("could not create the package directory: {err}."),
        ))
    })?;
    let body = format!(
        "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\njunebug = \"0.2\"\nkind = \"{}\"\n\n[capabilities]\nrequire = []\n\n[dependencies]\n",
        kind.as_str()
    );
    fs::write(&path, body).map_err(|err| {
        Report::one(Diagnostic::error(
            "junebug.toml",
            1,
            1,
            "JB4003",
            format!("could not write junebug.toml: {err}."),
        ))
    })?;
    Ok(())
}

/// A dependency capability is granted only when the parent lists it.
pub fn capability_granted(parent: &Manifest, dep_name: &str, capability: &str) -> bool {
    if parent.flat_capabilities {
        parent.capabilities.contains(capability)
    } else {
        parent
            .allow_deps
            .get(dep_name)
            .is_some_and(|granted| granted.contains(capability))
    }
}

fn parse_dep(src: &str, file: &str, name: &str, value: &toml::Value) -> Result<Dep, Diagnostic> {
    if !valid_lname(name) {
        let (line, col) = locate(src, name);
        let message = if RESERVED.contains(&name) {
            format!("dependency `{name}` is a reserved word.")
        } else {
            format!("dependency `{name}` is not an lname.")
        };
        return Err(Diagnostic::error(file, line, col, "JB4003", message));
    }
    let toml::Value::Table(table) = value else {
        let (line, col) = locate(src, name);
        return Err(Diagnostic::error(
            file,
            line,
            col,
            "JB4003",
            format!("dependency `{name}` needs a path, git, or registry source."),
        ));
    };
    for key in table.keys() {
        if !matches!(
            key.as_str(),
            "path" | "git" | "rev" | "registry" | "version"
        ) {
            let (line, col) = locate(src, key);
            let message = if is_script_key(key) {
                "install and build scripts are not allowed.".to_string()
            } else {
                format!("unknown field `{key}`.")
            };
            let code = if is_script_key(key) {
                "JB4003"
            } else {
                "JB1001"
            };
            return Err(Diagnostic::error(file, line, col, code, message));
        }
    }
    let version_text = match table.get("version").and_then(toml::Value::as_str) {
        Some(text) => text,
        None => {
            let (line, col) = locate(src, name);
            return Err(Diagnostic::error(
                file,
                line,
                col,
                "JB4003",
                format!("dependency `{name}` needs a pinned version."),
            ));
        }
    };
    let minimum = match Version::parse(version_text) {
        Some(version) => version,
        None => {
            let (line, col) = locate(src, version_text);
            return Err(Diagnostic::error(
                file,
                line,
                col,
                "JB4003",
                format!("version `{version_text}` is not a major.minor.patch version."),
            ));
        }
    };
    let path = table.get("path").and_then(toml::Value::as_str);
    let git = table.get("git").and_then(toml::Value::as_str);
    let rev = table.get("rev").and_then(toml::Value::as_str);
    let registry = table.get("registry").and_then(toml::Value::as_str);
    let sources = [path.is_some(), git.is_some(), registry.is_some()]
        .into_iter()
        .filter(|present| *present)
        .count();
    if sources != 1 {
        let (line, col) = locate(src, name);
        let message = if sources == 0 {
            format!("dependency `{name}` needs a path, git, or registry source.")
        } else {
            format!("dependency `{name}` names more than one source.")
        };
        return Err(Diagnostic::error(file, line, col, "JB4003", message));
    }
    if rev.is_some() && git.is_none() {
        let (line, col) = locate(src, "rev");
        return Err(Diagnostic::error(
            file,
            line,
            col,
            "JB4003",
            format!("dependency `{name}` has a rev without a git url."),
        ));
    }
    let source = if let Some(path) = path {
        match normalize_rel(path) {
            Ok(path) => DepSource::Path(path),
            Err(message) => {
                let (line, col) = locate(src, path);
                return Err(Diagnostic::error(
                    file,
                    line,
                    col,
                    "JB4003",
                    format!("path dependency `{name}` {message}."),
                ));
            }
        }
    } else if let Some(url) = git {
        if !http_url(url) {
            let (line, col) = locate(src, url);
            return Err(Diagnostic::error(
                file,
                line,
                col,
                "JB4003",
                format!("git dependency `{name}` needs an http url."),
            ));
        }
        let Some(rev) = rev else {
            let (line, col) = locate(src, name);
            return Err(Diagnostic::error(
                file,
                line,
                col,
                "JB4003",
                format!("git dependency `{name}` needs an exact rev."),
            ));
        };
        if !is_git_rev(rev) {
            let (line, col) = locate(src, rev);
            return Err(Diagnostic::error(
                file,
                line,
                col,
                "JB4003",
                format!("git dependency `{name}` needs a 40-character hex rev."),
            ));
        }
        DepSource::Git {
            url: url.to_string(),
            rev: rev.to_string(),
        }
    } else {
        let url = registry.expect("registry source");
        if !http_url(url) {
            let (line, col) = locate(src, url);
            return Err(Diagnostic::error(
                file,
                line,
                col,
                "JB4003",
                format!("registry dependency `{name}` needs an http url."),
            ));
        }
        DepSource::Registry {
            url: url.to_string(),
        }
    };
    Ok(Dep { source, minimum })
}

pub fn normalize_rel(path: &str) -> Result<String, &'static str> {
    if path.is_empty() {
        return Err("is empty");
    }
    if path.starts_with('/') || path.contains('\\') || path.contains(':') || path.contains('\0') {
        return Err("must be a relative path");
    }
    let mut parts: Vec<&str> = Vec::new();
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            if parts.last().copied() == Some("..") || parts.is_empty() {
                parts.push("..");
            } else {
                parts.pop();
            }
            continue;
        }
        if !segment
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '.' || ch == '_' || ch == '-')
        {
            return Err("must be a relative path");
        }
        parts.push(segment);
    }
    if parts.is_empty() {
        Ok(".".to_string())
    } else {
        Ok(parts.join("/"))
    }
}

pub fn compose_rel(base: &str, dep: &str) -> String {
    if base == "." {
        dep.to_string()
    } else {
        normalize_rel(&format!("{base}/{dep}")).unwrap_or_else(|_| format!("{base}/{dep}"))
    }
}

fn collect_caps(src: &str, file: &str, list: &[String], report: &mut Report) -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    for capability in list {
        if !is_known_capability(capability) {
            let (line, col) = locate(src, &format!("\"{capability}\""));
            report.push(Diagnostic::error(
                file,
                line,
                col,
                "JB4001",
                format!("unknown capability `{capability}`."),
            ));
            continue;
        }
        if !set.insert(capability.clone()) {
            let (line, col) = locate(src, &format!("\"{capability}\""));
            report.push(Diagnostic::error(
                file,
                line,
                col,
                "JB4001",
                format!("capability `{capability}` is declared twice."),
            ));
        }
    }
    set
}

fn is_known_capability(name: &str) -> bool {
    KNOWN_CAPABILITIES.binary_search(&name).is_ok()
}

fn valid_lname(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) if first.is_ascii_lowercase() => {}
        _ => return false,
    }
    if !chars.all(|ch| ch.is_ascii_alphanumeric()) {
        return false;
    }
    !RESERVED.contains(&name)
}

fn is_script_key(key: &str) -> bool {
    SCRIPT_KEYS.contains(&key)
}

fn http_url(url: &str) -> bool {
    (url.starts_with("https://") || url.starts_with("http://"))
        && url.len() > 8
        && !url.contains([' ', '"', '\\', '#'])
        && !url.chars().any(|ch| ch.is_control())
}

fn is_git_rev(rev: &str) -> bool {
    rev.len() == 40 && rev.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn reject_scripts(
    src: &str,
    file: &str,
    table: &toml::map::Map<String, toml::Value>,
    _top: bool,
    report: &mut Report,
) {
    for key in table.keys() {
        if is_script_key(key) {
            let (line, col) = locate(src, key);
            report.push(Diagnostic::error(
                file,
                line,
                col,
                "JB4003",
                "install and build scripts are not allowed.",
            ));
        }
    }
}

fn unknown_field(message: &str) -> Option<&str> {
    let rest = message.strip_prefix("unknown field `")?;
    rest.split('`').next()
}

fn toml_report(src: &str, file: &str, err: toml::de::Error) -> Report {
    let raw = err.message().trim();
    let (line, col) = if let Some(name) = unknown_field(raw) {
        locate(src, name)
    } else {
        err.span()
            .map(|span| line_col_at(src, span.start))
            .unwrap_or((1, 1))
    };
    let message = if let Some(name) = unknown_field(raw) {
        if is_script_key(name) {
            "install and build scripts are not allowed.".to_string()
        } else {
            format!("unknown field `{name}`.")
        }
    } else {
        let mut text = raw.replace('\n', " ");
        if !text.ends_with('.') {
            text.push('.');
        }
        if let Some(first) = text.chars().next() {
            text.replace_range(..first.len_utf8(), &first.to_lowercase().to_string());
        }
        text
    };
    let code = if message.starts_with("unknown field") {
        "JB1001"
    } else if message.starts_with("install and build") {
        "JB4003"
    } else {
        "JB1001"
    };
    Report::one(Diagnostic::error(file, line, col, code, message))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawManifest {
    package: RawPackage,
    #[serde(default)]
    dependencies: BTreeMap<String, toml::Value>,
    #[serde(default)]
    capabilities: Option<CapsField>,
    #[serde(default)]
    profiles: Option<toml::Value>,
}

fn _profiles_are_ignored(raw: &RawManifest) {
    let _ = &raw.profiles;
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPackage {
    name: String,
    version: String,
    #[serde(default)]
    junebug: Option<String>,
    #[serde(default)]
    kind: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum CapsField {
    List(Vec<String>),
    Table(RawCaps),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCaps {
    #[serde(default)]
    require: Vec<String>,
    #[serde(default, rename = "test-capabilities")]
    test_capabilities: Vec<String>,
    #[serde(default, rename = "allow-deps")]
    allow_deps: BTreeMap<String, Vec<String>>,
}
