//! ML-KEM-768 and ML-KEM-1024.
//!
//! Encapsulation checks the public key first. A coefficient outside `0..3329`
//! is [`CryptoError::Rejected`]. The runtime does not encapsulate a key that
//! failed that check. Decapsulation of a ciphertext with the parameter set's
//! length always returns a secret. Any other length is [`CryptoError::BadLength`].

use ml_kem::ml_kem_1024;
use ml_kem::ml_kem_768;
#[allow(deprecated)]
use ml_kem::{Decapsulate, ExpandedKeyEncoding, Key, KeyExport, Seed, B32};

use crate::error::CryptoError;
use crate::kinds::KemKind;
use crate::random::fill_random;
use crate::secret::{DecapsulationKey, SecretBytes};

/// Public encapsulation key. The bytes are ordinary public data.
#[derive(Clone, PartialEq, Eq)]
pub struct EncapsulationKey {
    kind: KemKind,
    bytes: Vec<u8>,
}

impl EncapsulationKey {
    pub(crate) fn from_parts(kind: KemKind, bytes: Vec<u8>) -> Self {
        Self { kind, bytes }
    }

    pub fn kind(&self) -> KemKind {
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

impl std::fmt::Debug for EncapsulationKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "EncapsulationKey(kind={:?} len={})",
            self.kind,
            self.bytes.len()
        )
    }
}

/// Generate an encapsulation key and its decapsulation key.
///
/// The decapsulation key is the expanded form from FIPS 203 Table 3.
pub fn kem(kind: KemKind) -> (EncapsulationKey, DecapsulationKey) {
    match kind {
        KemKind::MlKem768 => kem768(),
        KemKind::MlKem1024 => kem1024(),
    }
}

/// Check `key`, then encapsulate a fresh shared secret.
pub fn encapsulate(key: &EncapsulationKey) -> Result<(Vec<u8>, SecretBytes), CryptoError> {
    let mut msg = zeroize::Zeroizing::new([0u8; 32]);
    fill_random(&mut msg[..]);
    encapsulate_with_message(key, &msg)
}

/// Decapsulate.
///
/// A ciphertext whose length is the parameter set's length always returns a
/// secret. ML-KEM does not report whether the sender was honest. Any other
/// length is [`CryptoError::BadLength`].
pub fn decapsulate(key: &DecapsulationKey, ciphertext: &[u8]) -> Result<SecretBytes, CryptoError> {
    if ciphertext.len() != key.kind().ciphertext_len() {
        return Err(CryptoError::BadLength);
    }
    match key.kind() {
        KemKind::MlKem768 => decapsulate768(key.expose(), ciphertext),
        KemKind::MlKem1024 => decapsulate1024(key.expose(), ciphertext),
    }
}

fn kem768() -> (EncapsulationKey, DecapsulationKey) {
    let mut raw = zeroize::Zeroizing::new([0u8; 64]);
    fill_random(&mut raw[..]);
    kem_from_seed(KemKind::MlKem768, &raw)
}

fn kem1024() -> (EncapsulationKey, DecapsulationKey) {
    let mut raw = zeroize::Zeroizing::new([0u8; 64]);
    fill_random(&mut raw[..]);
    kem_from_seed(KemKind::MlKem1024, &raw)
}

/// Key generation from a 64-byte seed, `d` then `z` (FIPS 203).
///
/// [`kem`] draws the seed and calls this. The known-answer tests pass a
/// fixed seed.
pub(crate) fn kem_from_seed(
    kind: KemKind,
    seed: &[u8; 64],
) -> (EncapsulationKey, DecapsulationKey) {
    match kind {
        KemKind::MlKem768 => kem_from_seed_768(seed),
        KemKind::MlKem1024 => kem_from_seed_1024(seed),
    }
}

fn kem_from_seed_768(seed: &[u8; 64]) -> (EncapsulationKey, DecapsulationKey) {
    let dk = ml_kem_768::DecapsulationKey::from_seed(Seed::from(*seed));
    let ek = dk.encapsulation_key().to_bytes();
    #[allow(deprecated)]
    let expanded = dk.to_expanded_bytes();
    (
        EncapsulationKey {
            kind: KemKind::MlKem768,
            bytes: ek.as_slice().to_vec(),
        },
        DecapsulationKey::new(KemKind::MlKem768, expanded.as_slice().to_vec()),
    )
}

