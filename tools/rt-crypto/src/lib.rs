//! One proof entry the codegen links when a program calls `cryptoProve`.
//!
//! ML-DSA-65 sign and verify, then XChaCha20-Poly1305 seal and open.
//! A bad signature and a bad tag are rejected. The function returns 0
//! when both round trips hold.

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use ml_dsa::signature::{Keypair, Signer, Verifier};
use ml_dsa::{MlDsa65, Signature, SigningKey};
use zeroize::Zeroize;

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod browser_random {
    #[link(wasm_import_module = "jb")]
    extern "C" {
        fn jb_random(ptr: *mut u8, len: i32) -> i32;
    }

    fn fill(buf: &mut [u8]) -> Result<(), getrandom::Error> {
        if buf.len() > i32::MAX as usize {
            return Err(getrandom::Error::UNSUPPORTED);
        }
        let rc = unsafe { jb_random(buf.as_mut_ptr(), buf.len() as i32) };
        if rc == 0 {
            Ok(())
        } else {
            Err(getrandom::Error::UNSUPPORTED)
        }
    }

    getrandom::register_custom_getrandom!(fill);
}

fn random(buf: &mut [u8]) -> bool {
    getrandom::getrandom(buf).is_ok()
}

fn prove_dsa() -> bool {
    let mut seed = [0u8; 32];
    if !random(&mut seed) {
        return false;
    }
    let sk = SigningKey::<MlDsa65>::from_seed(&seed.into());
    seed.zeroize();
    let message = b"junebug";
    let Ok(sig) = sk.try_sign(message) else {
        return false;
    };
    if sk.verifying_key().verify(message, &sig).is_err() {
        return false;
    }
    let mut encoded = sig.encode();
    encoded[0] ^= 0xff;
    match Signature::<MlDsa65>::decode(&encoded) {
        None => true,
        Some(bad_sig) => sk.verifying_key().verify(message, &bad_sig).is_err(),
    }
}

fn prove_aead() -> bool {
    let mut key = [0u8; 32];
    let mut nonce = [0u8; 24];
    if !random(&mut key) || !random(&mut nonce) {
        key.zeroize();
        return false;
    }
    let Ok(cipher) = XChaCha20Poly1305::new_from_slice(&key) else {
        key.zeroize();
        return false;
    };
    key.zeroize();
    let plain = b"junebug seal";
    let Ok(sealed) = cipher.encrypt(
        XNonce::from_slice(&nonce),
        Payload { msg: plain, aad: b"" },
    ) else {
        return false;
    };
    let Ok(opened) = cipher.decrypt(
        XNonce::from_slice(&nonce),
        Payload {
            msg: &sealed,
            aad: b"",
        },
    ) else {
        return false;
    };
    if opened != plain {
        return false;
    }
    let mut bad = sealed.clone();
    if let Some(last) = bad.last_mut() {
        *last ^= 0xff;
    }
    cipher
        .decrypt(
            XNonce::from_slice(&nonce),
            Payload { msg: &bad, aad: b"" },
        )
        .is_err()
}

/// 0 when ML-DSA-65 and XChaCha20-Poly1305 both round-trip and reject a bad tag.
#[no_mangle]
pub extern "C" fn jb_crypto_prove() -> i32 {
    if !prove_dsa() {
        return 1;
    }
    if !prove_aead() {
        return 2;
    }
    0
}

#[cfg(test)]
mod tests {
    #[test]
    fn native_roundtrip() {
        assert_eq!(super::jb_crypto_prove(), 0);
    }
}
