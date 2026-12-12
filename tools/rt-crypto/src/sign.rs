//! ML-DSA-65, ML-DSA-87, and SLH-DSA-SHAKE-256s.
//!
//! Signing keys are the expanded form. ML-DSA does not keep a second 32-byte
//! seed in the API. `sign` is hedged: each signature draws a fresh seed.
//! `verify` of a bad signature, including a wrong length, is `false`.

use ml_dsa::signature::rand_core::{TryCryptoRng, TryRng};
use ml_dsa::{
    EncodedSignature, EncodedVerifyingKey, ExpandedSigningKey, ExpandedSigningKeyBytes, MlDsa65,
    MlDsa87, Signature as MlSignature, VerifyingKey as MlVerifyingKey,
};
use slh_dsa::{
    Shake256s, Signature as SlhSignature, SigningKey as SlhSigningKey,
    VerifyingKey as SlhVerifyingKey,
};

use crate::kinds::SignerKind;
use crate::random::fill_random;
use crate::secret::SigningKey;

/// Public verifying key. The bytes are ordinary public data.
#[derive(Clone, PartialEq, Eq)]
pub struct VerifyingKey {
    kind: SignerKind,
    bytes: Vec<u8>,
}

impl VerifyingKey {
    pub(crate) fn from_parts(kind: SignerKind, bytes: Vec<u8>) -> Self {
        Self { kind, bytes }
    }

    pub fn kind(&self) -> SignerKind {
        self.kind
    }

    pub fn count(&self) -> usize {
        self.bytes.len()
    }

    /// Public key bytes. This is not a secret.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

impl std::fmt::Debug for VerifyingKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "VerifyingKey(kind={:?} len={})",
            self.kind,
            self.bytes.len()
        )
    }
}

/// Generate a verifying key and its signing key.
pub fn signer(kind: SignerKind) -> (VerifyingKey, SigningKey) {
    match kind {
        SignerKind::MlDsa65 => mldsa_keygen::<MlDsa65>(kind),
        SignerKind::MlDsa87 => mldsa_keygen::<MlDsa87>(kind),
        SignerKind::SlhDsaShake256s => slh_keygen(),
    }
}

/// Hedged signature. Two signatures of one message are not a function of the key alone.
///
/// The context string is empty. A malformed expanded ML-DSA key panics inside
/// `ml-dsa`; [`sign_with_rnd`] catches that and returns [`CryptoError::Internal`].
/// This function still panics on that error, because a Rust caller built the key.
/// The C boundary calls [`sign_fallible`] and turns the error into a status code.
pub fn sign(key: &SigningKey, message: &[u8]) -> Vec<u8> {
    sign_fallible(key, message).expect("sign")
}

/// Hedged sign that returns an error instead of panicking.
pub(crate) fn sign_fallible(
    key: &SigningKey,
    message: &[u8],
) -> Result<Vec<u8>, crate::error::CryptoError> {
    let mut rnd = zeroize::Zeroizing::new([0u8; 32]);
    fill_random(&mut rnd[..]);
    match key.kind() {
        SignerKind::MlDsa65 | SignerKind::MlDsa87 => sign_with_rnd(key, message, b"", &rnd),
        SignerKind::SlhDsaShake256s => sign_slh(key, message, b"", Some(&rnd)),
    }
}

/// ML-DSA sign with an explicit context and 32-byte `rnd`.
///
/// `rnd` of 32 zero bytes is the deterministic variant (FIPS 204). A non-zero
/// `rnd` is the hedged variant [`sign`] uses. A panic inside `from_expanded`
/// or rejection sampling becomes [`CryptoError::Internal`] and does not escape.
pub(crate) fn sign_with_rnd(
    key: &SigningKey,
    message: &[u8],
    ctx: &[u8],
    rnd: &[u8; 32],
) -> Result<Vec<u8>, crate::error::CryptoError> {
    match key.kind() {
        SignerKind::MlDsa65 => mldsa_sign_with::<MlDsa65>(key.expose(), message, ctx, rnd),
        SignerKind::MlDsa87 => mldsa_sign_with::<MlDsa87>(key.expose(), message, ctx, rnd),
        SignerKind::SlhDsaShake256s => Err(crate::error::CryptoError::BadLength),
    }
}

/// SLH-DSA-SHAKE-256s sign. `rnd` of `None` is deterministic (opt_rand is the
/// public seed). `Some` is the hedged path [`sign`] uses.
pub(crate) fn sign_slh(
    key: &SigningKey,
    message: &[u8],
    ctx: &[u8],
    rnd: Option<&[u8; 32]>,
) -> Result<Vec<u8>, crate::error::CryptoError> {
    if key.kind() != SignerKind::SlhDsaShake256s {
        return Err(crate::error::CryptoError::BadLength);
    }
    slh_sign_with(key.expose(), message, ctx, rnd)
}

/// `true` when `signature` is a signature of `message` under `key`.
///
/// The context string is empty. A wrong length is `false`. This does not panic.
pub fn verify(key: &VerifyingKey, message: &[u8], signature: &[u8]) -> bool {
    verify_with_context(key, message, b"", signature)
}

