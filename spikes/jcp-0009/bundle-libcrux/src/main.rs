use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use slh_dsa::signature::Signer;
use slh_dsa::{Shake256s, SigningKey};

fn main() {
    let kp = libcrux_ml_kem::mlkem768::generate_key_pair([3u8; 64]);
    let (ct, ss) = libcrux_ml_kem::mlkem768::encapsulate(kp.public_key(), [4u8; 32]);
    let ss2 = libcrux_ml_kem::mlkem768::decapsulate(kp.private_key(), &ct);
    let dsa = libcrux_ml_dsa::ml_dsa_65::generate_key_pair([5u8; 32]);
    let sig = libcrux_ml_dsa::ml_dsa_65::sign(&dsa.signing_key, b"junebug", b"", [6u8; 32]).unwrap();
    let sk = SigningKey::<Shake256s>::slh_keygen_internal(&[7u8; 32], &[8u8; 32], &[9u8; 32]);
    let ssig = sk.try_sign(b"junebug").unwrap();
    let xct = XChaCha20Poly1305::new_from_slice(&[1u8; 32])
        .unwrap()
        .encrypt(XNonce::from_slice(&[2u8; 24]), &b"hello"[..])
        .unwrap();
    let act = Aes256Gcm::new_from_slice(&[1u8; 32])
        .unwrap()
        .encrypt(Nonce::from_slice(&[2u8; 12]), &b"hello"[..])
        .unwrap();
    println!(
        "{}",
        ss[0] ^ ss2[0] ^ sig.as_slice()[0] ^ ssig.to_bytes()[0] ^ xct[0] ^ act[0]
    );
}
