use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use ml_dsa::signature::Signer;
use ml_dsa::{MlDsa65, SigningKey as DsaKey};
use ml_kem::ml_kem_768::DecapsulationKey;
use ml_kem::{B32, Decapsulate, Seed};
use slh_dsa::signature::Signer as SlhSigner;
use slh_dsa::{Shake256s, SigningKey as SlhKey};

fn main() {
    let dk = DecapsulationKey::from_seed(Seed::from([3u8; 64]));
    let m: B32 = [4u8; 32].into();
    let (ct, ss) = dk.encapsulation_key().encapsulate_deterministic(&m);
    let ss2 = dk.decapsulate(&ct);
    let sk = DsaKey::<MlDsa65>::from_seed(&([5u8; 32].into()));
    let sig = sk.try_sign(b"junebug").unwrap();
    let root = SlhKey::<Shake256s>::slh_keygen_internal(&[7u8; 32], &[8u8; 32], &[9u8; 32]);
    let ssig = SlhSigner::try_sign(&root, b"junebug").unwrap();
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
        ss.as_slice()[0] ^ ss2.as_slice()[0] ^ sig.encode().as_slice()[0] ^ ssig.to_bytes()[0] ^ xct[0] ^ act[0]
    );
}
