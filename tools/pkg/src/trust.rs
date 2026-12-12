//! ML-DSA-65 signs package digests. SLH-DSA-SHAKE-256s signs release keys and revocations.

use crate::diagnostic::{Diagnostic, Report};
use crate::hexutil;
use crate::lock::{
    read_lock, write_lock, Lock, Locked, SignatureBlock, ML_DSA_PUBLIC, ML_DSA_SECRET,
    ML_DSA_SIGNATURE, SLH_PUBLIC, SLH_SECRET, SLH_SIGNATURE,
};
use crate::resolve;
use sha3::{Digest, Sha3_256};
use signature::{RandomizedSigner, Verifier};
use std::fs;
use std::path::Path;
use std::thread;
use zeroize::Zeroizing;

const REVOCATION_DOMAIN: &[u8] = b"junebug-revocation-v1\n";

#[derive(Clone)]
pub struct RootSecret {
    bytes: Zeroizing<Vec<u8>>,
}

#[derive(Clone)]
pub struct RootPublic {
    bytes: Vec<u8>,
}

#[derive(Clone)]
pub struct ReleaseSecret {
    bytes: Zeroizing<Vec<u8>>,
}

#[derive(Clone)]
pub struct ReleasePublic {
    bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseCert {
    pub key_id: String,
    pub verifying_key: String,
    pub root_signature: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Revocation {
    pub key_id: String,
    pub signature: String,
}

impl std::fmt::Debug for RootSecret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RootSecret")
    }
}

impl std::fmt::Debug for ReleaseSecret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ReleaseSecret")
    }
}

impl std::fmt::Debug for RootPublic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RootPublic")
    }
}

impl std::fmt::Debug for ReleasePublic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ReleasePublic")
    }
}

pub fn generate_root() -> (RootSecret, RootPublic) {
    let (secret, public) = on_slh_stack(|| {
        let mut rng = rand::rng();
        let signing = slh_dsa::SigningKey::<slh_dsa::Shake256s>::new(&mut rng);
        let secret = signing.to_bytes().as_slice().to_vec();
        let public = signing.as_ref().to_bytes().as_slice().to_vec();
        (secret, public)
    });
    (
        RootSecret {
            bytes: Zeroizing::new(secret),
        },
        RootPublic { bytes: public },
    )
}

pub fn generate_release() -> (ReleaseSecret, ReleasePublic) {
    use ml_dsa::{ExpandedSigningKey, Generate, MlDsa65, SigningKey};
    let signing = SigningKey::<MlDsa65>::generate();
    let seed = signing.to_seed();
    let expanded = ExpandedSigningKey::<MlDsa65>::from_seed(&seed);
    #[allow(deprecated)]
    let secret = expanded.to_expanded().as_slice().to_vec();
    let public = expanded.verifying_key().encode().as_slice().to_vec();
    (
        ReleaseSecret {
            bytes: Zeroizing::new(secret),
        },
        ReleasePublic { bytes: public },
    )
}

pub fn sign_release_cert(
    root: &RootSecret,
    release: &ReleasePublic,
) -> Result<ReleaseCert, Report> {
    if release.bytes.len() != ML_DSA_PUBLIC {
        return Err(bad_key("release public key"));
    }
    let signature = slh_sign(&root.bytes, &release.bytes).ok_or_else(|| {
        Report::one(Diagnostic::error(
            "release.cert",
            1,
            1,
            "JB4006",
            "could not sign the release key.",
        ))
    })?;
    Ok(ReleaseCert {
        key_id: hexutil::encode(&key_id(&release.bytes)),
        verifying_key: hexutil::encode(&release.bytes),
        root_signature: hexutil::encode(&signature),
    })
}

pub fn sign_revocation(root: &RootSecret, key_id_hex: &str) -> Result<Revocation, Report> {
    if hexutil::decode_exact(key_id_hex, 32).is_none() {
        return Err(Report::one(Diagnostic::error(
            "revocation",
            1,
            1,
            "JB4006",
            "a revocation names a 64-character key id.",
        )));
    }
    let message = revocation_message(key_id_hex);
    let signature = slh_sign(&root.bytes, &message).ok_or_else(|| {
        Report::one(Diagnostic::error(
            "revocation",
            1,
            1,
            "JB4006",
            "could not sign the revocation.",
        ))
    })?;
    Ok(Revocation {
        key_id: key_id_hex.to_string(),
        signature: hexutil::encode(&signature),
    })
}

