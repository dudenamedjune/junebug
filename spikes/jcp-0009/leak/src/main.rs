use std::hint::black_box;
use zeroize::Zeroize;

struct SecretBytes([u8; 32]);

impl Drop for SecretBytes {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

struct PlainSecret([u8; 32]);

impl Drop for PlainSecret {
    fn drop(&mut self) {
        for b in &mut self.0 {
            *b = 0;
        }
    }
}

#[no_mangle]
pub extern "C" fn jb_drop_secret() {
    let secret = SecretBytes([0x5a; 32]);
    black_box(secret.0[0]);
}

#[no_mangle]
pub extern "C" fn jb_drop_plain() {
    let secret = PlainSecret([0x5a; 32]);
    black_box(secret.0[0]);
}

#[no_mangle]
pub extern "C" fn jb_wipe_zeroize(buf: *mut u8, n: usize) {
    let bytes = unsafe { std::slice::from_raw_parts_mut(buf, n) };
    bytes.zeroize();
}

#[no_mangle]
pub extern "C" fn jb_wipe_plain(buf: *mut u8, n: usize) {
    let bytes = unsafe { std::slice::from_raw_parts_mut(buf, n) };
    for b in bytes {
        *b = 0;
    }
}

fn secret_acc(a: &[u8], b: &[u8]) -> u8 {
    let mut acc = 0u8;
    let mut i = 0;
    while i < a.len() {
        acc |= a[i] ^ b[i];
        i += 1;
    }
    acc
}

fn bad_eq(a: &[u8], b: &[u8]) -> bool {
    a == b
}

#[cfg(not(jb_no_valgrind))]
extern "C" {
    fn jb_make_undefined(p: *mut u8, n: usize);
    fn jb_make_defined(p: *mut u8, n: usize);
}

#[cfg(not(jb_no_valgrind))]
fn taint(p: *mut u8, n: usize) {
    unsafe { jb_make_undefined(p, n) }
}

#[cfg(not(jb_no_valgrind))]
fn untaint(p: *mut u8, n: usize) {
    unsafe { jb_make_defined(p, n) }
}

#[cfg(not(jb_no_valgrind))]
fn ct_eq() {
    let mut a = [1u8; 32];
    let mut b = [1u8; 32];
    b[31] ^= 1;
    taint(a.as_mut_ptr(), 32);
    taint(b.as_mut_ptr(), 32);
    let mut acc = secret_acc(&a, &b);
    untaint(&mut acc, 1);
    black_box(acc);
}

#[cfg(not(jb_no_valgrind))]
fn ct_bad() {
    let mut a = [1u8; 32];
    let mut b = [1u8; 32];
    b[0] ^= 1;
    taint(a.as_mut_ptr(), 32);
    taint(b.as_mut_ptr(), 32);
    let mut eq = u8::from(bad_eq(&a, &b));
    untaint(&mut eq, 1);
    black_box(eq);
}

#[cfg(not(jb_no_valgrind))]
fn ct_libcrux() {
    use libcrux_ml_kem::mlkem768;
    let kp = mlkem768::portable::generate_key_pair([7u8; 64]);
    let (ct, honest) = mlkem768::portable::encapsulate(kp.public_key(), [9u8; 32]);
    taint(kp.sk().as_ptr() as *mut u8, kp.sk().len());
    let mut out = mlkem768::portable::decapsulate(kp.private_key(), &ct);
    untaint(out.as_mut_ptr(), out.len());
    black_box(out);
    black_box(honest);
}

#[cfg(not(jb_no_valgrind))]
fn ct_rustcrypto() {
    use ml_kem::ml_kem_768::DecapsulationKey;
    use ml_kem::{B32, Decapsulate, Seed};
    let dk = DecapsulationKey::from_seed(Seed::from([7u8; 64]));
    let m: B32 = [9u8; 32].into();
    let (ct, _) = dk.encapsulation_key().encapsulate_deterministic(&m);
    let ptr = &dk as *const DecapsulationKey as *mut u8;
    taint(ptr, std::mem::size_of_val(&dk));
    let mut out = dk.decapsulate(&ct);
    untaint(out.as_mut_ptr(), out.len());
    black_box(out);
}

#[cfg(target_arch = "x86_64")]
fn cycles<T>(mut op: impl FnMut() -> T) -> u64 {
    unsafe {
        std::arch::x86_64::_mm_mfence();
        std::arch::x86_64::_mm_lfence();
        let t0 = std::arch::x86_64::_rdtsc();
        std::arch::x86_64::_mm_lfence();
        black_box(op());
        std::arch::x86_64::_mm_lfence();
        let t1 = std::arch::x86_64::_rdtsc();
        t1 - t0
    }
}

#[cfg(target_arch = "x86_64")]
fn welch(a: &[f64], b: &[f64]) -> (f64, f64, f64) {
    let na = a.len() as f64;
    let nb = b.len() as f64;
    let ma = a.iter().copied().sum::<f64>() / na;
    let mb = b.iter().copied().sum::<f64>() / nb;
    let va = a.iter().map(|x| (x - ma) * (x - ma)).sum::<f64>() / (na - 1.0);
    let vb = b.iter().map(|x| (x - mb) * (x - mb)).sum::<f64>() / (nb - 1.0);
    let t = (ma - mb) / (va / na + vb / nb).sqrt();
    (t, ma, mb)
}

#[cfg(target_arch = "x86_64")]
fn dudect() {
    let n = 4000usize;
    let mut a0 = [3u8; 32];
    let mut b0 = [3u8; 32];
    let mut a1 = [3u8; 32];
    let mut b1 = [3u8; 32];
    b1[0] ^= 0xff;
    let mut eq0 = Vec::with_capacity(n);
    let mut eq1 = Vec::with_capacity(n);
    let mut bad0 = Vec::with_capacity(n);
    let mut bad1 = Vec::with_capacity(n);
    for i in 0..n {
        if i % 2 == 0 {
            eq0.push(cycles(|| secret_acc(black_box(&a0), black_box(&b0))) as f64);
            bad0.push(cycles(|| bad_eq(black_box(&a0), black_box(&b0))) as f64);
        } else {
            eq1.push(cycles(|| secret_acc(black_box(&a1), black_box(&b1))) as f64);
            bad1.push(cycles(|| bad_eq(black_box(&a1), black_box(&b1))) as f64);
        }
    }
    let (t_eq, m0, m1) = welch(&eq0, &eq1);
    println!(
        "{{\"kind\":\"dudect\",\"op\":\"secret_acc\",\"n\":{n},\"t\":{t_eq:.3},\"mean0\":{m0:.1},\"mean1\":{m1:.1}}}"
    );
    let (t_bad, m0, m1) = welch(&bad0, &bad1);
    println!(
        "{{\"kind\":\"dudect\",\"op\":\"slice_eq\",\"n\":{n},\"t\":{t_bad:.3},\"mean0\":{m0:.1},\"mean1\":{m1:.1}}}"
    );

    use libcrux_ml_kem::mlkem768;
    let kp = mlkem768::portable::generate_key_pair([7u8; 64]);
    let (ct0, _) = mlkem768::portable::encapsulate(kp.public_key(), [9u8; 32]);
    let mut raw = *ct0.as_slice();
    raw[100] ^= 0xff;
    let ct1 = libcrux_ml_kem::MlKemCiphertext::<1088>::from(raw);
    let mut d0 = Vec::with_capacity(n);
    let mut d1 = Vec::with_capacity(n);
    for i in 0..n {
        if i % 2 == 0 {
            d0.push(cycles(|| mlkem768::portable::decapsulate(kp.private_key(), black_box(&ct0))) as f64);
        } else {
            d1.push(cycles(|| mlkem768::portable::decapsulate(kp.private_key(), black_box(&ct1))) as f64);
        }
    }
    let (t, m0, m1) = welch(&d0, &d1);
    println!(
        "{{\"kind\":\"dudect\",\"op\":\"libcrux-decaps\",\"n\":{n},\"t\":{t:.3},\"mean0\":{m0:.1},\"mean1\":{m1:.1}}}"
    );

    use ml_kem::ml_kem_768::DecapsulationKey;
    use ml_kem::{B32, Decapsulate, Seed};
    let dk = DecapsulationKey::from_seed(Seed::from([7u8; 64]));
    let m: B32 = [9u8; 32].into();
    let (rct0, _) = dk.encapsulation_key().encapsulate_deterministic(&m);
    let mut flipped = rct0.as_slice().to_vec();
    flipped[100] ^= 0xff;
    let rct1 = ml_kem::Ciphertext::<ml_kem::MlKem768>::try_from(flipped.as_slice()).expect("ct");
    let mut r0 = Vec::with_capacity(n);
    let mut r1 = Vec::with_capacity(n);
    for i in 0..n {
        if i % 2 == 0 {
            r0.push(cycles(|| dk.decapsulate(black_box(&rct0))) as f64);
        } else {
            r1.push(cycles(|| dk.decapsulate(black_box(&rct1))) as f64);
        }
    }
    let (t, m0, m1) = welch(&r0, &r1);
    println!(
        "{{\"kind\":\"dudect\",\"op\":\"rustcrypto-decaps\",\"n\":{n},\"t\":{t:.3},\"mean0\":{m0:.1},\"mean1\":{m1:.1}}}"
    );
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "check".to_string());
    match mode.as_str() {
        "check" => {
            let mut buf = [0x5au8; 32];
            buf.zeroize();
            if buf != [0u8; 32] {
                std::process::exit(1);
            }
            jb_drop_secret();
            jb_drop_plain();
            println!("check ok");
        }
        #[cfg(not(jb_no_valgrind))]
        "ct-eq" => ct_eq(),
        #[cfg(not(jb_no_valgrind))]
        "ct-bad" => ct_bad(),
        #[cfg(not(jb_no_valgrind))]
        "ct-libcrux" => ct_libcrux(),
        #[cfg(not(jb_no_valgrind))]
        "ct-rustcrypto" => ct_rustcrypto(),
        #[cfg(target_arch = "x86_64")]
        "dudect" => dudect(),
        other => {
            eprintln!("unknown mode {other}");
            std::process::exit(2);
        }
    }
}