/// Verifying key that belongs to `key`.
///
/// ML-DSA derives it from the expanded signing key. SLH-DSA stores it in the
/// last 64 bytes of the signing key. The known-answer tests are the callers.
#[cfg(test)]
pub(crate) fn verifying_key_of(
    key: &SigningKey,
) -> Result<VerifyingKey, crate::error::CryptoError> {
    use crate::error::CryptoError;
    match key.kind() {
        SignerKind::MlDsa65 => mldsa_public::<MlDsa65>(key),
        SignerKind::MlDsa87 => mldsa_public::<MlDsa87>(key),
        SignerKind::SlhDsaShake256s => {
            let bytes = key.expose();
            if bytes.len() != SignerKind::SlhDsaShake256s.signing_len() {
                return Err(CryptoError::BadLength);
            }
            let pk = bytes[bytes.len() - 64..].to_vec();
            Ok(VerifyingKey::from_parts(SignerKind::SlhDsaShake256s, pk))
        }
    }
}

#[cfg(test)]
fn mldsa_public<P: ml_dsa::MlDsaParams>(
    key: &SigningKey,
) -> Result<VerifyingKey, crate::error::CryptoError> {
    use crate::error::CryptoError;
    let Ok(enc) = ExpandedSigningKeyBytes::<P>::try_from(key.expose()) else {
        return Err(CryptoError::BadLength);
    };
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        #[allow(deprecated)]
        let exp = ExpandedSigningKey::<P>::from_expanded(&enc);
        exp.verifying_key().encode().as_slice().to_vec()
    }));
    match outcome {
        Ok(bytes) => Ok(VerifyingKey::from_parts(key.kind(), bytes)),
        Err(_) => Err(CryptoError::Internal),
    }
}

/// Verify with an explicit context string. A wrong length is `false`.
pub(crate) fn verify_with_context(
    key: &VerifyingKey,
    message: &[u8],
    ctx: &[u8],
    signature: &[u8],
) -> bool {
    match key.kind() {
        SignerKind::MlDsa65 => mldsa_verify::<MlDsa65>(key.bytes(), message, ctx, signature),
        SignerKind::MlDsa87 => mldsa_verify::<MlDsa87>(key.bytes(), message, ctx, signature),
        SignerKind::SlhDsaShake256s => slh_verify(key.bytes(), message, ctx, signature),
    }
}

/// SLH-DSA-SHAKE-256s key generation from the three 32-byte seeds.
///
/// [`signer`] draws the seeds and calls this.
pub(crate) fn slh_keygen_from_seed(
    sk_seed: &[u8],
    sk_prf: &[u8],
    pk_seed: &[u8],
) -> (VerifyingKey, SigningKey) {
    let sk = SlhSigningKey::<Shake256s>::slh_keygen_internal(sk_seed, sk_prf, pk_seed);
    let vk = sk.as_ref().to_bytes();
    let sk_bytes = sk.to_bytes();
    (
        VerifyingKey {
            kind: SignerKind::SlhDsaShake256s,
            bytes: vk.as_slice().to_vec(),
        },
        SigningKey::new(SignerKind::SlhDsaShake256s, sk_bytes.as_slice().to_vec()),
    )
}

fn mldsa_keygen<P: ml_dsa::MlDsaParams>(kind: SignerKind) -> (VerifyingKey, SigningKey) {
    let mut raw = zeroize::Zeroizing::new([0u8; 32]);
    fill_random(&mut raw[..]);
    let seed = ml_dsa::Seed::from(*raw);
    let exp = ExpandedSigningKey::<P>::from_seed(&seed);
    let pk = exp.verifying_key().encode();
    #[allow(deprecated)]
    let sk = exp.to_expanded();
    (
        VerifyingKey {
            kind,
            bytes: pk.as_slice().to_vec(),
        },
        SigningKey::new(kind, sk.as_slice().to_vec()),
    )
}

struct FixedRnd {
    bytes: zeroize::Zeroizing<[u8; 32]>,
    pos: usize,
}

impl TryRng for FixedRnd {
    type Error = core::convert::Infallible;

    fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
        let mut buf = [0u8; 4];
        self.try_fill_bytes(&mut buf)?;
        Ok(u32::from_le_bytes(buf))
    }

    fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
        let mut buf = [0u8; 8];
        self.try_fill_bytes(&mut buf)?;
        Ok(u64::from_le_bytes(buf))
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), Self::Error> {
        let end = self.pos + dest.len();
        assert!(end <= self.bytes.len(), "fixed rnd exhausted");
        dest.copy_from_slice(&self.bytes[self.pos..end]);
        self.pos = end;
        Ok(())
    }
}

impl TryCryptoRng for FixedRnd {}

