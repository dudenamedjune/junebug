//! Negative tests for every `extern "C"` entry point.
//!
//! Each case is a malformed pointer, length, kind, or overlapping output.
//! The output buffer is filled with `0xA5` first. A rejection leaves that
//! pattern and the caller's length word unchanged, and does not panic.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;

use super::{
    jb_crypto_decapsulate, jb_crypto_derive, jb_crypto_encapsulate, jb_crypto_hash,
    jb_crypto_kem_keygen, jb_crypto_open, jb_crypto_prove, jb_crypto_random, jb_crypto_seal,
    jb_crypto_sha3, jb_crypto_shake, jb_crypto_sign, jb_crypto_signer_keygen, jb_crypto_verify,
    jb_crypto_wipe, jb_fill_random, jb_secret_eq, STATUS_BAD_KIND, STATUS_BAD_LENGTH,
    STATUS_INTERNAL, STATUS_NULL, STATUS_OK,
};
use crate::aead::{AEAD_KEY_LEN, AEAD_OVERHEAD};
use crate::hash::{hash, sha3, DIGEST_LEN};
use crate::kinds::{KemKind, SignerKind};

fn paint(len: usize) -> Vec<u8> {
    vec![0xA5; len]
}

fn still(buf: &[u8]) {
    assert!(
        buf.iter().all(|b| *b == 0xA5),
        "output was written on an error"
    );
}

#[test]
fn guard_turns_a_panic_into_status_internal() {
    let status = super::guard(|| panic!("ffi boundary"));
    assert_eq!(status, STATUS_INTERNAL);
}

#[test]
fn random_and_wipe_reject_null_without_unwinding() {
    let fill = catch_unwind(|| jb_fill_random(ptr::null_mut(), 16));
    assert_eq!(fill.unwrap(), STATUS_NULL);
    let empty = catch_unwind(|| jb_fill_random(ptr::null_mut(), 0));
    assert_eq!(empty.unwrap(), STATUS_OK);
    let random = catch_unwind(|| jb_crypto_random(ptr::null_mut(), 8));
    assert_eq!(random.unwrap(), STATUS_NULL);

    let wiped = catch_unwind(|| {
        jb_crypto_wipe(ptr::null_mut(), 32);
        let mut buf = paint(8);
        jb_crypto_wipe(buf.as_mut_ptr(), 0);
        still(&buf);
        jb_crypto_wipe(buf.as_mut_ptr(), buf.len());
        assert!(buf.iter().all(|b| *b == 0));
    });
    assert!(wiped.is_ok());
}

#[test]
fn secret_eq_null_and_empty() {
    assert_eq!(jb_secret_eq(ptr::null(), 0, ptr::null(), 0), 1);
    assert_eq!(jb_secret_eq(ptr::null(), 4, b"abcd".as_ptr(), 4), 0);
    assert_eq!(jb_secret_eq(b"ab".as_ptr(), 2, b"abc".as_ptr(), 3), 0);
    assert_eq!(jb_secret_eq(b"ab".as_ptr(), 2, b"ab".as_ptr(), 2), 1);
}

