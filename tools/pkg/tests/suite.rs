//! Golden manifests, the canonical lockfile, and the post-quantum trust chain.

use jb_pkg::{
    generate_release, generate_root, init, parse_lock, parse_manifest_str, resolve, sign_lock,
    sign_release_cert, sign_revocation, verify, write_lock, DepSource, Kind, Manifest, Report,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

fn assert_golden(rel: &str, actual: &str) {
    let path = golden_dir().join(rel);
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&path, actual).unwrap();
        return;
    }
    let expected = fs::read_to_string(&path).unwrap_or_else(|_| {
        panic!(
            "missing golden {}; set UPDATE_GOLDEN=1 to write it",
            path.display()
        )
    });
    assert_eq!(expected, actual, "golden {rel}");
}

fn summary(manifest: &Manifest) -> String {
    let mut lines = Vec::new();
    lines.push(format!("name {}", manifest.name));
    lines.push(format!("version {}", manifest.version));
    lines.push(format!(
        "junebug {}",
        manifest.junebug.as_deref().unwrap_or("-")
    ));
    lines.push(format!("kind {}", manifest.kind.as_str()));
    lines.push(format!("flat {}", manifest.flat_capabilities));
    for capability in &manifest.capabilities {
        lines.push(format!("capability {capability}"));
    }
    for capability in &manifest.test_capabilities {
        lines.push(format!("test-capability {capability}"));
    }
    for (dep, caps) in &manifest.allow_deps {
        if caps.is_empty() {
            lines.push(format!("allow {dep}"));
        } else {
            let list = caps.iter().cloned().collect::<Vec<_>>().join(",");
            lines.push(format!("allow {dep} {list}"));
        }
    }
    for (name, dep) in &manifest.dependencies {
        let source = match &dep.source {
            DepSource::Path(path) => format!("path {path}"),
            DepSource::Git { url, rev } => format!("git {url} {rev}"),
            DepSource::Registry { url } => format!("registry {url}"),
        };
        lines.push(format!("dep {name} {source} minimum {}", dep.minimum));
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

fn text_of(report: &Report) -> String {
    report
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.message.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

fn expect_message(result: Result<impl std::fmt::Debug, Report>, needle: &str) -> Report {
    let report = match result {
        Ok(value) => panic!("expected `{needle}`, got {value:?}"),
        Err(report) => report,
    };
    let messages = text_of(&report);
    assert!(
        messages.contains(needle),
        "expected `{needle}` in:\n{messages}\n{}",
        report.to_json_lines()
    );
    report
}

fn lacks(report: &Report, needle: &str) {
    let messages = text_of(report);
    assert!(
        !messages.contains(needle),
        "did not expect `{needle}` in:\n{messages}"
    );
}

struct Tmp(PathBuf);

impl Tmp {
    fn new() -> Self {
        static N: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "jb-pkg-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl std::ops::Deref for Tmp {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let dest = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &dest);
        } else {
            fs::copy(entry.path(), dest).unwrap();
        }
    }
}

fn write_pkg(dir: &Path, body: &str) {
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("junebug.toml"), place_root_capabilities(body)).unwrap();
    let source = dir.join("src/lib.jb");
    if !source.exists() {
        fs::write(source, "to value\n  1\n").unwrap();
    }
}

/// A flat `capabilities = ...` line is a root key. TOML would otherwise keep
/// it inside the table above it, so tests write it before `[package]`.
fn place_root_capabilities(body: &str) -> String {
    let mut caps = Vec::new();
    let mut rest = Vec::new();
    for line in body.lines() {
        if line.starts_with("capabilities = ") {
            caps.push(line);
        } else {
            rest.push(line);
        }
    }
    let mut out = String::new();
    for line in &caps {
        out.push_str(line);
        out.push('\n');
    }
    if !caps.is_empty() {
        out.push('\n');
    }
    for (index, line) in rest.iter().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        out.push_str(line);
    }
    if body.ends_with('\n') || !body.is_empty() {
        out.push('\n');
    }
    out
}