fn mldsa_sign_with<P: ml_dsa::MlDsaParams>(
    sk: &[u8],
    message: &[u8],
    ctx: &[u8],
    rnd: &[u8; 32],
) -> Result<Vec<u8>, crate::error::CryptoError> {
    use crate::error::CryptoError;
    if ctx.len() > 255 {
        return Err(CryptoError::BadLength);
    }
    let Ok(enc) = ExpandedSigningKeyBytes::<P>::try_from(sk) else {
        return Err(CryptoError::BadLength);
    };
    let rnd = *rnd;
    // `from_expanded` asserts coefficient bounds and panics on a malformed key.
    // The assert is `assert!`, so it fires in release builds too. Catch it here
    // so the panic does not leave this function.
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        #[allow(deprecated)]
        let exp = ExpandedSigningKey::<P>::from_expanded(&enc);
        let mut rng = FixedRnd {
            bytes: zeroize::Zeroizing::new(rnd),
            pos: 0,
        };
        exp.sign_randomized(message, ctx, &mut rng)
            .map(|sig| sig.encode().as_slice().to_vec())
    }));
    match outcome {
        Ok(Ok(sig)) => Ok(sig),
        Ok(Err(_)) => Err(CryptoError::Rejected),
        Err(_) => Err(CryptoError::Internal),
    }
}

fn mldsa_verify<P: ml_dsa::MlDsaParams>(
    pk: &[u8],
    message: &[u8],
    ctx: &[u8],
    signature: &[u8],
) -> bool {
    let Ok(pk) = EncodedVerifyingKey::<P>::try_from(pk) else {
        return false;
    };
    let Ok(sigb) = EncodedSignature::<P>::try_from(signature) else {
        return false;
    };
    let Some(sig) = MlSignature::<P>::decode(&sigb) else {
        return false;
    };
    MlVerifyingKey::<P>::decode(&pk).verify_with_context(message, ctx, &sig)
}

fn slh_keygen() -> (VerifyingKey, SigningKey) {
    let mut raw = zeroize::Zeroizing::new([0u8; 96]);
    fill_random(&mut raw[..]);
    slh_keygen_from_seed(&raw[..32], &raw[32..64], &raw[64..])
}

fn slh_sign_with(
    sk: &[u8],
    message: &[u8],
    ctx: &[u8],
    rnd: Option<&[u8; 32]>,
) -> Result<Vec<u8>, crate::error::CryptoError> {
    use crate::error::CryptoError;
    if ctx.len() > 255 {
        return Err(CryptoError::BadLength);
    }
    let sk = match SlhSigningKey::<Shake256s>::try_from(sk) {
        Ok(sk) => sk,
        Err(_) => return Err(CryptoError::BadLength),
    };
    let rnd_owned = rnd.copied();
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        sk.try_sign_with_context(message, ctx, rnd_owned.as_ref().map(|r| r.as_slice()))
            .map(|sig| sig.to_bytes().as_slice().to_vec())
    }));
    match outcome {
        Ok(Ok(sig)) => Ok(sig),
        Ok(Err(_)) => Err(CryptoError::Rejected),
        Err(_) => Err(CryptoError::Internal),
    }
}

fn slh_verify(pk: &[u8], message: &[u8], ctx: &[u8], signature: &[u8]) -> bool {
    let Ok(vk) = SlhVerifyingKey::<Shake256s>::try_from(pk) else {
        return false;
    };
    let Ok(sig) = SlhSignature::<Shake256s>::try_from(signature) else {
        return false;
    };
    vk.try_verify_with_context(message, ctx, &sig).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use subtle::ConstantTimeEq;

    fn hex(bytes: &[u8]) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut out = String::with_capacity(bytes.len() * 2);
        for b in bytes {
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0xf) as usize] as char);
        }
        out
    }

    fn roundtrip(kind: SignerKind) {
        let message = b"junebug";
        let (vk, sk) = signer(kind);
        assert_eq!(vk.count(), kind.verifying_len());
        assert_eq!(sk.count(), kind.signing_len());
        assert_eq!(sk.kind(), kind);
        let sig = sign(&sk, message);
        assert_eq!(sig.len(), kind.signature_len());
        assert!(verify(&vk, message, &sig));
        assert!(!verify(&vk, b"other", &sig));

        let mut bad = sig.clone();
        bad[0] ^= 0x01;
        assert!(!verify(&vk, message, &bad));
        assert!(!verify(&vk, message, &sig[..sig.len() - 1]));
        assert!(!verify(&vk, message, b""));

        let again = sign(&sk, message);
        assert_ne!(sig, again);
        assert!(verify(&vk, message, &again));

        let shown = format!("{sk:?} {sk}");
        assert!(shown.contains("redacted"));
        assert!(shown.len() < 96);
        assert!(!shown.contains(&hex(&sk.expose()[..8])));
        assert!(bool::from(sk.ct_eq(&sk)));
    }

    #[test]
    fn ml_dsa_65_roundtrip() {
        roundtrip(SignerKind::MlDsa65);
    }

    #[test]
    fn ml_dsa_87_roundtrip() {
        roundtrip(SignerKind::MlDsa87);
    }

    #[test]
    fn slh_dsa_shake_256s_roundtrip() {
        roundtrip(SignerKind::SlhDsaShake256s);
    }

    #[test]
    fn signing_key_drop_wipes() {
        let (_vk, mut sk) = signer(SignerKind::MlDsa65);
        assert_eq!(sk.count(), SignerKind::MlDsa65.signing_len());
        sk.assert_wipe();
    }
}