pub fn sign_lock(dir: &Path, secret: &ReleaseSecret, cert: &ReleaseCert) -> Result<Lock, Report> {
    release_matches(secret, cert)?;
    let resolved = resolve::resolve(dir)?;
    let (text, existing) = read_lock(dir)?;
    let mut report = Report::new();
    if existing.render() != text {
        report.push(Diagnostic::error(
            "junebug.lock",
            1,
            1,
            "JB4005",
            "junebug.lock is not canonical.",
        ));
    }
    compare_resolved(&existing, &resolved, &mut report);
    if !report.is_empty() {
        return Err(report);
    }
    let mut signed = resolved;
    for package in &mut signed.packages {
        let Some(message) = message_of(&package.blake3, &package.sha3) else {
            report.push(Diagnostic::error(
                "junebug.lock",
                1,
                1,
                "JB4006",
                format!(
                    "the digest of `{}` does not match junebug.lock.",
                    package.name
                ),
            ));
            continue;
        };
        let Some(signature) = mldsa_sign(&secret.bytes, &message) else {
            return Err(Report::one(Diagnostic::error(
                "junebug.lock",
                1,
                1,
                "JB4006",
                format!("could not sign `{}`.", package.name),
            )));
        };
        package.signature = Some(SignatureBlock {
            signer: cert.key_id.clone(),
            verifying_key: cert.verifying_key.clone(),
            signature: hexutil::encode(&signature),
            root_signature: cert.root_signature.clone(),
        });
    }
    if !report.is_empty() {
        return Err(report);
    }
    write_lock(dir, &signed)?;
    Ok(signed)
}

pub fn verify(
    dir: &Path,
    roots: &[RootPublic],
    revocations: &[Revocation],
) -> Result<usize, Report> {
    let mut report = Report::new();
    if roots.is_empty() {
        report.push(Diagnostic::error(
            "junebug.lock",
            1,
            1,
            "JB4006",
            "a root key is required.",
        ));
        return Err(report);
    }
    let mut revoked = std::collections::BTreeSet::new();
    for revocation in revocations {
        if revocation_authentic(roots, revocation) {
            revoked.insert(revocation.key_id.clone());
        } else {
            report.push(Diagnostic::error(
                "revocation",
                1,
                1,
                "JB4006",
                "the revocation does not verify under the root keys.",
            ));
        }
    }
    let (text, lock) = read_lock(dir)?;
    if lock.render() != text {
        report.push(Diagnostic::error(
            "junebug.lock",
            1,
            1,
            "JB4005",
            "junebug.lock is not canonical.",
        ));
    }
    match resolve::resolve(dir) {
        Ok(resolved) => {
            compare_resolved(&lock, &resolved, &mut report);
            for package in &lock.packages {
                if let Some(fresh) = resolved.get(&package.name) {
                    check_package(package, fresh, roots, &revoked, &mut report);
                }
            }
        }
        Err(err) => report.extend(err),
    }
    if report.is_empty() {
        Ok(lock.packages.len())
    } else {
        Err(report)
    }
}