fn flip_field(text: &str, field: &str) -> String {
    let needle = format!("{field} = \"");
    let start = text
        .find(&needle)
        .unwrap_or_else(|| panic!("missing {field}"))
        + needle.len();
    let mut bytes = text.to_string().into_bytes();
    bytes[start] = if bytes[start] == b'0' { b'1' } else { b'0' };
    String::from_utf8(bytes).unwrap()
}

#[test]
fn manifests_match_the_golden_summary() {
    let app = fs::read_to_string(golden_dir().join("workspace/app/junebug.toml")).unwrap();
    let manifest = parse_manifest_str(&app, "junebug.toml").unwrap();
    assert_eq!(manifest.kind, Kind::Bin);
    assert!(!manifest.flat_capabilities);
    assert_golden("summaries/app.txt", &summary(&manifest));

    let sources = fs::read_to_string(golden_dir().join("sources.toml")).unwrap();
    let manifest = parse_manifest_str(&sources, "junebug.toml").unwrap();
    assert!(manifest.flat_capabilities);
    assert_eq!(
        manifest.capabilities.iter().cloned().collect::<Vec<_>>(),
        vec!["fs".to_string(), "network".to_string(), "vault".to_string()]
    );
    assert_golden("summaries/sources.txt", &summary(&manifest));
}

#[test]
fn error_diagnostics_match_goldens() {
    for name in [
        "script.toml",
        "unknown-capability.toml",
        "bad-name.toml",
        "reserved.toml",
        "git-rev.toml",
        "two-sources.toml",
        "unknown-field.toml",
        "syntax.toml",
        "duplicate.toml",
    ] {
        let src = fs::read_to_string(golden_dir().join("errors").join(name)).unwrap();
        let report = parse_manifest_str(&src, "junebug.toml").expect_err(name);
        let json_name = name.replace(".toml", ".json");
        assert_golden(&format!("errors/{json_name}"), &report.to_json_lines());
    }
}

#[test]
fn init_writes_the_golden_manifest() {
    let dir = Tmp::new();
    init(&dir, "app", Kind::Lib).unwrap();
    let body = fs::read_to_string(dir.join("junebug.toml")).unwrap();
    let expected = fs::read_to_string(golden_dir().join("init.toml")).unwrap();
    assert_eq!(body, expected);
    let manifest = parse_manifest_str(&body, "junebug.toml").unwrap();
    assert!(manifest.capabilities.is_empty());
    assert!(manifest.dependencies.is_empty());
    expect_message(init(&dir, "app", Kind::Lib), "already exists");
    expect_message(init(&dir, "App", Kind::Lib), "not an lname");
    expect_message(init(&dir, "test", Kind::Lib), "reserved word");
}

#[test]
fn lockfile_is_canonical() {
    let app = golden_dir().join("workspace/app");
    let lock = resolve(&app).unwrap();
    let text = lock.render();
    assert_eq!(parse_lock(&text).unwrap().render(), text);
    assert_golden("workspace.lock", &text);

    let app_pkg = lock.get("app").unwrap();
    let mathkit = lock.get("mathkit").unwrap();
    assert_eq!(app_pkg.version.to_string(), "0.1.0");
    assert_eq!(mathkit.version.to_string(), "0.1.5");
    assert_eq!(app_pkg.source, "path:.");
    assert_eq!(mathkit.source, "path:../mathkit");
    assert_eq!(app_pkg.dependencies, vec!["mathkit".to_string()]);
    assert!(mathkit.dependencies.is_empty());
    assert_eq!(app_pkg.capabilities, vec!["stdout".to_string()]);
    assert!(mathkit.capabilities.is_empty());
    assert!(app_pkg.signature.is_none());
    assert_eq!(app_pkg.blake3.len(), 64);
    assert_eq!(app_pkg.sha3.len(), 64);
    assert!(app_pkg
        .blake3
        .bytes()
        .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase()));
}

