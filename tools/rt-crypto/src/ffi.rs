//! C and Wasm ABI.
//!
//! Callers own every buffer. Secret outputs are ordinary bytes the caller
//! wipes with [`jb_crypto_wipe`] when it is done with them. A null pointer
//! with a non-zero length is [`STATUS_NULL`] and is not dereferenced.
//!
//! `jb_fill_random` is the random source. On `wasm32-unknown-unknown` that
//! function imports `jb_random`.

#![allow(unsafe_code)]

use std::ptr;
use std::slice;

use crate::error::CryptoError;
use crate::kinds::{KemKind, SignerKind};
use crate::secret::{secret_eq, wipe, DecapsulationKey, SecretBytes, SigningKey};
use crate::{aead, hash, kem, sign};

pub const STATUS_OK: i32 = 0;
pub const STATUS_REJECTED: i32 = 1;
pub const STATUS_BAD_LENGTH: i32 = 2;
pub const STATUS_NULL: i32 = 3;
pub const STATUS_BAD_KIND: i32 = 4;

const KEM_768: u32 = 0;
const KEM_1024: u32 = 1;
const SIGN_65: u32 = 0;
const SIGN_87: u32 = 1;
const SIGN_SLH: u32 = 2;

fn status_of(err: CryptoError) -> i32 {
    match err {
        CryptoError::Rejected => STATUS_REJECTED,
        CryptoError::BadLength => STATUS_BAD_LENGTH,
    }
}

fn input<'a>(ptr: *const u8, len: usize) -> Result<&'a [u8], i32> {
    if len == 0 {
        return Ok(&[]);
    }
    if ptr.is_null() {
        return Err(STATUS_NULL);
    }
    Ok(unsafe { slice::from_raw_parts(ptr, len) })
}

fn write_out(src: &[u8], out: *mut u8, cap: usize, out_len: *mut usize) -> i32 {
    if out_len.is_null() || (out.is_null() && !src.is_empty()) {
        return STATUS_NULL;
    }
    if cap < src.len() {
        return STATUS_BAD_LENGTH;
    }
    if !src.is_empty() {
        unsafe { ptr::copy_nonoverlapping(src.as_ptr(), out, src.len()) };
    }
    unsafe { *out_len = src.len() };
    STATUS_OK
}

fn kem_kind(kind: u32) -> Result<KemKind, i32> {
    match kind {
        KEM_768 => Ok(KemKind::MlKem768),
        KEM_1024 => Ok(KemKind::MlKem1024),
        _ => Err(STATUS_BAD_KIND),
    }
}

fn signer_kind(kind: u32) -> Result<SignerKind, i32> {
    match kind {
        SIGN_65 => Ok(SignerKind::MlDsa65),
        SIGN_87 => Ok(SignerKind::MlDsa87),
        SIGN_SLH => Ok(SignerKind::SlhDsaShake256s),
        _ => Err(STATUS_BAD_KIND),
    }
}

/// Fill `out` with `len` random bytes. Returns 0, or panics with
/// `the operating system returned no random bytes` when the OS returns none.
#[no_mangle]
pub extern "C" fn jb_fill_random(out: *mut u8, len: usize) -> i32 {
    if len == 0 {
        return STATUS_OK;
    }
    if out.is_null() {
        return STATUS_NULL;
    }
    let buf = unsafe { slice::from_raw_parts_mut(out, len) };
    crate::random::fill_random(buf);
    STATUS_OK
}

/// Same operation as [`jb_fill_random`].
#[no_mangle]
pub extern "C" fn jb_crypto_random(out: *mut u8, len: usize) -> i32 {
    jb_fill_random(out, len)
}

/// Wipe `len` bytes at `buf` with `zeroize` 1.9.2.
#[no_mangle]
pub extern "C" fn jb_crypto_wipe(buf: *mut u8, len: usize) {
    if len == 0 || buf.is_null() {
        return;
    }
    let bytes = unsafe { slice::from_raw_parts_mut(buf, len) };
    wipe(bytes);
}