#[test]
fn seal_and_open_reject_bad_lengths_and_overlap_in_place() {
    let key = [7u8; AEAD_KEY_LEN];
    let plain = b"junebug-seal";
    let mut out = paint(4);
    let mut out_len = 11usize;
    let short_key = [1u8; 16];
    let rc = jb_crypto_seal(
        short_key.as_ptr(),
        short_key.len(),
        plain.as_ptr(),
        plain.len(),
        out.as_mut_ptr(),
        out.len(),
        &mut out_len,
    );
    assert_eq!(rc, STATUS_BAD_LENGTH);
    still(&out);
    assert_eq!(out_len, 11);

    let rc = jb_crypto_seal(
        ptr::null(),
        AEAD_KEY_LEN,
        plain.as_ptr(),
        plain.len(),
        out.as_mut_ptr(),
        out.len(),
        &mut out_len,
    );
    assert_eq!(rc, STATUS_NULL);

    let mut tiny = paint(8);
    let mut tiny_len = 3usize;
    let rc = jb_crypto_seal(
        key.as_ptr(),
        key.len(),
        plain.as_ptr(),
        plain.len(),
        tiny.as_mut_ptr(),
        tiny.len(),
        &mut tiny_len,
    );
    assert_eq!(rc, STATUS_BAD_LENGTH);
    still(&tiny);
    assert_eq!(tiny_len, 3);

    let mut shared = vec![0u8; plain.len() + AEAD_OVERHEAD];
    shared[..plain.len()].copy_from_slice(plain);
    let mut sealed_len = 0usize;
    let rc = jb_crypto_seal(
        key.as_ptr(),
        key.len(),
        shared.as_ptr(),
        plain.len(),
        shared.as_mut_ptr(),
        shared.len(),
        &mut sealed_len,
    );
    assert_eq!(rc, STATUS_OK);
    assert_eq!(sealed_len, plain.len() + AEAD_OVERHEAD);

    let mut opened = paint(plain.len());
    let mut opened_len = 0usize;
    let rc = jb_crypto_open(
        key.as_ptr(),
        key.len(),
        shared.as_ptr(),
        sealed_len,
        opened.as_mut_ptr(),
        opened.len(),
        &mut opened_len,
    );
    assert_eq!(rc, STATUS_OK);
    assert_eq!(&opened[..opened_len], plain);

    let mut short = paint(4);
    let mut short_len = 2usize;
    let rc = jb_crypto_open(
        key.as_ptr(),
        key.len(),
        shared.as_ptr(),
        10,
        short.as_mut_ptr(),
        short.len(),
        &mut short_len,
    );
    assert_eq!(rc, STATUS_BAD_LENGTH);
    still(&short);
    assert_eq!(short_len, 2);

    let mut tag = shared.clone();
    tag[sealed_len - 1] ^= 0x01;
    let mut sink = paint(plain.len());
    let mut sink_len = 5usize;
    let rc = jb_crypto_open(
        key.as_ptr(),
        key.len(),
        tag.as_ptr(),
        sealed_len,
        sink.as_mut_ptr(),
        sink.len(),
        &mut sink_len,
    );
    assert_eq!(rc, super::STATUS_REJECTED);
    still(&sink);
    assert_eq!(sink_len, 5);
}

#[test]
fn kem_entry_points_reject_kind_null_length_and_overlap() {
    let rc = jb_crypto_kem_keygen(
        9,
        ptr::null_mut(),
        0,
        ptr::null_mut(),
        ptr::null_mut(),
        0,
        ptr::null_mut(),
    );
    assert_eq!(rc, STATUS_BAD_KIND);

    let mut ek_len = 1usize;
    let mut dk_len = 2usize;
    let mut ek = paint(8);
    let rc = jb_crypto_kem_keygen(
        0,
        ek.as_mut_ptr(),
        ek.len(),
        &mut ek_len,
        ptr::null_mut(),
        0,
        &mut dk_len,
    );
    assert_eq!(rc, STATUS_NULL);
    still(&ek);
    assert_eq!(ek_len, 1);

    let ek_n = KemKind::MlKem768.encapsulation_len();
    let dk_n = KemKind::MlKem768.decapsulation_len();
    let mut shared = paint(ek_n + dk_n);
    let mut ek_len = 3usize;
    let mut dk_len = 4usize;
    let rc = jb_crypto_kem_keygen(
        0,
        shared.as_mut_ptr(),
        shared.len(),
        &mut ek_len,
        shared.as_mut_ptr(),
        shared.len(),
        &mut dk_len,
    );
    assert_eq!(rc, STATUS_BAD_LENGTH);
    still(&shared);
    assert_eq!(ek_len, 3);
    assert_eq!(dk_len, 4);

    let mut ct = paint(4);
    let mut ss = paint(4);
    let mut ct_len = 6usize;
    let mut ss_len = 7usize;
    let rc = jb_crypto_encapsulate(
        1,
        ptr::null(),
        KemKind::MlKem1024.encapsulation_len(),
        ct.as_mut_ptr(),
        ct.len(),
        &mut ct_len,
        ss.as_mut_ptr(),
        ss.len(),
        &mut ss_len,
    );
    assert_eq!(rc, STATUS_NULL);
    still(&ct);
    still(&ss);

    let ek = paint(16);
    let rc = jb_crypto_encapsulate(
        0,
        ek.as_ptr(),
        ek.len(),
        ct.as_mut_ptr(),
        ct.len(),
        &mut ct_len,
        ss.as_mut_ptr(),
        ss.len(),
        &mut ss_len,
    );
    assert_eq!(rc, STATUS_BAD_LENGTH);
    still(&ct);

    let mut ss_out = paint(4);
    let mut ss_len = 8usize;
    let dk = paint(8);
    let boxed = paint(8);
    let rc = jb_crypto_decapsulate(
        0,
        dk.as_ptr(),
        dk.len(),
        boxed.as_ptr(),
        boxed.len(),
        ss_out.as_mut_ptr(),
        ss_out.len(),
        &mut ss_len,
    );
    assert_eq!(rc, STATUS_BAD_LENGTH);
    still(&ss_out);
    assert_eq!(ss_len, 8);

    let rc = jb_crypto_decapsulate(
        7,
        dk.as_ptr(),
        dk.len(),
        boxed.as_ptr(),
        boxed.len(),
        ss_out.as_mut_ptr(),
        ss_out.len(),
        &mut ss_len,
    );
    assert_eq!(rc, STATUS_BAD_KIND);
}

