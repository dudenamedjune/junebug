//! Official known-answer tests.
//!
//! Vectors live in `tests/vectors/` as `key hex` lines. The comment on each
//! file names the source. Production helpers (`hash`, `sha3`, `seal_with`,
//! `kem_from_seed`, `encapsulate_with_message`, `decapsulate`,
//! `sign_with_rnd`, `sign_slh`, `slh_keygen_from_seed`) are the code under
//! test, so a passing vector is a passing call into the exported path.

use crate::aead::{open_with, seal_with};
use crate::hash::{hash, sha3, DIGEST_LEN};
use crate::kem::{decapsulate, encapsulate_with_message, kem_from_seed, EncapsulationKey};
use crate::kinds::{KemKind, SignerKind};
use crate::secret::{DecapsulationKey, SecretBytes, SigningKey};
use crate::sign::{
    sign_slh, sign_with_rnd, slh_keygen_from_seed, verify_with_context, verifying_key_of,
    VerifyingKey,
};

fn unhex(text: &str) -> Vec<u8> {
    let compact: String = text.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    assert!(compact.len().is_multiple_of(2), "odd hex length");
    (0..compact.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&compact[i..i + 2], 16).expect("hex"))
        .collect()
}

fn fields(text: &str) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut map = std::collections::BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line.split_once(' ').expect("field");
        map.insert(key.to_string(), unhex(value));
    }
    map
}

fn arr<const N: usize>(bytes: &[u8]) -> [u8; N] {
    bytes.try_into().expect("length")
}

fn flip(bytes: &[u8]) -> Vec<u8> {
    let mut bad = bytes.to_vec();
    bad[0] ^= 0xff;
    bad
}

fn blake3_message(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}

fn expect_blake3(len: usize, keyed: bool, first32: &str) {
    let msg = blake3_message(len);
    let digest = if keyed {
        let key = b"whats the Elvish word for friend";
        blake3::Hasher::new_keyed(key)
            .update(&msg)
            .finalize()
            .as_bytes()[..DIGEST_LEN]
            .to_vec()
    } else {
        hash(&msg)
    };
    assert_eq!(digest, unhex(first32), "blake3 len={len} keyed={keyed}");
}

#[test]
fn blake3_official_vectors() {
    expect_blake3(
        0,
        false,
        "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262",
    );
    expect_blake3(
        1,
        false,
        "2d3adedff11b61f14c886e35afa036736dcd87a74d27b5c1510225d0f592e213",
    );
    expect_blake3(
        1025,
        false,
        "d00278ae47eb27b34faecf67b4fe263f82d5412916c1ffd97c8cb7fb814b8444",
    );
    expect_blake3(
        2048,
        false,
        "e776b6028c7cd22a4d0ba182a8bf62205d2ef576467e838ed6f2529b85fba24a",
    );
    expect_blake3(
        0,
        true,
        "92b2b75604ed3c761f9d6f62392c8a9227ad0ea3f09573e783f1498a4ed60d26",
    );
    expect_blake3(
        1,
        true,
        "6d7878dfff2f485635d39013278ae14f1454b8c0a3a2d34bc1ab38228a80c95b",
    );
    expect_blake3(
        1025,
        true,
        "357dc55de0c7e382c900fd6e320acc04146be01db6a8ce7210b7189bd664ea69",
    );
    expect_blake3(
        2048,
        true,
        "879cf1fa2ea0e79126cb1063617a05b6ad9d0b696d0d757cf053439f60a99dd1",
    );
}

#[test]
fn sha3_256_fips_202_vectors() {
    assert_eq!(
        sha3(b""),
        unhex("a7ffc6f8bf1ed76651c14756a061d662f580ff4de43b49fa82d80a4b80f8434a")
    );
    assert_eq!(
        sha3(b"abc"),
        unhex("3a985da74fe225b2045c172d6bd390bd855f086e3e9d525b46bfe24511431532")
    );
    let long = fields(include_str!("../tests/vectors/sha3_256_len2040.txt"));
    assert_eq!(sha3(&long["msg"]), long["md"]);
}

#[test]
fn xchacha20_poly1305_draft_vector_and_rejection() {
    let key = SecretBytes::from_bytes(unhex(
        "808182838485868788898a8b8c8d8e8f909192939495969798999a9b9c9d9e9f",
    ));
    let nonce: [u8; 24] = arr(&unhex("404142434445464748494a4b4c4d4e4f5051525354555657"));
    let aad = unhex("50515253c0c1c2c3c4c5c6c7");
    let plain = unhex(
        "4c616469657320616e642047656e746c656d656e206f662074686520636c6173\
         73206f66202739393a204966204920636f756c64206f6666657220796f75206f6e\
         6c79206f6e652074697020666f7220746865206675747572652c2073756e736372\
         65656e20776f756c642062652069742e",
    );
    let ct = unhex(
        "bd6d179d3e83d43b9576579493c0e939572a1700252bfaccbed2902c21396cbb\
         731c7f1b0b4aa6440bf3a82f4eda7e39ae64c6708c54c216cb96b72e1213b452\
         2f8c9ba40db5d945b11b69b982c1bb9e3f3fac2bc369488f76b2383565d3fff9\
         21f9664c97637da9768812f615c68b13b52e",
    );
    let tag = unhex("c0875924c1c7987947deafd8780acf49");
    let mut boxed = ct.clone();
    boxed.extend_from_slice(&tag);

    let sealed = seal_with(&key, &nonce, &aad, &plain).unwrap();
    assert_eq!(sealed, boxed);
    assert_eq!(open_with(&key, &nonce, &aad, &sealed).unwrap(), plain);

    let mut other_aad = aad.clone();
    other_aad[0] ^= 0x01;
    assert!(open_with(&key, &nonce, &other_aad, &sealed).is_err());

    let mut bad_tag = sealed.clone();
    let last = bad_tag.len() - 1;
    bad_tag[last] ^= 0x01;
    assert!(open_with(&key, &nonce, &aad, &bad_tag).is_err());

    let mut bad_ct = sealed.clone();
    bad_ct[0] ^= 0x01;
    assert!(open_with(&key, &nonce, &aad, &bad_ct).is_err());
}