fn check_package(
    package: &Locked,
    fresh: &Locked,
    roots: &[RootPublic],
    revoked: &std::collections::BTreeSet<String>,
    report: &mut Report,
) {
    let (line, col) = (1u32, 1u32);
    let Some(message) = message_of(&fresh.blake3, &fresh.sha3) else {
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
        return;
    };
    let Some(block) = &package.signature else {
        report.push(Diagnostic::error(
            "junebug.lock",
            line,
            col,
            "JB4006",
            format!("the signature on `{}` is missing.", package.name),
        ));
        return;
    };
    let Some(verifying_key) = hexutil::decode_exact(&block.verifying_key, ML_DSA_PUBLIC) else {
        report.push(Diagnostic::error(
            "junebug.lock",
            line,
            col,
            "JB4006",
            format!("the signature on `{}` does not verify.", package.name),
        ));
        return;
    };
    let id = hexutil::encode(&key_id(&verifying_key));
    if id != block.signer {
        report.push(Diagnostic::error(
            "junebug.lock",
            line,
            col,
            "JB4006",
            format!(
                "the signing key id on `{}` does not match the verifying key.",
                package.name
            ),
        ));
    }
    if revoked.contains(&block.signer) || revoked.contains(&id) {
        report.push(Diagnostic::error(
            "junebug.lock",
            line,
            col,
            "JB4006",
            format!("the release key that signed `{}` is revoked.", package.name),
        ));
    }
    let Some(root_signature) = hexutil::decode_exact(&block.root_signature, SLH_SIGNATURE) else {
        report.push(Diagnostic::error(
            "junebug.lock",
            line,
            col,
            "JB4006",
            format!(
                "the root signature on the release key for `{}` does not verify.",
                package.name
            ),
        ));
        return;
    };
    if !roots
        .iter()
        .any(|root| slh_verify(&root.bytes, &verifying_key, &root_signature))
    {
        report.push(Diagnostic::error(
            "junebug.lock",
            line,
            col,
            "JB4006",
            format!(
                "the root signature on the release key for `{}` does not verify.",
                package.name
            ),
        ));
    }
    let Some(signature) = hexutil::decode_exact(&block.signature, ML_DSA_SIGNATURE) else {
        report.push(Diagnostic::error(
            "junebug.lock",
            line,
            col,
            "JB4006",
            format!("the signature on `{}` does not verify.", package.name),
        ));
        return;
    };
    if !mldsa_verify(&verifying_key, &message, &signature) {
        report.push(Diagnostic::error(
            "junebug.lock",
            line,
            col,
            "JB4006",
            format!("the signature on `{}` does not verify.", package.name),
        ));
    }
}

fn compare_resolved(lock: &Lock, resolved: &Lock, report: &mut Report) {
    let mut names: Vec<&str> = lock
        .packages
        .iter()
        .map(|package| package.name.as_str())
        .chain(
            resolved
                .packages
                .iter()
                .map(|package| package.name.as_str()),
        )
        .collect();
    names.sort_unstable();
    names.dedup();
    for name in names {
        match (lock.get(name), resolved.get(name)) {
            (Some(locked), Some(fresh)) => {
                if locked.version != fresh.version
                    || locked.source != fresh.source
                    || locked.dependencies != fresh.dependencies
                    || locked.capabilities != fresh.capabilities
                {
                    report.push(Diagnostic::error(
                        "junebug.lock",
                        1,
                        1,
                        "JB4005",
                        "junebug.lock is out of date.",
                    ));
                }
                if locked.blake3 != fresh.blake3 || locked.sha3 != fresh.sha3 {
                    report.push(Diagnostic::error(
                        "junebug.lock",
                        1,
                        1,
                        "JB4006",
                        format!("the digest of `{name}` does not match junebug.lock."),
                    ));
                }
            }
            _ => report.push(Diagnostic::error(
                "junebug.lock",
                1,
                1,
                "JB4005",
                "junebug.lock is out of date.",
            )),
        }
    }
}

fn release_matches(secret: &ReleaseSecret, cert: &ReleaseCert) -> Result<(), Report> {
    let Some(public) = release_public_bytes(&secret.bytes) else {
        return Err(bad_key("release signing key"));
    };
    let id = hexutil::encode(&key_id(&public));
    if id != cert.key_id || hexutil::encode(&public) != cert.verifying_key {
        return Err(Report::one(Diagnostic::error(
            "release.cert",
            1,
            1,
            "JB4006",
            "the release cert does not match the signing key.",
        )));
    }
    if hexutil::decode_exact(&cert.root_signature, SLH_SIGNATURE).is_none() {
        return Err(Report::one(Diagnostic::error(
            "release.cert",
            1,
            1,
            "JB4006",
            "the root signature on the release key does not verify.",
        )));
    }
    Ok(())
}