/// Constant-time compare. Returns 1 when equal, 0 otherwise.
///
/// Different lengths return 0. A null pointer with a non-zero length returns 0.
#[no_mangle]
pub extern "C" fn jb_secret_eq(a: *const u8, a_len: usize, b: *const u8, b_len: usize) -> i32 {
    let Ok(a) = input(a, a_len) else {
        return 0;
    };
    let Ok(b) = input(b, b_len) else {
        return 0;
    };
    i32::from(secret_eq(a, b))
}

/// Seal with XChaCha20-Poly1305. `out` receives nonce || ciphertext || tag.
#[no_mangle]
pub extern "C" fn jb_crypto_seal(
    key: *const u8,
    key_len: usize,
    plain: *const u8,
    plain_len: usize,
    out: *mut u8,
    out_cap: usize,
    out_len: *mut usize,
) -> i32 {
    let key = match input(key, key_len) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let plain = match input(plain, plain_len) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let key = SecretBytes::from_bytes(key.to_vec());
    match aead::seal(&key, plain) {
        Ok(sealed) => write_out(&sealed, out, out_cap, out_len),
        Err(err) => status_of(err),
    }
}

/// Open a blob produced by [`jb_crypto_seal`].
#[no_mangle]
pub extern "C" fn jb_crypto_open(
    key: *const u8,
    key_len: usize,
    boxed: *const u8,
    boxed_len: usize,
    out: *mut u8,
    out_cap: usize,
    out_len: *mut usize,
) -> i32 {
    let key = match input(key, key_len) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let boxed = match input(boxed, boxed_len) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let key = SecretBytes::from_bytes(key.to_vec());
    match aead::open(&key, boxed) {
        Ok(plain) => write_out(&plain, out, out_cap, out_len),
        Err(err) => status_of(err),
    }
}

/// Generate an ML-KEM key pair. `kind` 0 is ML-KEM-768, 1 is ML-KEM-1024.
#[no_mangle]
pub extern "C" fn jb_crypto_kem_keygen(
    kind: u32,
    ek_out: *mut u8,
    ek_cap: usize,
    ek_len: *mut usize,
    dk_out: *mut u8,
    dk_cap: usize,
    dk_len: *mut usize,
) -> i32 {
    let kind = match kem_kind(kind) {
        Ok(k) => k,
        Err(code) => return code,
    };
    let (ek, dk) = kem::kem(kind);
    let ek_status = write_out(ek.bytes(), ek_out, ek_cap, ek_len);
    if ek_status != STATUS_OK {
        return ek_status;
    }
    write_out(dk.expose(), dk_out, dk_cap, dk_len)
}

/// Encapsulate to `ek`. Writes the ciphertext and the 32-byte shared secret.
#[no_mangle]
pub extern "C" fn jb_crypto_encapsulate(
    kind: u32,
    ek: *const u8,
    ek_len: usize,
    ct_out: *mut u8,
    ct_cap: usize,
    ct_len: *mut usize,
    ss_out: *mut u8,
    ss_cap: usize,
    ss_len: *mut usize,
) -> i32 {
    let kind = match kem_kind(kind) {
        Ok(k) => k,
        Err(code) => return code,
    };
    let ek_bytes = match input(ek, ek_len) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let key = kem::EncapsulationKey::from_parts(kind, ek_bytes.to_vec());
    match kem::encapsulate(&key) {
        Ok((ct, ss)) => {
            let ct_status = write_out(&ct, ct_out, ct_cap, ct_len);
            if ct_status != STATUS_OK {
                return ct_status;
            }
            write_out(ss.expose(), ss_out, ss_cap, ss_len)
        }
        Err(err) => status_of(err),
    }
}

/// Decapsulate. A wrong ciphertext length is [`STATUS_BAD_LENGTH`].
#[no_mangle]
pub extern "C" fn jb_crypto_decapsulate(
    kind: u32,
    dk: *const u8,
    dk_len: usize,
    ct: *const u8,
    ct_len: usize,
    ss_out: *mut u8,
    ss_cap: usize,
    ss_len: *mut usize,
) -> i32 {
    let kind = match kem_kind(kind) {
        Ok(k) => k,
        Err(code) => return code,
    };
    let dk_bytes = match input(dk, dk_len) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let ct_bytes = match input(ct, ct_len) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let key = DecapsulationKey::new(kind, dk_bytes.to_vec());
    match kem::decapsulate(&key, ct_bytes) {
        Ok(ss) => write_out(ss.expose(), ss_out, ss_cap, ss_len),
        Err(err) => status_of(err),
    }
}

