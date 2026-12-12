//! XChaCha20-Poly1305.
//!
//! `seal` draws a 24-byte nonce. The returned bytes are nonce, then
//! ciphertext, then the 16-byte tag. The caller does not pass a nonce.

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};

use crate::error::CryptoError;
use crate::secret::{wipe, SecretBytes};

pub const AEAD_KEY_LEN: usize = 32;
pub const AEAD_NONCE_LEN: usize = 24;
pub const AEAD_TAG_LEN: usize = 16;
pub const AEAD_OVERHEAD: usize = AEAD_NONCE_LEN + AEAD_TAG_LEN;

/// Encrypt `plain` under `key`. The key is 32 bytes.
///
/// A key of any other length is [`CryptoError::BadLength`].
pub fn seal(key: &SecretBytes, plain: &[u8]) -> Result<Vec<u8>, CryptoError> {
    if key.count() != AEAD_KEY_LEN {
        return Err(CryptoError::BadLength);
    }
    let mut nonce = [0u8; AEAD_NONCE_LEN];
    crate::random::fill_random(&mut nonce);
    let cipher =
        XChaCha20Poly1305::new_from_slice(key.expose()).map_err(|_| CryptoError::BadLength)?;
    let ct = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: plain,
                aad: b"",
            },
        )
        .map_err(|_| CryptoError::Rejected)?;
    let mut out = Vec::with_capacity(AEAD_NONCE_LEN + ct.len());
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    wipe(&mut nonce);
    Ok(out)
}

/// Decrypt a value produced by [`seal`].
///
/// A buffer shorter than the nonce plus the tag is [`CryptoError::BadLength`].
/// A bad tag is [`CryptoError::Rejected`] and no plaintext is returned.
pub fn open(key: &SecretBytes, boxed: &[u8]) -> Result<Vec<u8>, CryptoError> {
    if key.count() != AEAD_KEY_LEN {
        return Err(CryptoError::BadLength);
    }
    if boxed.len() < AEAD_OVERHEAD {
        return Err(CryptoError::BadLength);
    }
    let (nonce, ct) = boxed.split_at(AEAD_NONCE_LEN);
    let cipher =
        XChaCha20Poly1305::new_from_slice(key.expose()).map_err(|_| CryptoError::BadLength)?;
    cipher
        .decrypt(XNonce::from_slice(nonce), Payload { msg: ct, aad: b"" })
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