fn kem_from_seed_1024(seed: &[u8; 64]) -> (EncapsulationKey, DecapsulationKey) {
    let dk = ml_kem_1024::DecapsulationKey::from_seed(Seed::from(*seed));
    let ek = dk.encapsulation_key().to_bytes();
    #[allow(deprecated)]
    let expanded = dk.to_expanded_bytes();
    (
        EncapsulationKey {
            kind: KemKind::MlKem1024,
            bytes: ek.as_slice().to_vec(),
        },
        DecapsulationKey::new(KemKind::MlKem1024, expanded.as_slice().to_vec()),
    )
}

/// Encapsulate with a fixed 32-byte message.
///
/// [`encapsulate`] draws the message and calls this. The known-answer tests
/// pass the message from the vector.
pub(crate) fn encapsulate_with_message(
    key: &EncapsulationKey,
    message: &[u8; 32],
) -> Result<(Vec<u8>, SecretBytes), CryptoError> {
    match key.kind {
        KemKind::MlKem768 => encapsulate768(key.bytes(), message),
        KemKind::MlKem1024 => encapsulate1024(key.bytes(), message),
    }
}

fn encapsulate768(bytes: &[u8], message: &[u8; 32]) -> Result<(Vec<u8>, SecretBytes), CryptoError> {
    let key =
        Key::<ml_kem_768::EncapsulationKey>::try_from(bytes).map_err(|_| CryptoError::BadLength)?;
    let ek = ml_kem_768::EncapsulationKey::new(&key).map_err(|_| CryptoError::Rejected)?;
    let (ct, ss) = ek.encapsulate_deterministic(&B32::from(*message));
    Ok((
        ct.as_slice().to_vec(),
        SecretBytes::from_bytes(ss.as_slice().to_vec()),
    ))
}

fn encapsulate1024(
    bytes: &[u8],
    message: &[u8; 32],
) -> Result<(Vec<u8>, SecretBytes), CryptoError> {
    let key = Key::<ml_kem_1024::EncapsulationKey>::try_from(bytes)
        .map_err(|_| CryptoError::BadLength)?;
    let ek = ml_kem_1024::EncapsulationKey::new(&key).map_err(|_| CryptoError::Rejected)?;
    let (ct, ss) = ek.encapsulate_deterministic(&B32::from(*message));
    Ok((
        ct.as_slice().to_vec(),
        SecretBytes::from_bytes(ss.as_slice().to_vec()),
    ))
}

fn decapsulate768(dk_bytes: &[u8], ct_bytes: &[u8]) -> Result<SecretBytes, CryptoError> {
    let arr = ml_kem::ExpandedDecapsulationKey::<ml_kem::MlKem768>::try_from(dk_bytes)
        .map_err(|_| CryptoError::BadLength)?;
    #[allow(deprecated)]
    let dk = ml_kem_768::DecapsulationKey::from_expanded_bytes(&arr)
        .map_err(|_| CryptoError::Rejected)?;
    let ct = ml_kem_768::Ciphertext::try_from(ct_bytes).map_err(|_| CryptoError::BadLength)?;
    let ss = Decapsulate::decapsulate(&dk, &ct);
    Ok(SecretBytes::from_bytes(ss.as_slice().to_vec()))
}

fn decapsulate1024(dk_bytes: &[u8], ct_bytes: &[u8]) -> Result<SecretBytes, CryptoError> {
    let arr = ml_kem::ExpandedDecapsulationKey::<ml_kem::MlKem1024>::try_from(dk_bytes)
        .map_err(|_| CryptoError::BadLength)?;
    #[allow(deprecated)]
    let dk = ml_kem_1024::DecapsulationKey::from_expanded_bytes(&arr)
        .map_err(|_| CryptoError::Rejected)?;
    let ct = ml_kem_1024::Ciphertext::try_from(ct_bytes).map_err(|_| CryptoError::BadLength)?;
    let ss = Decapsulate::decapsulate(&dk, &ct);
    Ok(SecretBytes::from_bytes(ss.as_slice().to_vec()))
}