/// Generate a signing key. `kind` 0 is ML-DSA-65, 1 is ML-DSA-87, 2 is SLH-DSA-SHAKE-256s.
#[no_mangle]
pub extern "C" fn jb_crypto_signer_keygen(
    kind: u32,
    vk_out: *mut u8,
    vk_cap: usize,
    vk_len: *mut usize,
    sk_out: *mut u8,
    sk_cap: usize,
    sk_len: *mut usize,
) -> i32 {
    let kind = match signer_kind(kind) {
        Ok(k) => k,
        Err(code) => return code,
    };
    let (vk, sk) = sign::signer(kind);
    let vk_status = write_out(vk.bytes(), vk_out, vk_cap, vk_len);
    if vk_status != STATUS_OK {
        return vk_status;
    }
    write_out(sk.expose(), sk_out, sk_cap, sk_len)
}

/// Hedged sign.
#[no_mangle]
pub extern "C" fn jb_crypto_sign(
    kind: u32,
    sk: *const u8,
    sk_len: usize,
    msg: *const u8,
    msg_len: usize,
    sig_out: *mut u8,
    sig_cap: usize,
    sig_len: *mut usize,
) -> i32 {
    let kind = match signer_kind(kind) {
        Ok(k) => k,
        Err(code) => return code,
    };
    let sk_bytes = match input(sk, sk_len) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let msg = match input(msg, msg_len) {
        Ok(v) => v,
        Err(code) => return code,
    };
    if sk_bytes.len() != kind.signing_len() {
        return STATUS_BAD_LENGTH;
    }
    let key = SigningKey::new(kind, sk_bytes.to_vec());
    let sig = sign::sign(&key, msg);
    write_out(&sig, sig_out, sig_cap, sig_len)
}

/// Verify. Returns 1 when the signature is valid, 0 when it is not.
/// A null pointer with a non-zero length returns -1.
#[no_mangle]
pub extern "C" fn jb_crypto_verify(
    kind: u32,
    vk: *const u8,
    vk_len: usize,
    msg: *const u8,
    msg_len: usize,
    sig: *const u8,
    sig_len: usize,
) -> i32 {
    let kind = match signer_kind(kind) {
        Ok(k) => k,
        Err(_) => return 0,
    };
    let vk_bytes = match input(vk, vk_len) {
        Ok(v) => v,
        Err(_) => return -1,
    };
    let msg = match input(msg, msg_len) {
        Ok(v) => v,
        Err(_) => return -1,
    };
    let sig = match input(sig, sig_len) {
        Ok(v) => v,
        Err(_) => return -1,
    };
    let key = sign::VerifyingKey::from_parts(kind, vk_bytes.to_vec());
    i32::from(sign::verify(&key, msg, sig))
}

/// BLAKE3-256. `out_cap` must be at least 32.
#[no_mangle]
pub extern "C" fn jb_crypto_hash(
    body: *const u8,
    body_len: usize,
    out: *mut u8,
    out_cap: usize,
    out_len: *mut usize,
) -> i32 {
    let body = match input(body, body_len) {
        Ok(v) => v,
        Err(code) => return code,
    };
    write_out(&hash::hash(body), out, out_cap, out_len)
}

/// SHA-3-256. `out_cap` must be at least 32.
#[no_mangle]
pub extern "C" fn jb_crypto_sha3(
    body: *const u8,
    body_len: usize,
    out: *mut u8,
    out_cap: usize,
    out_len: *mut usize,
) -> i32 {
    let body = match input(body, body_len) {
        Ok(v) => v,
        Err(code) => return code,
    };
    write_out(&hash::sha3(body), out, out_cap, out_len)
}

/// SHAKE256. Writes `out_cap` bytes when `out_len` is set to that length on success.
#[no_mangle]
pub extern "C" fn jb_crypto_shake(
    body: *const u8,
    body_len: usize,
    out: *mut u8,
    out_cap: usize,
    out_len: *mut usize,
) -> i32 {
    let body = match input(body, body_len) {
        Ok(v) => v,
        Err(code) => return code,
    };
    if out_len.is_null() {
        return STATUS_NULL;
    }
    let count = unsafe { *out_len };
    if out.is_null() && count != 0 {
        return STATUS_NULL;
    }
    if out_cap < count {
        return STATUS_BAD_LENGTH;
    }
    let digest = hash::shake(body, count);
    write_out(&digest, out, out_cap, out_len)
}

