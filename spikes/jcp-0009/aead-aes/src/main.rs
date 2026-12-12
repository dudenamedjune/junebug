use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};

fn cipher() -> Aes256Gcm {
    Aes256Gcm::new_from_slice(&[7u8; 32]).expect("key")
}

fn seal(nonce: &[u8; 12], pt: &[u8]) -> Vec<u8> {
    cipher()
        .encrypt(Nonce::from_slice(nonce), Payload { msg: pt, aad: b"" })
        .expect("seal")
}

fn open(nonce: &[u8; 12], ct: &[u8]) -> Vec<u8> {
    cipher()
        .decrypt(Nonce::from_slice(nonce), Payload { msg: ct, aad: b"" })
        .expect("open")
}

fn mix(bytes: &[u8]) -> u64 {
    let mut x = 0u64;
    for (i, b) in bytes.iter().enumerate() {
        x ^= (*b as u64) << ((i % 8) * 8);
    }
    x
}

fn misuse_breaks() -> bool {
    let nonce = [1u8; 12];
    let a = seal(&nonce, b"aaaaaaaaaaaaaaaa");
    let b = seal(&nonce, b"bbbbbbbbbbbbbbbb");
    let mut xor_ct = 0u8;
    for i in 0..16 {
        xor_ct |= a[i] ^ b[i] ^ b"aaaaaaaaaaaaaaaa"[i] ^ b"bbbbbbbbbbbbbbbb"[i];
    }
    xor_ct == 0
}

fn emit(op: &str, n: usize, mean: f64, stdev: f64, checksum: u64) {
    println!(
        "{{\"bin\":\"aead-aes\",\"op\":\"{op}\",\"n\":{n},\"mean_ns\":{mean:.1},\"stdev_ns\":{stdev:.1},\"checksum\":{checksum}}}"
    );
}

fn time_it(n: usize, inner: usize, mut op: impl FnMut() -> u64) -> (f64, f64, u64) {
    for _ in 0..20 {
        std::hint::black_box(op());
    }
    let mut samples = Vec::with_capacity(n);
    let mut acc = 0u64;
    for _ in 0..n {
        let t = std::time::Instant::now();
        for _ in 0..inner {
            acc ^= op();
        }
        samples.push(t.elapsed().as_nanos() as f64 / inner as f64);
    }
    let nf = n as f64;
    let mean = samples.iter().sum::<f64>() / nf;
    let var = samples.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / (nf - 1.0);
    (mean, var.sqrt(), acc)
}

fn main() {
    let nonce = [1u8; 12];
    let ct = seal(&nonce, b"hello, world");
    let pt = open(&nonce, &ct);
    if pt != b"hello, world" || !misuse_breaks() {
        eprintln!("check failed");
        std::process::exit(1);
    }
    println!(
        "{{\"kind\":\"misuse\",\"cipher\":\"aes-256-gcm\",\"nonce_bytes\":12,\"tag_bytes\":16,\"reuse_breaks_confidentiality\":true}}"
    );
    if !std::env::args().any(|a| a == "bench") {
        println!("check ok");
        return;
    }
    let n = 200;
    let inner = 64;
    let pt16 = [9u8; 16];
    let pt1k = [9u8; 1024];
    let (mean, stdev, acc) = time_it(n, inner, || mix(&seal(&nonce, &pt16)));
    emit("seal-16", n * inner, mean, stdev, acc);
    let (mean, stdev, acc) = time_it(n, inner, || mix(&seal(&nonce, &pt1k)));
    emit("seal-1024", n * inner, mean, stdev, acc);
    let ct16 = seal(&nonce, &pt16);
    let ct1k = seal(&nonce, &pt1k);
    let (mean, stdev, acc) = time_it(n, inner, || mix(&open(&nonce, &ct16)));
    emit("open-16", n * inner, mean, stdev, acc);
    let (mean, stdev, acc) = time_it(n, inner, || mix(&open(&nonce, &ct1k)));
    emit("open-1024", n * inner, mean, stdev, acc);
}
