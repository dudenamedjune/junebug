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
use slh_dsa::signature::Verifier;
use slh_dsa::{
    Shake256s, Signature as SlhSignature, SigningKey as SlhSigningKey,
    VerifyingKey as SlhVerifyingKey,
};

use crate::kinds::SignerKind;
use crate::random::fill_random;
use crate::secret::{wipe, SigningKey};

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
pub fn sign(key: &SigningKey, message: &[u8]) -> Vec<u8> {
    match key.kind() {
        SignerKind::MlDsa65 => mldsa_sign::<MlDsa65>(key.expose(), message),
        SignerKind::MlDsa87 => mldsa_sign::<MlDsa87>(key.expose(), message),
        SignerKind::SlhDsaShake256s => slh_sign(key.expose(), message),
    }
}

/// `true` when `signature` is a signature of `message` under `key`.
///
/// A wrong length is `false`. This does not panic.
pub fn verify(key: &VerifyingKey, message: &[u8], signature: &[u8]) -> bool {
    match key.kind() {
        SignerKind::MlDsa65 => mldsa_verify::<MlDsa65>(key.bytes(), message, signature),
        SignerKind::MlDsa87 => mldsa_verify::<MlDsa87>(key.bytes(), message, signature),
        SignerKind::SlhDsaShake256s => slh_verify(key.bytes(), message, signature),
    }
}

struct OsRng;

impl TryRng for OsRng {
    type Error = core::convert::Infallible;

    fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
        let mut buf = [0u8; 4];
        fill_random(&mut buf);
        Ok(u32::from_le_bytes(buf))
    }

    fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
        let mut buf = [0u8; 8];
        fill_random(&mut buf);
        Ok(u64::from_le_bytes(buf))
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), Self::Error> {
        fill_random(dest);
        Ok(())
    }
}

impl TryCryptoRng for OsRng {}

fn mldsa_keygen<P: ml_dsa::MlDsaParams>(kind: SignerKind) -> (VerifyingKey, SigningKey) {
    let mut raw = [0u8; 32];
    fill_random(&mut raw);
    let seed = ml_dsa::Seed::from(raw);
    wipe(&mut raw);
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

fn mldsa_sign<P: ml_dsa::MlDsaParams>(sk: &[u8], message: &[u8]) -> Vec<u8> {
    let enc = ExpandedSigningKeyBytes::<P>::try_from(sk).expect("signing key length");
    #[allow(deprecated)]
    let exp = ExpandedSigningKey::<P>::from_expanded(&enc);
    let sig = exp
        .sign_randomized(message, b"", &mut OsRng)
        .expect("ML-DSA sign");
    sig.encode().as_slice().to_vec()
}

fn mldsa_verify<P: ml_dsa::MlDsaParams>(pk: &[u8], message: &[u8], signature: &[u8]) -> bool {
    let Ok(pk) = EncodedVerifyingKey::<P>::try_from(pk) else {
        return false;
    };
    let Ok(sigb) = EncodedSignature::<P>::try_from(signature) else {
        return false;
    };
    let Some(sig) = MlSignature::<P>::decode(&sigb) else {
        return false;
    };
    MlVerifyingKey::<P>::decode(&pk).verify_with_context(message, b"", &sig)
}

fn slh_keygen() -> (VerifyingKey, SigningKey) {
    let mut raw = [0u8; 96];
    fill_random(&mut raw);
    let sk = SlhSigningKey::<Shake256s>::slh_keygen_internal(&raw[..32], &raw[32..64], &raw[64..]);
    wipe(&mut raw);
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

fn slh_sign(sk: &[u8], message: &[u8]) -> Vec<u8> {
    let sk = SlhSigningKey::<Shake256s>::try_from(sk).expect("signing key");
    let mut rnd = [0u8; 32];
    fill_random(&mut rnd);
    let sig = sk
        .try_sign_with_context(message, b"", Some(&rnd))
        .expect("SLH-DSA sign");
    wipe(&mut rnd);
    sig.to_bytes().as_slice().to_vec()
}

fn slh_verify(pk: &[u8], message: &[u8], signature: &[u8]) -> bool {
    let Ok(vk) = SlhVerifyingKey::<Shake256s>::try_from(pk) else {
        return false;
    };
    let Ok(sig) = SlhSignature::<Shake256s>::try_from(signature) else {
        return false;
    };
    vk.verify(message, &sig).is_ok()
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