/// HKDF-SHA3-256. On entry `*out_len` is the requested length.
#[no_mangle]
pub extern "C" fn jb_crypto_derive(
    secret: *const u8,
    secret_len: usize,
    salt: *const u8,
    salt_len: usize,
    info: *const u8,
    info_len: usize,
    out: *mut u8,
    out_cap: usize,
    out_len: *mut usize,
) -> i32 {
    let secret = match input(secret, secret_len) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let salt = match input(salt, salt_len) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let info = match input(info, info_len) {
        Ok(v) => v,
        Err(code) => return code,
    };
    if out_len.is_null() {
        return STATUS_NULL;
    }
    let count = unsafe { *out_len };
    let secret = SecretBytes::from_bytes(secret.to_vec());
    match hash::derive(&secret, salt, info, count) {
        Ok(okm) => write_out(okm.expose(), out, out_cap, out_len),
        Err(err) => status_of(err),
    }
}

/// ML-DSA-65 sign and verify, then XChaCha20-Poly1305 seal and open.
/// A flipped signature and a flipped tag are rejected. Returns 0 when both hold.
#[no_mangle]
pub extern "C" fn jb_crypto_prove() -> i32 {
    if !prove_dsa() {
        return 1;
    }
    if !prove_aead() {
        return 2;
    }
    STATUS_OK
}

fn prove_dsa() -> bool {
    let (vk, sk) = sign::signer(crate::kinds::SignerKind::MlDsa65);
    let message = b"junebug";
    let sig = sign::sign(&sk, message);
    if !sign::verify(&vk, message, &sig) {
        return false;
    }
    let mut bad = sig;
    let Some(first) = bad.first_mut() else {
        return false;
    };
    *first ^= 0xff;
    !sign::verify(&vk, message, &bad)
}

