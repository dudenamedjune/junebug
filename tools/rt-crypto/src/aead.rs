//! XChaCha20-Poly1305.
//!
//! `seal` draws a 24-byte nonce. The returned bytes are nonce, then
//! ciphertext, then the 16-byte tag. The caller does not pass a nonce.

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};

use crate::error::CryptoError;
use crate::secret::SecretBytes;

pub const AEAD_KEY_LEN: usize = 32;
pub const AEAD_NONCE_LEN: usize = 24;
pub const AEAD_TAG_LEN: usize = 16;
pub const AEAD_OVERHEAD: usize = AEAD_NONCE_LEN + AEAD_TAG_LEN;

/// Encrypt `plain` under `key`. The key is 32 bytes.
///
/// A key of any other length is [`CryptoError::BadLength`]. The nonce is drawn
/// here and wiped on both the success path and the error path. Associated data
/// is empty. [`seal_with`] is the same cipher with a caller-supplied nonce and
/// associated data, used by the known-answer tests.
pub fn seal(key: &SecretBytes, plain: &[u8]) -> Result<Vec<u8>, CryptoError> {
    if key.count() != AEAD_KEY_LEN {
        return Err(CryptoError::BadLength);
    }
    let mut nonce = zeroize::Zeroizing::new([0u8; AEAD_NONCE_LEN]);
    crate::random::fill_random(&mut nonce[..]);
    let ct = seal_with(key, nonce.as_slice(), b"", plain)?;
    let mut out = Vec::with_capacity(AEAD_NONCE_LEN + ct.len());
    out.extend_from_slice(nonce.as_slice());
    out.extend_from_slice(&ct);
    Ok(out)
}

/// Decrypt a value produced by [`seal`].
///
/// A buffer shorter than the nonce plus the tag is [`CryptoError::BadLength`].
/// A bad tag is [`CryptoError::Rejected`] and no plaintext is returned.
/// The cipher checks the tag before applying the keystream, so a rejected
/// open does not materialize plaintext.
pub fn open(key: &SecretBytes, boxed: &[u8]) -> Result<Vec<u8>, CryptoError> {
    if key.count() != AEAD_KEY_LEN {
        return Err(CryptoError::BadLength);
    }
    if boxed.len() < AEAD_OVERHEAD {
        return Err(CryptoError::BadLength);
    }
    let (nonce, ct) = boxed.split_at(AEAD_NONCE_LEN);
    open_with(key, nonce, b"", ct)
}

/// XChaCha20-Poly1305 with an explicit nonce and associated data.
///
/// `seal` and `open` call this with a random nonce and empty associated data.
/// The returned bytes are ciphertext then the 16-byte tag. A nonce that is not
/// 24 bytes, or a key that is not 32 bytes, is [`CryptoError::BadLength`].
pub(crate) fn seal_with(
    key: &SecretBytes,
    nonce: &[u8],
    aad: &[u8],
    plain: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    if key.count() != AEAD_KEY_LEN || nonce.len() != AEAD_NONCE_LEN {
        return Err(CryptoError::BadLength);
    }
    let cipher =
        XChaCha20Poly1305::new_from_slice(key.expose()).map_err(|_| CryptoError::BadLength)?;
    cipher
        .encrypt(XNonce::from_slice(nonce), Payload { msg: plain, aad })
        .map_err(|_| CryptoError::Rejected)
}

/// Inverse of [`seal_with`]. `boxed` is ciphertext then tag, with no nonce.
///
/// A wrong associated data, a flipped tag, or a flipped ciphertext byte is
/// [`CryptoError::Rejected`]. No plaintext is returned on that path.
pub(crate) fn open_with(
    key: &SecretBytes,
    nonce: &[u8],
    aad: &[u8],
    boxed: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    if key.count() != AEAD_KEY_LEN || nonce.len() != AEAD_NONCE_LEN {
        return Err(CryptoError::BadLength);
    }
    if boxed.len() < AEAD_TAG_LEN {
        return Err(CryptoError::BadLength);
    }
    let cipher =
        XChaCha20Poly1305::new_from_slice(key.expose()).map_err(|_| CryptoError::BadLength)?;
    cipher
        .decrypt(XNonce::from_slice(nonce), Payload { msg: boxed, aad })
        .map_err(|_| CryptoError::Rejected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::random;

    #[test]
    fn seal_open_roundtrip_and_overhead() {
        let key = random(AEAD_KEY_LEN);
        let plain = b"hi";
        let sealed = seal(&key, plain).unwrap();
        assert_eq!(sealed.len(), plain.len() + AEAD_OVERHEAD);
        let opened = open(&key, &sealed).unwrap();
        assert_eq!(opened, plain);

        let empty = seal(&key, b"").unwrap();
        assert_eq!(empty.len(), AEAD_OVERHEAD);
        assert_eq!(open(&key, &empty).unwrap(), b"");

        let again = seal(&key, plain).unwrap();
        assert_ne!(&sealed[..AEAD_NONCE_LEN], &again[..AEAD_NONCE_LEN]);
    }

    #[test]
    fn tampered_ciphertext_and_bad_lengths_are_rejected() {
        let key = random(AEAD_KEY_LEN);
        let mut sealed = seal(&key, b"junebug").unwrap();
        let last = sealed.len() - 1;
        sealed[last] ^= 0x01;
        assert_eq!(open(&key, &sealed).err(), Some(CryptoError::Rejected));

        sealed[last] ^= 0x01;
        let ct_byte = AEAD_NONCE_LEN;
        sealed[ct_byte] ^= 0x80;
        assert_eq!(open(&key, &sealed).err(), Some(CryptoError::Rejected));

        assert_eq!(
            open(&key, &sealed[..AEAD_OVERHEAD - 1]).err(),
            Some(CryptoError::BadLength)
        );
        let short_key = random(16);
        assert_eq!(seal(&short_key, b"hi").err(), Some(CryptoError::BadLength));
        assert_eq!(
            open(&short_key, &sealed).err(),
            Some(CryptoError::BadLength)
        );
    }
}
