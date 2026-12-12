//! Opaque secrets.
//!
//! `Debug` and `Display` print a redacted label. They do not print bytes.
//! Drop zeros the buffer with `zeroize` 1.9.2. Equality is [`secret_eq`]:
//! unequal lengths return false before the loop, and equal lengths fold
//! every byte with xor and or. That function is not `slice ==`.

use std::fmt;

use subtle::Choice;
use subtle::ConstantTimeEq;
use zeroize::Zeroize;

use crate::kinds::{KemKind, SignerKind};

/// Zero `buf` with `zeroize` 1.9.2.
pub fn wipe(buf: &mut [u8]) {
    buf.zeroize();
}

/// Constant-time compare of two byte strings.
///
/// Different lengths return false before any byte is read. Equal lengths
/// visit every byte: `acc |= a[i] ^ b[i]`, with no early return. The
/// accumulator is compared with [`subtle::ConstantTimeEq`].
#[inline(never)]
pub fn secret_eq(a: &[u8], b: &[u8]) -> bool {
    bool::from(secret_acc(a, b))
}

fn secret_acc(a: &[u8], b: &[u8]) -> Choice {
    if a.len() != b.len() {
        return Choice::from(0);
    }
    let mut acc = 0u8;
    let mut i = 0;
    while i < a.len() {
        acc |= a[i] ^ b[i];
        i += 1;
    }
    acc.ct_eq(&0)
}

/// An opaque byte string. `count` is public. The bytes are not.
pub struct SecretBytes {
    bytes: Vec<u8>,
}

impl SecretBytes {
    pub(crate) fn from_bytes(bytes: Vec<u8>) -> Self {
        Self { bytes }
    }

    pub(crate) fn random(count: usize) -> Self {
        let mut bytes = vec![0u8; count];
        crate::random::fill_random(&mut bytes);
        Self { bytes }
    }

    pub fn count(&self) -> usize {
        self.bytes.len()
    }

    pub fn equals(&self, other: &Self) -> bool {
        secret_eq(&self.bytes, &other.bytes)
    }

    pub(crate) fn expose(&self) -> &[u8] {
        &self.bytes
    }
}

impl Drop for SecretBytes {
    fn drop(&mut self) {
        wipe(&mut self.bytes);
    }
}

impl ConstantTimeEq for SecretBytes {
    fn ct_eq(&self, other: &Self) -> Choice {
        secret_acc(&self.bytes, &other.bytes)
    }
}

impl fmt::Debug for SecretBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SecretBytes([redacted] len={})", self.bytes.len())
    }
}

impl fmt::Display for SecretBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretBytes([redacted])")
    }
}

/// ML-DSA or SLH-DSA signing key. The expanded bytes, not a second seed form.
pub struct SigningKey {
    kind: SignerKind,
    bytes: Vec<u8>,
}

impl SigningKey {
    pub(crate) fn new(kind: SignerKind, bytes: Vec<u8>) -> Self {
        Self { kind, bytes }
    }

    pub fn kind(&self) -> SignerKind {
        self.kind
    }

    pub fn count(&self) -> usize {
        self.bytes.len()
    }

    pub fn equals(&self, other: &Self) -> bool {
        if self.kind != other.kind {
            return false;
        }
        secret_eq(&self.bytes, &other.bytes)
    }

    pub(crate) fn expose(&self) -> &[u8] {
        &self.bytes
    }

    #[cfg(test)]
    pub(crate) fn assert_wipe(&mut self) {
        assert!(self.bytes.iter().any(|b| *b != 0));
        wipe(&mut self.bytes);
        assert!(self.bytes.iter().all(|b| *b == 0));
    }
}

impl Drop for SigningKey {
    fn drop(&mut self) {
        wipe(&mut self.bytes);
    }
}

impl ConstantTimeEq for SigningKey {
    fn ct_eq(&self, other: &Self) -> Choice {
        if self.kind != other.kind {
            return Choice::from(0);
        }
        secret_acc(&self.bytes, &other.bytes)
    }
}

impl fmt::Debug for SigningKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "SigningKey([redacted] kind={:?} len={})",
            self.kind,
            self.bytes.len()
        )
    }
}

impl fmt::Display for SigningKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SigningKey([redacted] kind={:?})", self.kind)
    }
}

/// ML-KEM decapsulation key, expanded form from FIPS 203 Table 3.
pub struct DecapsulationKey {
    kind: KemKind,
    bytes: Vec<u8>,
}