fn prove_aead() -> bool {
    let key = crate::secret::SecretBytes::random(aead::AEAD_KEY_LEN);
    let plain = b"junebug seal";
    let Ok(sealed) = aead::seal(&key, plain) else {
        return false;
    };
    let Ok(opened) = aead::open(&key, &sealed) else {
        return false;
    };
    if opened.as_slice() != plain {
        return false;
    }
    let mut bad = sealed;
    let Some(last) = bad.last_mut() else {
        return false;
    };
    *last ^= 0xff;
    aead::open(&key, &bad).is_err()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aead::AEAD_OVERHEAD;
    use crate::kinds::KemKind;

    #[test]
    fn prove_signs_and_seals() {
        assert_eq!(jb_crypto_prove(), STATUS_OK);
    }

    #[test]
    fn ffi_aead_hash_and_null() {
        let mut key = [0u8; 32];
        assert_eq!(jb_fill_random(key.as_mut_ptr(), key.len()), STATUS_OK);
        let plain = b"ffi";
        let mut sealed = vec![0u8; plain.len() + AEAD_OVERHEAD];
        let mut sealed_len = 0usize;
        assert_eq!(
            jb_crypto_seal(
                key.as_ptr(),
                key.len(),
                plain.as_ptr(),
                plain.len(),
                sealed.as_mut_ptr(),
                sealed.len(),
                &mut sealed_len,
            ),
            STATUS_OK
        );
        assert_eq!(sealed_len, sealed.len());
        let mut opened = [0u8; 8];
        let mut opened_len = 0usize;
        assert_eq!(
            jb_crypto_open(
                key.as_ptr(),
                key.len(),
                sealed.as_ptr(),
                sealed_len,
                opened.as_mut_ptr(),
                opened.len(),
                &mut opened_len,
            ),
            STATUS_OK
        );
        assert_eq!(&opened[..opened_len], plain);

        sealed[sealed_len - 1] ^= 1;
        assert_eq!(
            jb_crypto_open(
                key.as_ptr(),
                key.len(),
                sealed.as_ptr(),
                sealed_len,
                opened.as_mut_ptr(),
                opened.len(),
                &mut opened_len,
            ),
            STATUS_REJECTED
        );

        assert_eq!(
            jb_crypto_seal(
                std::ptr::null(),
                32,
                plain.as_ptr(),
                plain.len(),
                sealed.as_mut_ptr(),
                sealed.len(),
                &mut sealed_len,
            ),
            STATUS_NULL
        );

        let mut dig = [0u8; 32];
        let mut dig_len = 0usize;
        assert_eq!(
            jb_crypto_hash(
                b"abc".as_ptr(),
                3,
                dig.as_mut_ptr(),
                dig.len(),
                &mut dig_len
            ),
            STATUS_OK
        );
        assert_eq!(dig_len, 32);
        assert_eq!(&dig, crate::hash::hash(b"abc").as_slice());
        assert_eq!(
            jb_crypto_sha3(
                b"abc".as_ptr(),
                3,
                dig.as_mut_ptr(),
                dig.len(),
                &mut dig_len
            ),
            STATUS_OK
        );
        assert_eq!(&dig, crate::hash::sha3(b"abc").as_slice());

        let mut a = [1u8, 2, 3];
        let b = [1u8, 2, 3];
        let c = [1u8, 2, 4];
        assert_eq!(jb_secret_eq(a.as_ptr(), 3, b.as_ptr(), 3), 1);
        assert_eq!(jb_secret_eq(a.as_ptr(), 3, c.as_ptr(), 3), 0);
        assert_eq!(jb_secret_eq(a.as_ptr(), 3, b.as_ptr(), 2), 0);
        jb_crypto_wipe(a.as_mut_ptr(), a.len());
        assert_eq!(a, [0, 0, 0]);
    }

    #[test]
    fn ffi_kem_768_roundtrip_and_bad_key() {
        let kind = KemKind::MlKem768;
        let mut ek = vec![0u8; kind.encapsulation_len()];
        let mut dk = vec![0u8; kind.decapsulation_len()];
        let mut ek_len = 0usize;
        let mut dk_len = 0usize;
        assert_eq!(
            jb_crypto_kem_keygen(
                KEM_768,
                ek.as_mut_ptr(),
                ek.len(),
                &mut ek_len,
                dk.as_mut_ptr(),
                dk.len(),
                &mut dk_len,
            ),
            STATUS_OK
        );
        let mut ct = vec![0u8; kind.ciphertext_len()];
        let mut ss = vec![0u8; 32];
        let mut ct_len = 0usize;
        let mut ss_len = 0usize;
        assert_eq!(
            jb_crypto_encapsulate(
                KEM_768,
                ek.as_ptr(),
                ek_len,
                ct.as_mut_ptr(),
                ct.len(),
                &mut ct_len,
                ss.as_mut_ptr(),
                ss.len(),
                &mut ss_len,
            ),
            STATUS_OK
        );
        let mut ss2 = vec![0u8; 32];
        let mut ss2_len = 0usize;
        assert_eq!(
            jb_crypto_decapsulate(
                KEM_768,
                dk.as_ptr(),
                dk_len,
                ct.as_ptr(),
                ct_len,
                ss2.as_mut_ptr(),
                ss2.len(),
                &mut ss2_len,
            ),
            STATUS_OK
        );
        assert_eq!(ss_len, 32);
        assert_eq!(jb_secret_eq(ss.as_ptr(), ss_len, ss2.as_ptr(), ss2_len), 1);

        let bad = crate::kem::bad_modulus_key(kind);
        assert_eq!(
            jb_crypto_encapsulate(
                KEM_768,
                bad.bytes().as_ptr(),
                bad.count(),
                ct.as_mut_ptr(),
                ct.len(),
                &mut ct_len,
                ss.as_mut_ptr(),
                ss.len(),
                &mut ss_len,
            ),
            STATUS_REJECTED
        );
        assert_eq!(
            jb_crypto_kem_keygen(
                9,
                ek.as_mut_ptr(),
                ek.len(),
                &mut ek_len,
                dk.as_mut_ptr(),
                dk.len(),
                &mut dk_len,
            ),
            STATUS_BAD_KIND
        );
        jb_crypto_wipe(dk.as_mut_ptr(), dk.len());
        jb_crypto_wipe(ss.as_mut_ptr(), ss.len());
        jb_crypto_wipe(ss2.as_mut_ptr(), ss2.len());
    }
}