#[test]
fn signer_entry_points_reject_before_keygen_or_sign() {
    for kind in [0u32, 1, 2] {
        let mut vk = paint(4);
        let mut sk = paint(4);
        let mut vk_len = 1usize;
        let mut sk_len = 2usize;
        let rc = jb_crypto_signer_keygen(
            kind,
            vk.as_mut_ptr(),
            vk.len(),
            &mut vk_len,
            sk.as_mut_ptr(),
            sk.len(),
            &mut sk_len,
        );
        assert_eq!(rc, STATUS_BAD_LENGTH);
        still(&vk);
        still(&sk);
        assert_eq!(vk_len, 1);
        assert_eq!(sk_len, 2);
    }

    let mut vk_len = 0usize;
    let mut sk_len = 0usize;
    let rc = jb_crypto_signer_keygen(
        9,
        ptr::null_mut(),
        0,
        &mut vk_len,
        ptr::null_mut(),
        0,
        &mut sk_len,
    );
    assert_eq!(rc, STATUS_BAD_KIND);

    let slh = SignerKind::SlhDsaShake256s;
    let sk = paint(slh.signing_len());
    let mut sig = paint(8);
    let mut sig_len = 9usize;
    let rc = jb_crypto_sign(
        2,
        sk.as_ptr(),
        sk.len(),
        b"m".as_ptr(),
        1,
        sig.as_mut_ptr(),
        sig.len(),
        &mut sig_len,
    );
    assert_eq!(rc, STATUS_BAD_LENGTH);
    still(&sig);
    assert_eq!(sig_len, 9);

    let rc = jb_crypto_sign(
        2,
        ptr::null(),
        slh.signing_len(),
        b"m".as_ptr(),
        1,
        sig.as_mut_ptr(),
        sig.len(),
        &mut sig_len,
    );
    assert_eq!(rc, STATUS_NULL);

    for (kind, signer) in [(0u32, SignerKind::MlDsa65), (1u32, SignerKind::MlDsa87)] {
        let bad = vec![0xffu8; signer.signing_len()];
        let mut sig = paint(signer.signature_len());
        let mut sig_len = 13usize;
        let rc = catch_unwind(AssertUnwindSafe(|| {
            jb_crypto_sign(
                kind,
                bad.as_ptr(),
                bad.len(),
                b"m".as_ptr(),
                1,
                sig.as_mut_ptr(),
                sig.len(),
                &mut sig_len,
            )
        }));
        let rc = rc.expect("sign must not unwind");
        assert_eq!(rc, STATUS_INTERNAL);
        still(&sig);
        assert_eq!(sig_len, 13);
    }

    assert_eq!(
        jb_crypto_verify(9, b"a".as_ptr(), 1, b"a".as_ptr(), 1, b"a".as_ptr(), 1),
        0
    );
    assert_eq!(
        jb_crypto_verify(0, ptr::null(), 1952, b"a".as_ptr(), 1, b"a".as_ptr(), 1),
        -1
    );
    assert_eq!(
        jb_crypto_verify(0, b"a".as_ptr(), 1, b"a".as_ptr(), 1, b"a".as_ptr(), 1),
        0
    );
}