fn kem_seed(d: &[u8], z: &[u8]) -> [u8; 64] {
    let mut seed = [0u8; 64];
    seed[..32].copy_from_slice(d);
    seed[32..].copy_from_slice(z);
    seed
}

fn kem_keygen_kat(kind: KemKind, file: &str) {
    let v = fields(file);
    let seed = kem_seed(&v["d"], &v["z"]);
    let (ek, dk) = kem_from_seed(kind, &seed);
    assert_eq!(ek.bytes(), v["ek"].as_slice());
    assert_eq!(dk.expose(), v["dk"].as_slice());
}

fn kem_encap_kat(kind: KemKind, file: &str) {
    let v = fields(file);
    let ek = EncapsulationKey::from_parts(kind, v["ek"].clone());
    let message: [u8; 32] = arr(&v["m"]);
    let (ct, ss) = encapsulate_with_message(&ek, &message).unwrap();
    assert_eq!(ct, v["c"]);
    assert!(ss.equals(&SecretBytes::from_bytes(v["k"].clone())));
}

fn kem_decap_kat(kind: KemKind, file: &str) {
    let v = fields(file);
    let dk = DecapsulationKey::new(kind, v["dk"].clone());
    let honest = decapsulate(&dk, &v["c"]).unwrap();
    assert!(honest.equals(&SecretBytes::from_bytes(v["k"].clone())));
    let bad = flip(&v["c"]);
    let rejected = decapsulate(&dk, &bad).unwrap();
    assert!(!rejected.equals(&honest));
}

#[test]
fn ml_kem_768_fips_203_vectors() {
    kem_keygen_kat(
        KemKind::MlKem768,
        include_str!("../tests/vectors/mlkem768_keygen.txt"),
    );
    kem_encap_kat(
        KemKind::MlKem768,
        include_str!("../tests/vectors/mlkem768_encap.txt"),
    );
    kem_decap_kat(
        KemKind::MlKem768,
        include_str!("../tests/vectors/mlkem768_decap.txt"),
    );
}

#[test]
fn ml_kem_1024_fips_203_vectors() {
    kem_keygen_kat(
        KemKind::MlKem1024,
        include_str!("../tests/vectors/mlkem1024_keygen.txt"),
    );
    kem_encap_kat(
        KemKind::MlKem1024,
        include_str!("../tests/vectors/mlkem1024_encap.txt"),
    );
    kem_decap_kat(
        KemKind::MlKem1024,
        include_str!("../tests/vectors/mlkem1024_decap.txt"),
    );
}

fn mldsa_kat(kind: SignerKind, file: &str) {
    let v = fields(file);
    let sk = SigningKey::new(kind, v["sk"].clone());
    let rnd = [0u8; 32];
    let sig = sign_with_rnd(&sk, &v["message"], &v["context"], &rnd).unwrap();
    assert_eq!(sig, v["signature"]);
    let vk = verifying_key_of(&sk).unwrap();
    assert!(verify_with_context(&vk, &v["message"], &v["context"], &sig));
    assert!(!verify_with_context(
        &vk,
        &v["message"],
        &v["context"],
        &flip(&sig)
    ));
    let mut msg = v["message"].clone();
    msg[0] ^= 0x01;
    assert!(!verify_with_context(&vk, &msg, &v["context"], &sig));
    let mut pk = vk.bytes().to_vec();
    pk[0] ^= 0x01;
    let bad = VerifyingKey::from_parts(kind, pk);
    assert!(!verify_with_context(
        &bad,
        &v["message"],
        &v["context"],
        &sig
    ));
    assert!(!verify_with_context(
        &vk,
        &v["message"],
        &v["context"],
        &sig[..sig.len() - 1]
    ));
}

#[test]
fn ml_dsa_65_fips_204_vector() {
    mldsa_kat(
        SignerKind::MlDsa65,
        include_str!("../tests/vectors/mldsa65_sign.txt"),
    );
}

#[test]
fn ml_dsa_87_fips_204_vector() {
    mldsa_kat(
        SignerKind::MlDsa87,
        include_str!("../tests/vectors/mldsa87_sign.txt"),
    );
}

#[test]
fn slh_dsa_shake_256s_fips_205_vectors() {
    let key = fields(include_str!("../tests/vectors/slh_shake256s_keygen.txt"));
    let (vk, sk) = slh_keygen_from_seed(&key["sk_seed"], &key["sk_prf"], &key["pk_seed"]);
    assert_eq!(vk.bytes(), key["pk"].as_slice());
    assert_eq!(sk.expose(), key["sk"].as_slice());

    let sign = fields(include_str!("../tests/vectors/slh_shake256s_sign.txt"));
    let sk = SigningKey::new(SignerKind::SlhDsaShake256s, sign["sk"].clone());
    let rnd: [u8; 32] = arr(&sign["additional_randomness"]);
    let sig = sign_slh(&sk, &sign["message"], &sign["context"], Some(&rnd)).unwrap();
    assert_eq!(sig, sign["signature"]);
    let vk = verifying_key_of(&sk).unwrap();
    assert!(verify_with_context(
        &vk,
        &sign["message"],
        &sign["context"],
        &sig
    ));
    assert!(!verify_with_context(
        &vk,
        &sign["message"],
        &sign["context"],
        &flip(&sig)
    ));
}
