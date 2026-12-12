use slh_dsa::signature::{Signer, Verifier};
use slh_dsa::{Shake256s, SigningKey};

fn mix(bytes: &[u8]) -> u64 {
    let mut x = 0u64;
    for (i, b) in bytes.iter().enumerate() {
        x ^= (*b as u64) << ((i % 8) * 8);
    }
    x
}

fn key() -> SigningKey<Shake256s> {
    SigningKey::<Shake256s>::slh_keygen_internal(&[1u8; 32], &[2u8; 32], &[3u8; 32])
}

fn roundtrip() -> bool {
    let sk = key();
    let sig = sk.try_sign(b"junebug").expect("sign");
    sk.as_ref().verify(b"junebug", &sig).is_ok()
}

fn emit(op: &str, n: usize, mean: f64, stdev: f64, checksum: u64) {
    println!(
        "{{\"bin\":\"slh-rustcrypto\",\"op\":\"{op}\",\"n\":{n},\"mean_ns\":{mean:.1},\"stdev_ns\":{stdev:.1},\"checksum\":{checksum}}}"
    );
}

fn time_it(n: usize, mut op: impl FnMut() -> u64) -> (f64, f64, u64) {
    for _ in 0..2 {
        std::hint::black_box(op());
    }
    let mut samples = Vec::with_capacity(n);
    let mut acc = 0u64;
    for _ in 0..n {
        let t = std::time::Instant::now();
        acc ^= op();
        samples.push(t.elapsed().as_nanos() as f64);
    }
    let nf = n as f64;
    let mean = samples.iter().sum::<f64>() / nf;
    let var = if n > 1 {
        samples.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / (nf - 1.0)
    } else {
        0.0
    };
    (mean, var.sqrt(), acc)
}

fn main() {
    let bench = std::env::args().any(|a| a == "bench");
    if !roundtrip() {
        eprintln!("roundtrip failed");
        std::process::exit(1);
    }
    if !bench {
        println!("check ok");
        return;
    }
    let n = 8;
    let mut fill = 1u8;
    let (mean, stdev, acc) = time_it(n, || {
        fill = fill.wrapping_add(1);
        let sk = SigningKey::<Shake256s>::slh_keygen_internal(&[fill; 32], &[2u8; 32], &[3u8; 32]);
        mix(sk.to_bytes().as_slice())
    });
    emit("keygen", n, mean, stdev, acc);

    let sk = key();
    let (mean, stdev, acc) = time_it(n, || {
        let sig = sk.try_sign(b"junebug").expect("sign");
        mix(sig.to_bytes().as_slice())
    });
    emit("sign", n, mean, stdev, acc);

    let sig = sk.try_sign(b"junebug").expect("sign");
    let vk = sk.as_ref().clone();
    let (mean, stdev, acc) = time_it(n, || u64::from(vk.verify(b"junebug", &sig).is_ok()));
    emit("verify", n, mean, stdev, acc);
}