#[test]
fn hash_shake_and_derive_reject_bad_outputs() {
    let mut out = paint(8);
    let mut out_len = 4usize;
    let rc = jb_crypto_hash(
        b"abc".as_ptr(),
        3,
        out.as_mut_ptr(),
        out.len(),
        &mut out_len,
    );
    assert_eq!(rc, STATUS_BAD_LENGTH);
    still(&out);
    assert_eq!(out_len, 4);

    let rc = jb_crypto_hash(ptr::null(), 3, out.as_mut_ptr(), out.len(), &mut out_len);
    assert_eq!(rc, STATUS_NULL);

    let mut dig = [0u8; DIGEST_LEN];
    let mut dig_len = 0usize;
    let rc = jb_crypto_hash(ptr::null(), 0, dig.as_mut_ptr(), dig.len(), &mut dig_len);
    assert_eq!(rc, STATUS_OK);
    assert_eq!(dig.as_slice(), hash(b"").as_slice());

    let msg = *b"abc";
    let mut aliased = [0u8; DIGEST_LEN];
    aliased[..msg.len()].copy_from_slice(&msg);
    let mut aliased_len = 0usize;
    let rc = jb_crypto_hash(
        aliased.as_ptr(),
        msg.len(),
        aliased.as_mut_ptr(),
        aliased.len(),
        &mut aliased_len,
    );
    assert_eq!(rc, STATUS_OK);
    assert_eq!(aliased.as_slice(), hash(b"abc").as_slice());

    let mut sha = paint(8);
    let mut sha_len = 1usize;
    let rc = jb_crypto_sha3(
        b"abc".as_ptr(),
        3,
        sha.as_mut_ptr(),
        sha.len(),
        &mut sha_len,
    );
    assert_eq!(rc, STATUS_BAD_LENGTH);
    still(&sha);

    let mut sha_ok = [0u8; DIGEST_LEN];
    let mut sha_ok_len = 0usize;
    let rc = jb_crypto_sha3(
        b"abc".as_ptr(),
        3,
        sha_ok.as_mut_ptr(),
        sha_ok.len(),
        &mut sha_ok_len,
    );
    assert_eq!(rc, STATUS_OK);
    assert_eq!(sha_ok.as_slice(), sha3(b"abc").as_slice());

    let mut n = usize::MAX;
    let mut one = [0xA5u8; 1];
    let rc = jb_crypto_shake(b"a".as_ptr(), 1, one.as_mut_ptr(), usize::MAX, &mut n);
    assert_eq!(rc, STATUS_BAD_LENGTH);
    assert_eq!(one[0], 0xA5);
    assert_eq!(n, usize::MAX);

    let mut zero = 0usize;
    let rc = jb_crypto_shake(ptr::null(), 0, ptr::null_mut(), 0, &mut zero);
    assert_eq!(rc, STATUS_OK);
    assert_eq!(zero, 0);

    let secret = [9u8; 32];
    let mut asked = usize::MAX;
    let rc = jb_crypto_derive(
        secret.as_ptr(),
        secret.len(),
        ptr::null(),
        0,
        ptr::null(),
        0,
        one.as_mut_ptr(),
        usize::MAX,
        &mut asked,
    );
    assert_eq!(rc, STATUS_BAD_LENGTH);
    assert_eq!(asked, usize::MAX);

    let rc = jb_crypto_derive(
        ptr::null(),
        32,
        ptr::null(),
        0,
        ptr::null(),
        0,
        one.as_mut_ptr(),
        one.len(),
        &mut asked,
    );
    assert_eq!(rc, STATUS_NULL);
}

#[test]
fn prove_does_not_unwind() {
    let rc = catch_unwind(|| jb_crypto_prove());
    assert_eq!(rc.expect("prove unwound"), STATUS_OK);
}