fn key_id(verifying_key: &[u8]) -> [u8; 32] {
    let digest = Sha3_256::digest(verifying_key);
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

fn message_of(blake3_hex: &str, sha3_hex: &str) -> Option<[u8; 64]> {
    let blake3 = hexutil::decode_exact(blake3_hex, 32)?;
    let sha3 = hexutil::decode_exact(sha3_hex, 32)?;
    let mut message = [0u8; 64];
    message[..32].copy_from_slice(&blake3);
    message[32..].copy_from_slice(&sha3);
    Some(message)
}

fn revocation_message(key_id_hex: &str) -> Vec<u8> {
    let mut message = REVOCATION_DOMAIN.to_vec();
    message.extend(key_id_hex.as_bytes());
    message.push(b'\n');
    message
}

fn revocation_authentic(roots: &[RootPublic], revocation: &Revocation) -> bool {
    let Some(signature) = hexutil::decode_exact(&revocation.signature, SLH_SIGNATURE) else {
        return false;
    };
    if hexutil::decode_exact(&revocation.key_id, 32).is_none() {
        return false;
    }
    let message = revocation_message(&revocation.key_id);
    roots
        .iter()
        .any(|root| slh_verify(&root.bytes, &message, &signature))
}

fn bad_key(kind: &str) -> Report {
    Report::one(Diagnostic::error(
        kind,
        1,
        1,
        "JB4006",
        format!("the {kind} could not be read."),
    ))
}

fn mldsa_sign(secret: &[u8], message: &[u8]) -> Option<Vec<u8>> {
    let key = load_expanded(secret)?;
    let mut rng = rand::rng();
    let signature = key.sign_randomized(message, &[], &mut rng).ok()?;
    Some(signature.encode().as_slice().to_vec())
}

fn mldsa_verify(verifying_key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    use ml_dsa::{EncodedSignature, EncodedVerifyingKey, MlDsa65, Signature, VerifyingKey};
    let Ok(encoded_key) = EncodedVerifyingKey::<MlDsa65>::try_from(verifying_key) else {
        return false;
    };
    let key = VerifyingKey::<MlDsa65>::decode(&encoded_key);
    let Ok(encoded_sig) = EncodedSignature::<MlDsa65>::try_from(signature) else {
        return false;
    };
    let Some(signature) = Signature::<MlDsa65>::decode(&encoded_sig) else {
        return false;
    };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        key.verify_with_context(message, &[], &signature)
    }))
    .unwrap_or(false)
}

fn release_public_bytes(secret: &[u8]) -> Option<Vec<u8>> {
    let key = load_expanded(secret)?;
    Some(key.verifying_key().encode().as_slice().to_vec())
}

fn load_expanded(secret: &[u8]) -> Option<ml_dsa::ExpandedSigningKey<ml_dsa::MlDsa65>> {
    use ml_dsa::{ExpandedSigningKey, ExpandedSigningKeyBytes, MlDsa65};
    if secret.len() != ML_DSA_SECRET {
        return None;
    }
    let Ok(encoded) = ExpandedSigningKeyBytes::<MlDsa65>::try_from(secret) else {
        return None;
    };
    let key = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        #[allow(deprecated)]
        ExpandedSigningKey::<MlDsa65>::from_expanded(&encoded)
    }))
    .ok()?;
    #[allow(deprecated)]
    let round = key.to_expanded();
    if round.as_slice() != secret {
        return None;
    }
    Some(key)
}

fn slh_sign(secret: &[u8], message: &[u8]) -> Option<Vec<u8>> {
    let secret = secret.to_vec();
    let message = message.to_vec();
    on_slh_stack(move || {
        let Ok(signing) = slh_dsa::SigningKey::<slh_dsa::Shake256s>::try_from(secret.as_slice())
        else {
            return None;
        };
        let mut rng = rand::rng();
        let signature = signing.try_sign_with_rng(&mut rng, &message).ok()?;
        Some(signature.to_bytes().as_slice().to_vec())
    })
}

fn slh_verify(public: &[u8], message: &[u8], signature: &[u8]) -> bool {
    if public.len() != SLH_PUBLIC || signature.len() != SLH_SIGNATURE {
        return false;
    }
    let public = public.to_vec();
    let message = message.to_vec();
    let signature = signature.to_vec();
    on_slh_stack(move || {
        let Ok(key) = slh_dsa::VerifyingKey::<slh_dsa::Shake256s>::try_from(public.as_slice())
        else {
            return false;
        };
        let Ok(signature) =
            slh_dsa::Signature::<slh_dsa::Shake256s>::try_from(signature.as_slice())
        else {
            return false;
        };
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            key.verify(&message, &signature).is_ok()
        }))
        .unwrap_or(false)
    })
}