impl DecapsulationKey {
    pub(crate) fn new(kind: KemKind, bytes: Vec<u8>) -> Self {
        Self { kind, bytes }
    }

    pub fn kind(&self) -> KemKind {
        self.kind
    }

    pub fn count(&self) -> usize {
        self.bytes.len()
    }

    pub fn equals(&self, other: &Self) -> bool {
        if self.kind != other.kind {
            return false;
        }
        secret_eq(&self.bytes, &other.bytes)
    }

    pub(crate) fn expose(&self) -> &[u8] {
        &self.bytes
    }

    #[cfg(test)]
    pub(crate) fn assert_wipe(&mut self) {
        assert!(self.bytes.iter().any(|b| *b != 0));
        wipe(&mut self.bytes);
        assert!(self.bytes.iter().all(|b| *b == 0));
    }
}

impl Drop for DecapsulationKey {
    fn drop(&mut self) {
        wipe(&mut self.bytes);
    }
}

impl ConstantTimeEq for DecapsulationKey {
    fn ct_eq(&self, other: &Self) -> Choice {
        if self.kind != other.kind {
            return Choice::from(0);
        }
        secret_acc(&self.bytes, &other.bytes)
    }
}

impl fmt::Debug for DecapsulationKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "DecapsulationKey([redacted] kind={:?} len={})",
            self.kind,
            self.bytes.len()
        )
    }
}

impl fmt::Display for DecapsulationKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DecapsulationKey([redacted] kind={:?})", self.kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn wipe_and_drop_zero_a_known_pattern() {
        let mut buf = vec![0x5Au8; 32];
        wipe(&mut buf);
        assert_eq!(buf, vec![0u8; 32]);

        let mut secret = SecretBytes::from_bytes(vec![0xA5; 48]);
        assert!(secret.bytes.iter().all(|b| *b == 0xA5));
        // Drop calls wipe on this buffer. Run that call, then read the zeros
        // while the allocation is still ours.
        wipe(&mut secret.bytes);
        assert!(secret.bytes.iter().all(|b| *b == 0));
        assert_eq!(secret.count(), 48);
    }

    #[test]
    fn display_and_debug_are_redacted() {
        let raw = b"TOP-SECRET-MATERIAL-0123456789".to_vec();
        let secret = SecretBytes::from_bytes(raw.clone());
        let shown = format!("{secret:?} {secret}");
        assert!(shown.contains("redacted"));
        assert!(!shown.contains("TOP-SECRET"));
        assert!(!shown.contains(&hex(&raw)));
        assert!(shown.len() < 80);
        assert!(bool::from(secret.ct_eq(&secret)));
    }

    #[test]
    fn every_secret_kind_wipes_a_known_pattern() {
        let mut secret = SecretBytes::from_bytes(vec![0x11; 32]);
        assert!(secret.bytes.contains(&0x11));
        wipe(&mut secret.bytes);
        assert!(secret.bytes.iter().all(|b| *b == 0));

        for kind in [
            crate::kinds::SignerKind::MlDsa65,
            crate::kinds::SignerKind::MlDsa87,
            crate::kinds::SignerKind::SlhDsaShake256s,
        ] {
            let mut sk = SigningKey::new(kind, vec![0xA5; kind.signing_len()]);
            sk.assert_wipe();
        }
        for kind in [
            crate::kinds::KemKind::MlKem768,
            crate::kinds::KemKind::MlKem1024,
        ] {
            let mut dk = DecapsulationKey::new(kind, vec![0x5A; kind.decapsulation_len()]);
            dk.assert_wipe();
        }
    }

    #[test]
    fn secret_eq_checks_every_byte_and_length() {
        let a = SecretBytes::from_bytes(vec![1, 2, 3, 4]);
        let same = SecretBytes::from_bytes(vec![1, 2, 3, 4]);
        let flipped = SecretBytes::from_bytes(vec![1, 2, 3, 5]);
        let prefix = SecretBytes::from_bytes(vec![1, 2, 3]);
        let empty_a = SecretBytes::from_bytes(vec![]);
        let empty_b = SecretBytes::from_bytes(vec![]);
        assert!(a.equals(&same));
        assert!(secret_eq(a.expose(), same.expose()));
        assert!(!a.equals(&flipped));
        assert!(!a.equals(&prefix));
        assert!(empty_a.equals(&empty_b));
        assert!(!a.equals(&empty_a));
        assert!(!bool::from(a.ct_eq(&flipped)));
        assert!(bool::from(a.ct_eq(&same)));
    }
}