/// Build an encapsulation key of the right length whose first coefficient is 3329.
///
/// FIPS 203 encodes coefficients as 12-bit little-endian values. 3329 is `0x0D01`,
/// which is outside `0..3329`.
#[cfg(test)]
pub(crate) fn bad_modulus_key(kind: KemKind) -> EncapsulationKey {
    let mut bytes = vec![0u8; kind.encapsulation_len()];
    bytes[0] = 0x01;
    bytes[1] = 0x0d;
    EncapsulationKey { kind, bytes }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip(kind: KemKind) {
        let (ek, dk) = kem(kind);
        assert_eq!(ek.kind(), kind);
        assert_eq!(ek.count(), kind.encapsulation_len());
        assert_eq!(dk.kind(), kind);
        assert_eq!(dk.count(), kind.decapsulation_len());
        let (ct, ss1) = encapsulate(&ek).unwrap();
        assert_eq!(ct.len(), kind.ciphertext_len());
        assert_eq!(ss1.count(), kind.shared_len());
        let ss2 = decapsulate(&dk, &ct).unwrap();
        assert!(ss1.equals(&ss2));
        assert!(bool::from(subtle::ConstantTimeEq::ct_eq(&ss1, &ss2)));

        let shown = format!("{dk:?} {dk}");
        assert!(shown.contains("redacted"));
        assert!(shown.len() < 160);
        assert!(!shown.contains(&hex(&dk.expose()[..8])));
    }

    fn hex(bytes: &[u8]) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut out = String::with_capacity(bytes.len() * 2);
        for b in bytes {
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0xf) as usize] as char);
        }
        out
    }

    #[test]
    fn ml_kem_768_roundtrip() {
        roundtrip(KemKind::MlKem768);
    }

    #[test]
    fn ml_kem_1024_roundtrip() {
        roundtrip(KemKind::MlKem1024);
    }

    #[test]
    fn bad_modulus_and_bad_length_are_rejected() {
        for kind in [KemKind::MlKem768, KemKind::MlKem1024] {
            let bad = bad_modulus_key(kind);
            assert_eq!(bad.count(), kind.encapsulation_len());
            assert_eq!(encapsulate(&bad).err(), Some(CryptoError::Rejected));

            let mut ff = vec![0xffu8; kind.encapsulation_len()];
            let all_ones = EncapsulationKey {
                kind,
                bytes: ff.clone(),
            };
            assert_eq!(encapsulate(&all_ones).err(), Some(CryptoError::Rejected));

            ff.pop();
            let short = EncapsulationKey { kind, bytes: ff };
            assert_eq!(encapsulate(&short).err(), Some(CryptoError::BadLength));

            let (_ek, dk) = kem(kind);
            assert_eq!(
                decapsulate(&dk, &[0u8; 3]).err(),
                Some(CryptoError::BadLength)
            );
            let mut long = vec![0u8; kind.ciphertext_len() + 1];
            long[0] = 1;
            assert_eq!(decapsulate(&dk, &long).err(), Some(CryptoError::BadLength));
        }
    }

    #[test]
    fn ciphertext_bitflips_do_not_panic() {
        let (ek, dk) = kem(KemKind::MlKem768);
        let (ct, honest) = encapsulate(&ek).unwrap();
        let mut state = 0xC0FFEE_u64;
        let mut differed = 0usize;
        let mut same = 0usize;
        let flips = 1024usize;
        for _ in 0..flips {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let bit = (state as usize) % (ct.len() * 8);
            let mut flipped = ct.clone();
            flipped[bit / 8] ^= 1 << (bit % 8);
            let out = decapsulate(&dk, &flipped)
                .expect("decapsulate panicked or rejected a full-length ciphertext");
            if out.equals(&honest) {
                same += 1;
            } else {
                differed += 1;
            }
        }
        assert_eq!(differed + same, flips);
        assert!(differed > 0);
    }

    #[test]
    fn decapsulation_key_drop_wipes() {
        let (_ek, mut dk) = kem(KemKind::MlKem768);
        assert_eq!(dk.count(), KemKind::MlKem768.decapsulation_len());
        dk.assert_wipe();
    }
}