fn on_slh_stack<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    thread::Builder::new()
        .name("slh-dsa".into())
        .stack_size(16 * 1024 * 1024)
        .spawn(work)
        .expect("slh-dsa thread")
        .join()
        .unwrap_or_else(|err| std::panic::resume_unwind(err))
}

pub fn write_root_secret(path: &Path, secret: &RootSecret) -> Result<(), Report> {
    write_secret(path, "slh-dsa-shake-256s", "raw", &secret.bytes)
}

pub fn write_root_public(path: &Path, public: &RootPublic) -> Result<(), Report> {
    write_public(path, "slh-dsa-shake-256s", &public.bytes)
}

pub fn write_release_secret(path: &Path, secret: &ReleaseSecret) -> Result<(), Report> {
    write_secret(path, "ml-dsa-65", "expanded", &secret.bytes)
}

pub fn write_release_public(path: &Path, public: &ReleasePublic) -> Result<(), Report> {
    write_public(path, "ml-dsa-65", &public.bytes)
}

pub fn write_cert(path: &Path, cert: &ReleaseCert) -> Result<(), Report> {
    let body = format!(
        "junebug-release-cert-v1\nalgorithm: ml-dsa-65\nkey-id: {}\nverifying-key: {}\nroot-signature: {}\n",
        cert.key_id, cert.verifying_key, cert.root_signature
    );
    write_file(path, &body)
}

pub fn write_revocation(path: &Path, revocation: &Revocation) -> Result<(), Report> {
    let body = format!(
        "junebug-revocation-v1\nalgorithm: slh-dsa-shake-256s\nkey-id: {}\nsignature: {}\n",
        revocation.key_id, revocation.signature
    );
    write_file(path, &body)
}

pub fn load_root_secret(path: &Path) -> Result<RootSecret, Report> {
    let bytes = read_secret(path, "slh-dsa-shake-256s", "raw", SLH_SECRET)?;
    Ok(RootSecret {
        bytes: Zeroizing::new(bytes),
    })
}

pub fn load_release_secret(path: &Path) -> Result<ReleaseSecret, Report> {
    let bytes = read_secret(path, "ml-dsa-65", "expanded", ML_DSA_SECRET)?;
    if load_expanded(&bytes).is_none() {
        return Err(bad_key(&file_name(path)));
    }
    Ok(ReleaseSecret {
        bytes: Zeroizing::new(bytes),
    })
}

pub fn load_release_public(path: &Path) -> Result<ReleasePublic, Report> {
    let (algorithm, bytes) = read_public(path)?;
    if algorithm != "ml-dsa-65" || bytes.len() != ML_DSA_PUBLIC {
        return Err(bad_key(&file_name(path)));
    }
    Ok(ReleasePublic { bytes })
}

pub fn load_roots(path: &Path) -> Result<Vec<RootPublic>, Report> {
    let text = read_text(path)?;
    let lines = content_lines(&text);
    let file = file_name(path);
    if lines.first().copied() == Some("junebug-roots-v1") {
        if lines.get(1).copied() != Some("algorithm: slh-dsa-shake-256s") || lines.len() < 3 {
            return Err(bad_key(&file));
        }
        let mut roots = Vec::new();
        for line in &lines[2..] {
            let Some(bytes) = hexutil::decode_exact(line, SLH_PUBLIC) else {
                return Err(bad_key(&file));
            };
            roots.push(RootPublic { bytes });
        }
        return Ok(roots);
    }
    let (algorithm, bytes) = read_public(path)?;
    if algorithm != "slh-dsa-shake-256s" || bytes.len() != SLH_PUBLIC {
        return Err(bad_key(&file));
    }
    Ok(vec![RootPublic { bytes }])
}