#[test]
fn resolution_selects_versions_and_rejects_cycles() {
    let root = Tmp::new();
    write_pkg(
        &root.join("kit"),
        "[package]\nname = \"kit\"\nversion = \"0.1.5\"\ncapabilities = []\n",
    );
    write_pkg(
        &root.join("mid"),
        "[package]\nname = \"mid\"\nversion = \"0.1.0\"\n\n[dependencies]\nkit = { path = \"../kit\", version = \"0.1.5\" }\n\ncapabilities = []\n",
    );
    write_pkg(
        &root.join("app"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nmid = { path = \"../mid\", version = \"0.1.0\" }\nkit = { path = \"../kit\", version = \"0.1.0\" }\n\ncapabilities = []\n",
    );
    let lock = resolve(&root.join("app")).unwrap();
    assert_eq!(lock.get("kit").unwrap().version.to_string(), "0.1.5");
    assert_eq!(lock.get("kit").unwrap().source, "path:../kit");
    assert_eq!(lock.get("mid").unwrap().source, "path:../mid");

    write_pkg(
        &root.join("kit"),
        "[package]\nname = \"kit\"\nversion = \"0.1.4\"\ncapabilities = []\n",
    );
    expect_message(
        resolve(&root.join("app")),
        "below the required minimum `0.1.5`",
    );

    let cyc = Tmp::new();
    write_pkg(
        &cyc.join("app"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nother = { path = \"../other\", version = \"0.1.0\" }\n\ncapabilities = []\n",
    );
    write_pkg(
        &cyc.join("other"),
        "[package]\nname = \"other\"\nversion = \"0.1.0\"\n\n[dependencies]\napp = { path = \"../app\", version = \"0.1.0\" }\n\ncapabilities = []\n",
    );
    let report = expect_message(resolve(&cyc.join("app")), "package cycle through `app`");
    assert!(report.diagnostics().iter().any(|d| d.code == "JB4002"));

    let missing = Tmp::new();
    write_pkg(
        &missing,
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nmathkit = { path = \"../mathkit\", version = \"0.1.0\" }\n\ncapabilities = []\n",
    );
    expect_message(resolve(&missing), "was not found");

    let mismatch = Tmp::new();
    write_pkg(
        &mismatch.join("kit"),
        "[package]\nname = \"kit\"\nversion = \"0.1.0\"\ncapabilities = []\n",
    );
    write_pkg(
        &mismatch.join("app"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nmathkit = { path = \"../kit\", version = \"0.1.0\" }\n\ncapabilities = []\n",
    );
    expect_message(resolve(&mismatch.join("app")), "is package `kit`");

    let split = Tmp::new();
    write_pkg(
        &split.join("kit-a"),
        "[package]\nname = \"kit\"\nversion = \"0.1.0\"\ncapabilities = []\n",
    );
    write_pkg(
        &split.join("kit-b"),
        "[package]\nname = \"kit\"\nversion = \"0.2.0\"\ncapabilities = []\n",
    );
    write_pkg(
        &split.join("mid"),
        "[package]\nname = \"mid\"\nversion = \"0.1.0\"\n\n[dependencies]\nkit = { path = \"../kit-b\", version = \"0.1.0\" }\n\ncapabilities = []\n",
    );
    write_pkg(
        &split.join("app"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nkit = { path = \"../kit-a\", version = \"0.1.0\" }\nmid = { path = \"../mid\", version = \"0.1.0\" }\n\ncapabilities = []\n",
    );
    expect_message(resolve(&split.join("app")), "resolves to two directories");

    let fetched = Tmp::new();
    write_pkg(
        &fetched,
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nleftpad = { git = \"https://example.com/leftpad.git\", rev = \"0123456789abcdef0123456789abcdef01234567\", version = \"1.0.0\" }\nwidgets = { registry = \"https://packages.example/junebug\", version = \"2.1.0\" }\n\ncapabilities = []\n",
    );
    let report = expect_message(resolve(&fetched), "does not fetch git dependency `leftpad`");
    assert!(text_of(&report).contains("does not fetch registry dependency `widgets`"));

    let linked = Tmp::new();
    write_pkg(
        &linked,
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\ncapabilities = []\n",
    );
    std::os::unix::fs::symlink("lib.jb", linked.join("src/alias.jb")).unwrap();
    expect_message(resolve(&linked), "symlinks are not hashed");

    let named_build = "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nbuild = { path = \"../build\", version = \"1.2.3\" }\n";
    let manifest = parse_manifest_str(named_build, "junebug.toml").unwrap();
    assert!(matches!(
        manifest.dependencies["build"].source,
        DepSource::Path(_)
    ));

    let short = "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nleftpad = { git = \"https://example.com/leftpad.git\", rev = \"abc\", version = \"1.0.0\" }\n";
    expect_message(
        parse_manifest_str(short, "junebug.toml"),
        "40-character hex rev",
    );
}

#[test]
fn capability_boundaries() {
    let root = Tmp::new();
    write_pkg(
        &root.join("kit"),
        "[package]\nname = \"kit\"\nversion = \"0.1.0\"\ncapabilities = [\"fs\"]\n",
    );
    write_pkg(
        &root.join("app"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nkit = { path = \"../kit\", version = \"0.1.0\" }\n\ncapabilities = [\"fs\"]\n",
    );
    resolve(&root.join("app")).unwrap();

    write_pkg(
        &root.join("app"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nkit = { path = \"../kit\", version = \"0.1.0\" }\n\ncapabilities = []\n",
    );
    let report = expect_message(
        resolve(&root.join("app")),
        "capability `fs` is not granted to `kit`",
    );
    assert!(report.diagnostics().iter().any(|d| d.code == "JB4001"));

    write_pkg(
        &root.join("app"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nkit = { path = \"../kit\", version = \"0.1.0\" }\n\n[capabilities]\nrequire = [\"stdout\"]\nallow-deps = { kit = [\"fs\"] }\n",
    );
    let lock = resolve(&root.join("app")).unwrap();
    assert_eq!(
        lock.get("app").unwrap().capabilities,
        vec!["stdout".to_string()]
    );
    assert_eq!(
        lock.get("kit").unwrap().capabilities,
        vec!["fs".to_string()]
    );

    write_pkg(
        &root.join("app"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nkit = { path = \"../kit\", version = \"0.1.0\" }\n\n[capabilities]\nrequire = [\"stdout\"]\nallow-deps = { kit = [] }\n",
    );
    expect_message(resolve(&root.join("app")), "not granted to `kit`");

    let unknown = "capabilities = [\"admin\"]\n\n[package]\nname = \"app\"\nversion = \"0.1.0\"\n";
    let report = expect_message(
        parse_manifest_str(unknown, "junebug.toml"),
        "unknown capability `admin`",
    );
    assert!(report.diagnostics().iter().any(|d| d.code == "JB4001"));
}

#[test]
fn trust_chain_rejects_tampering_and_revocation() {
    let ws = Tmp::new();
    copy_dir(&golden_dir().join("workspace"), &ws);
    let app = ws.join("app");
    let unsigned = resolve(&app).unwrap();
    write_lock(&app, &unsigned).unwrap();

    let (root_sk, root_pk) = generate_root();
    let (other_sk, other_pk) = generate_root();
    let (release_sk, release_pk) = generate_release();
    let (other_release_sk, other_release_pk) = generate_release();

    let missing = expect_message(
        verify(&app, &[root_pk.clone()], &[]),
        "signature on `app` is missing",
    );
    assert!(text_of(&missing).contains("signature on `mathkit` is missing"));

    let cert = sign_release_cert(&root_sk, &release_pk).unwrap();
    let other_cert = sign_release_cert(&root_sk, &other_release_pk).unwrap();
    assert_eq!(cert.key_id.len(), 64);
    assert_eq!(cert.verifying_key.len(), 1952 * 2);
    assert_eq!(cert.root_signature.len(), 29792 * 2);
    assert_ne!(cert.key_id, other_cert.key_id);

    let signed = sign_lock(&app, &release_sk, &cert).unwrap();
    assert_eq!(signed.packages.len(), 2);
    let first_signature = signed
        .get("app")
        .unwrap()
        .signature
        .as_ref()
        .unwrap()
        .signature
        .clone();
    assert_eq!(first_signature.len(), 3309 * 2);
    assert_eq!(verify(&app, &[root_pk.clone()], &[]).unwrap(), 2);
    assert_eq!(
        verify(&app, &[other_pk.clone(), root_pk.clone()], &[]).unwrap(),
        2
    );
    let wrong_root = expect_message(
        verify(&app, &[other_pk.clone()], &[]),
        "root signature on the release key for `app` does not verify",
    );
    assert!(text_of(&wrong_root).contains("mathkit"));

    let again = sign_lock(&app, &release_sk, &cert).unwrap();
    let second_signature = again
        .get("app")
        .unwrap()
        .signature
        .as_ref()
        .unwrap()
        .signature
        .clone();
    assert_ne!(
        first_signature, second_signature,
        "ML-DSA-65 signatures are hedged"
    );
    assert_eq!(
        again
            .get("app")
            .unwrap()
            .signature
            .as_ref()
            .unwrap()
            .root_signature,
        cert.root_signature
    );
    assert_eq!(verify(&app, &[root_pk.clone()], &[]).unwrap(), 2);

    let good_lock = fs::read_to_string(app.join("junebug.lock")).unwrap();
    let good_main = fs::read(app.join("src/main.jb")).unwrap();
    let good_toml = fs::read_to_string(app.join("junebug.toml")).unwrap();
    let mathkit_toml = fs::read_to_string(ws.join("mathkit/junebug.toml")).unwrap();

    let mut tampered = good_main.clone();
    tampered[0] ^= 0x01;
    fs::write(app.join("src/main.jb"), &tampered).unwrap();
    let report = expect_message(
        verify(&app, &[root_pk.clone()], &[]),
        "digest of `app` does not match",
    );
    assert!(text_of(&report).contains("signature on `app` does not verify"));
    lacks(&report, "mathkit");
    fs::write(app.join("src/main.jb"), &good_main).unwrap();
    assert_eq!(verify(&app, &[root_pk.clone()], &[]).unwrap(), 2);

    let lied = flip_field(&good_lock, "blake3");
    fs::write(app.join("junebug.lock"), &lied).unwrap();
    let report = expect_message(
        verify(&app, &[root_pk.clone()], &[]),
        "digest of `app` does not match",
    );
    lacks(&report, "does not verify");
    fs::write(app.join("junebug.lock"), &good_lock).unwrap();

    let bad_sig = flip_field(&good_lock, "signature");
    fs::write(app.join("junebug.lock"), &bad_sig).unwrap();
    let report = expect_message(
        verify(&app, &[root_pk.clone()], &[]),
        "signature on `app` does not verify",
    );
    lacks(&report, "digest");
    fs::write(app.join("junebug.lock"), &good_lock).unwrap();

    let bad_root = flip_field(&good_lock, "root-signature");
    fs::write(app.join("junebug.lock"), &bad_root).unwrap();
    let report = expect_message(
        verify(&app, &[root_pk.clone()], &[]),
        "root signature on the release key for `app` does not verify",
    );
    lacks(&report, "signature on `app` does not verify");
    fs::write(app.join("junebug.lock"), &good_lock).unwrap();

    fs::write(app.join("junebug.lock"), format!("{good_lock}# comment\n")).unwrap();
    expect_message(verify(&app, &[root_pk.clone()], &[]), "not canonical");
    fs::write(app.join("junebug.lock"), &good_lock).unwrap();

    let bumped = good_toml.replace("version = \"0.1.0\"", "version = \"0.2.0\"");
    fs::write(app.join("junebug.toml"), &bumped).unwrap();
    let report = expect_message(verify(&app, &[root_pk.clone()], &[]), "out of date");
    assert!(text_of(&report).contains("digest of `app`"));
    fs::write(app.join("junebug.toml"), &good_toml).unwrap();
    assert_eq!(verify(&app, &[root_pk.clone()], &[]).unwrap(), 2);

    let forged = sign_revocation(&other_sk, &cert.key_id).unwrap();
    let report = expect_message(
        verify(&app, &[root_pk.clone()], &[forged]),
        "revocation does not verify under the root keys",
    );
    lacks(&report, "revoked");

    let side = Tmp::new();
    write_pkg(
        &side,
        "[package]\nname = \"side\"\nversion = \"0.1.0\"\ncapabilities = []\n",
    );
    write_lock(&side, &resolve(&side).unwrap()).unwrap();
    sign_lock(&side, &other_release_sk, &other_cert).unwrap();

    let revocation = sign_revocation(&root_sk, &cert.key_id).unwrap();
    let report = expect_message(
        verify(&app, &[root_pk.clone()], &[revocation.clone()]),
        "is revoked",
    );
    assert!(text_of(&report).contains("mathkit"));
    lacks(&report, "does not verify");
    assert_eq!(verify(&side, &[root_pk.clone()], &[revocation]).unwrap(), 1);
    assert_eq!(verify(&app, &[root_pk.clone()], &[]).unwrap(), 2);

    fs::write(
        ws.join("mathkit/junebug.toml"),
        "capabilities = [\"fs\"]\n[package]\nname = \"mathkit\"\nversion = \"0.1.5\"\n",
    )
    .unwrap();
    let report = expect_message(
        verify(&app, &[root_pk.clone()], &[]),
        "not granted to `mathkit`",
    );
    assert!(report.diagnostics().iter().any(|d| d.code == "JB4001"));
    fs::write(ws.join("mathkit/junebug.toml"), mathkit_toml).unwrap();
}

#[test]
fn cli_init_resolve_sign_and_verify() {
    let bin = env!("CARGO_BIN_EXE_jb-pkg");
    let run = |args: &[&str]| Command::new(bin).args(args).output().unwrap();

    let help = run(&[]);
    assert_eq!(help.status.code(), Some(0));
    assert!(String::from_utf8(help.stdout)
        .unwrap()
        .contains("jb-pkg verify"));

    let dir = Tmp::new();
    let app = dir.join("app");
    let created = run(&[
        "init",
        "--name",
        "app",
        "--kind",
        "bin",
        app.to_str().unwrap(),
    ]);
    assert_eq!(
        created.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&created.stderr)
    );
    assert_eq!(
        String::from_utf8(created.stdout).unwrap(),
        "created junebug.toml\n"
    );
    let body = fs::read_to_string(app.join("junebug.toml")).unwrap();
    assert!(body.contains("kind = \"bin\""));
    assert!(body.contains("require = []"));

    fs::create_dir_all(app.join("src")).unwrap();
    fs::write(app.join("src/main.jb"), "to main\n  \"hi\"\n").unwrap();

    let again = run(&["init", app.to_str().unwrap()]);
    assert_eq!(again.status.code(), Some(1));
    assert!(String::from_utf8(again.stdout).unwrap().contains("JB4003"));

    let resolved = run(&["resolve", app.to_str().unwrap()]);
    assert_eq!(
        resolved.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&resolved.stdout)
    );
    assert_eq!(
        String::from_utf8(resolved.stdout).unwrap(),
        "wrote junebug.lock\n"
    );
    let lock_text = fs::read_to_string(app.join("junebug.lock")).unwrap();
    assert_eq!(parse_lock(&lock_text).unwrap().render(), lock_text);

    let no_root = run(&["verify", app.to_str().unwrap()]);
    assert_eq!(no_root.status.code(), Some(2));
    assert!(String::from_utf8(no_root.stderr)
        .unwrap()
        .contains("--root is required"));

    let bad = dir.join("bad");
    fs::create_dir_all(&bad).unwrap();
    fs::write(
        bad.join("junebug.toml"),
        "capabilities = [\"admin\"]\n\n[package]\nname = \"app\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    let diag = run(&["--diagnostics", "json", "resolve", bad.to_str().unwrap()]);
    assert_eq!(diag.status.code(), Some(1));
    let stdout = String::from_utf8(diag.stdout).unwrap();
    assert!(stdout.contains("\"code\":\"JB4001\""));
    assert!(stdout.contains("unknown capability `admin`"));
    let text = run(&["--diagnostics", "text", "resolve", bad.to_str().unwrap()]);
    let stdout = String::from_utf8(text.stdout).unwrap();
    assert!(stdout.contains("junebug.toml:"));
    assert!(stdout.contains("JB4001"));

    let secret = dir.join("root.secret");
    let public = dir.join("root.public");
    let release_secret = dir.join("release.secret");
    let release_public = dir.join("release.public");
    let cert = dir.join("release.cert");
    let revocation = dir.join("revocation");
    for (args, needle) in [
        (
            vec![
                "keygen",
                "root",
                "--secret",
                secret.to_str().unwrap(),
                "--public",
                public.to_str().unwrap(),
            ],
            "wrote",
        ),
        (
            vec![
                "keygen",
                "release",
                "--secret",
                release_secret.to_str().unwrap(),
                "--public",
                release_public.to_str().unwrap(),
            ],
            "wrote",
        ),
        (
            vec![
                "sign",
                "release-key",
                "--root-key",
                secret.to_str().unwrap(),
                "--public",
                release_public.to_str().unwrap(),
                "--out",
                cert.to_str().unwrap(),
            ],
            "wrote",
        ),
    ] {
        let output = run(&args);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{needle}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let signed = run(&[
        "sign",
        "package",
        "--key",
        release_secret.to_str().unwrap(),
        "--cert",
        cert.to_str().unwrap(),
        app.to_str().unwrap(),
    ]);
    assert_eq!(
        signed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&signed.stdout)
    );
    assert_eq!(
        String::from_utf8(signed.stdout).unwrap(),
        "signed 1 packages\n"
    );

    let verified = run(&[
        "verify",
        "--root",
        public.to_str().unwrap(),
        app.to_str().unwrap(),
    ]);
    assert_eq!(
        verified.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&verified.stdout)
    );
    assert_eq!(
        String::from_utf8(verified.stdout).unwrap(),
        "verified 1 packages\n"
    );

    let mut bytes = fs::read(app.join("src/main.jb")).unwrap();
    bytes[0] ^= 0xff;
    fs::write(app.join("src/main.jb"), bytes).unwrap();
    let failed = run(&[
        "--diagnostics",
        "text",
        "verify",
        "--root",
        public.to_str().unwrap(),
        app.to_str().unwrap(),
    ]);
    assert_eq!(failed.status.code(), Some(1));
    assert!(String::from_utf8(failed.stdout).unwrap().contains("JB4006"));

    let key_id = {
        let cert_text = fs::read_to_string(&cert).unwrap();
        cert_text
            .lines()
            .find_map(|line| line.strip_prefix("key-id: "))
            .unwrap()
            .to_string()
    };
    let revoked = run(&[
        "sign",
        "revocation",
        "--root-key",
        secret.to_str().unwrap(),
        "--key-id",
        &key_id,
        "--out",
        revocation.to_str().unwrap(),
    ]);
    assert_eq!(
        revoked.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&revoked.stderr)
    );
    fs::write(app.join("src/main.jb"), "to main\n  \"hi\"\n").unwrap();
    let after = run(&[
        "--diagnostics",
        "json",
        "verify",
        "--root",
        public.to_str().unwrap(),
        "--revocation",
        revocation.to_str().unwrap(),
        app.to_str().unwrap(),
    ]);
    assert_eq!(after.status.code(), Some(1));
    assert!(String::from_utf8(after.stdout).unwrap().contains("revoked"));
}
