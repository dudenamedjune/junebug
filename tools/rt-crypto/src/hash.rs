//! BLAKE3-256, SHA-3-256, SHAKE256, and HKDF-SHA3-256.
//!
//! Each digest this module returns is 32 bytes, except SHAKE256, which takes
//! a length. HKDF output is a [`SecretBytes`].

use sha3::Digest;
use sha3::Sha3_256;
use shake::{ExtendableOutput, Shake256, Update, XofReader};

use crate::error::CryptoError;
use crate::secret::SecretBytes;

pub const DIGEST_LEN: usize = 32;

/// BLAKE3-256 of `body`.
pub fn hash(body: &[u8]) -> Vec<u8> {
    let mut hasher = blake3::Hasher::new();
    hasher.update(body);
    hasher.finalize().as_bytes().to_vec()
}

/// SHA-3-256 of `body`.
pub fn sha3(body: &[u8]) -> Vec<u8> {
    Sha3_256::digest(body).to_vec()
}

/// SHAKE256 of `body`, `count` bytes.
///
/// A `count` that does not fit in an allocation is [`CryptoError::BadLength`].
/// The failure returns before `Vec` asks the allocator for that many bytes.
pub fn shake(body: &[u8], count: usize) -> Result<Vec<u8>, CryptoError> {
    if count > isize::MAX as usize {
        return Err(CryptoError::BadLength);
    }
    let mut out = Vec::new();
    if out.try_reserve_exact(count).is_err() {
        return Err(CryptoError::BadLength);
    }
    out.resize(count, 0);
    let mut hasher = Shake256::default();
    hasher.update(body);
    let mut reader = hasher.finalize_xof();
    reader.read(&mut out);
    Ok(out)
}

/// HKDF-SHA3-256 output is at most 255 blocks (RFC 5869).
pub const DERIVE_MAX: usize = 255 * DIGEST_LEN;

/// HKDF-SHA3-256. The result is `count` secret bytes.
///
/// A `count` above [`DERIVE_MAX`] is [`CryptoError::BadLength`] and allocates
/// nothing. A shorter count that `expand` still rejects wipes the buffer
/// before returning.
pub fn derive(
    secret: &SecretBytes,
    salt: &[u8],
    info: &[u8],
    count: usize,
) -> Result<SecretBytes, CryptoError> {
    if count > DERIVE_MAX {
        return Err(CryptoError::BadLength);
    }
    // SHA-3 0.12 is not a digest CoreProxy, so HMAC goes through SimpleHkdf.
    // That is still HMAC-SHA3-256.
    let hk = hkdf::SimpleHkdf::<Sha3_256>::new(Some(salt), secret.expose());
    let mut okm = zeroize::Zeroizing::new(vec![0u8; count]);
    if hk.expand(info, &mut okm).is_err() {
        return Err(CryptoError::BadLength);
    }
    Ok(SecretBytes::from_bytes(std::mem::take(&mut *okm)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::random;

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn blake3_and_sha3_known_answers() {
        let blake_empty = "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262";
        let sha3_empty = "a7ffc6f8bf1ed76651c14756a061d662f580ff4de43b49fa82d80a4b80f8434a";
        let sha3_abc = "3a985da74fe225b2045c172d6bd390bd855f086e3e9d525b46bfe24511431532";
        assert_eq!(hash(b""), unhex(blake_empty));
        assert_eq!(hash(b"").len(), DIGEST_LEN);
        assert_eq!(sha3(b""), unhex(sha3_empty));
        assert_eq!(sha3(b"abc"), unhex(sha3_abc));
        assert_ne!(hash(b"abc"), hash(b"abd"));
        assert_ne!(sha3(b"abc"), sha3(b"abd"));
    }

    #[test]
    fn shake256_known_answer_and_length() {
        let shake_empty_32 = "46b9dd2b0ba88d13233b3feb743eeb243fcd52ea62b81b82b50c27646ed5762f";
        assert_eq!(shake(b"", 32).unwrap(), unhex(shake_empty_32));
        assert_eq!(shake(b"junebug", 0).unwrap(), Vec::<u8>::new());
        assert_eq!(shake(b"junebug", 64).unwrap().len(), 64);
        assert_ne!(shake(b"a", 32).unwrap(), shake(b"b", 32).unwrap());
        assert_eq!(
            shake(b"junebug", usize::MAX).err(),
            Some(CryptoError::BadLength)
        );
    }

    #[test]
    fn hkdf_is_deterministic_and_rejects_a_huge_length() {
        let secret = random(32);
        let a = derive(&secret, b"salt", b"info", 32).unwrap();
        let b = derive(&secret, b"salt", b"info", 32).unwrap();
        let c = derive(&secret, b"salt", b"other", 32).unwrap();
        assert!(a.equals(&b));
        assert!(!a.equals(&c));
        assert_eq!(a.count(), 32);
        // HMAC-SHA3-256 HKDF, IKM = 32 bytes of 0x11, salt = "salt", info = "info".
        let ikm = SecretBytes::from_bytes(vec![0x11; 32]);
        let known = derive(&ikm, b"salt", b"info", 32).unwrap();
        let expect = SecretBytes::from_bytes(unhex(
            "51e3f3a4beee64a3bfb301c8bc45eae61509b5ca0047fd6cc0be043087a24493",
        ));
        assert!(known.equals(&expect));
        assert!(derive(&secret, b"", b"", 0).unwrap().count() == 0);
        assert_eq!(
            derive(&secret, b"salt", b"info", 255 * 32 + 1).err(),
            Some(CryptoError::BadLength)
        );
        let shown = format!("{a:?}");
        assert!(shown.contains("redacted"));
        assert!(shown.len() < 64);
    }
}