pub fn load_cert(path: &Path) -> Result<ReleaseCert, Report> {
    let text = read_text(path)?;
    let lines = content_lines(&text);
    let file = file_name(path);
    if lines.len() != 5
        || lines[0] != "junebug-release-cert-v1"
        || lines[1] != "algorithm: ml-dsa-65"
        || !lines[2].starts_with("key-id: ")
        || !lines[3].starts_with("verifying-key: ")
        || !lines[4].starts_with("root-signature: ")
    {
        return Err(bad_key(&file));
    }
    let cert = ReleaseCert {
        key_id: lines[2]["key-id: ".len()..].to_string(),
        verifying_key: lines[3]["verifying-key: ".len()..].to_string(),
        root_signature: lines[4]["root-signature: ".len()..].to_string(),
    };
    let Some(key) = hexutil::decode_exact(&cert.verifying_key, ML_DSA_PUBLIC) else {
        return Err(bad_key(&file));
    };
    if hexutil::encode(&key_id(&key)) != cert.key_id
        || hexutil::decode_exact(&cert.root_signature, SLH_SIGNATURE).is_none()
    {
        return Err(bad_key(&file));
    }
    Ok(cert)
}

pub fn load_revocation(path: &Path) -> Result<Revocation, Report> {
    let text = read_text(path)?;
    let lines = content_lines(&text);
    let file = file_name(path);
    if lines.len() != 4
        || lines[0] != "junebug-revocation-v1"
        || lines[1] != "algorithm: slh-dsa-shake-256s"
        || !lines[2].starts_with("key-id: ")
        || !lines[3].starts_with("signature: ")
    {
        return Err(bad_key(&file));
    }
    let revocation = Revocation {
        key_id: lines[2]["key-id: ".len()..].to_string(),
        signature: lines[3]["signature: ".len()..].to_string(),
    };
    if hexutil::decode_exact(&revocation.key_id, 32).is_none()
        || hexutil::decode_exact(&revocation.signature, SLH_SIGNATURE).is_none()
    {
        return Err(bad_key(&file));
    }
    Ok(revocation)
}

fn write_secret(path: &Path, algorithm: &str, encoding: &str, bytes: &[u8]) -> Result<(), Report> {
    let body = format!(
        "junebug-secret-v1\nalgorithm: {algorithm}\nencoding: {encoding}\n{}\n",
        hexutil::encode(bytes)
    );
    write_file(path, &body)
}

fn write_public(path: &Path, algorithm: &str, bytes: &[u8]) -> Result<(), Report> {
    let body = format!(
        "junebug-public-v1\nalgorithm: {algorithm}\n{}\n",
        hexutil::encode(bytes)
    );
    write_file(path, &body)
}

fn read_secret(
    path: &Path,
    algorithm: &str,
    encoding: &str,
    len: usize,
) -> Result<Vec<u8>, Report> {
    let text = read_text(path)?;
    let lines = content_lines(&text);
    let file = file_name(path);
    if lines.len() != 4
        || lines[0] != "junebug-secret-v1"
        || lines[1] != format!("algorithm: {algorithm}")
        || lines[2] != format!("encoding: {encoding}")
    {
        return Err(bad_key(&file));
    }
    hexutil::decode_exact(lines[3], len).ok_or_else(|| bad_key(&file))
}

fn read_public(path: &Path) -> Result<(String, Vec<u8>), Report> {
    let text = read_text(path)?;
    let lines = content_lines(&text);
    let file = file_name(path);
    if lines.len() != 3 || lines[0] != "junebug-public-v1" || !lines[1].starts_with("algorithm: ") {
        return Err(bad_key(&file));
    }
    let algorithm = lines[1]["algorithm: ".len()..].to_string();
    let Some(bytes) = hexutil::decode(lines[2]) else {
        return Err(bad_key(&file));
    };
    Ok((algorithm, bytes))
}

fn read_text(path: &Path) -> Result<String, Report> {
    fs::read_to_string(path)
        .map_err(|_| bad_key(&file_name(path)))
        .and_then(|text| {
            if text.contains('\r') {
                Err(bad_key(&file_name(path)))
            } else {
                Ok(text)
            }
        })
}

fn write_file(path: &Path, body: &str) -> Result<(), Report> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|_| bad_key(&file_name(path)))?;
        }
    }
    fs::write(path, body).map_err(|_| bad_key(&file_name(path)))
}

fn content_lines(text: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = text.split('\n').collect();
    if lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    lines
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("key")
        .to_string()
}
