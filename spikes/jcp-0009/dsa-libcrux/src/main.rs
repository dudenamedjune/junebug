use libcrux_ml_dsa::ml_dsa_65;

fn mix(bytes: &[u8]) -> u64 {
    let mut x = 0u64;
    for (i, b) in bytes.iter().enumerate() {
        x ^= (*b as u64) << ((i % 8) * 8);
    }
    x
}

fn roundtrip() -> bool {
    let kp = ml_dsa_65::generate_key_pair([5u8; 32]);
    let sig = ml_dsa_65::sign(&kp.signing_key, b"junebug", b"", [6u8; 32]).expect("sign");
    ml_dsa_65::verify(&kp.verification_key, b"junebug", b"", &sig).is_ok()
}

fn emit(op: &str, n: usize, mean: f64, stdev: f64, checksum: u64) {
    println!(
        "{{\"bin\":\"dsa-libcrux\",\"op\":\"{op}\",\"n\":{n},\"mean_ns\":{mean:.1},\"stdev_ns\":{stdev:.1},\"checksum\":{checksum}}}"
    );
}

fn time_it(n: usize, mut op: impl FnMut() -> u64) -> (f64, f64, u64) {
    for _ in 0..(n / 10).max(1) {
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
    let var = samples.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / (nf - 1.0);
    (mean, var.sqrt(), acc)
}

fn main() {
    let bench = std::env::args().any(|a| a == "bench");
    if !roundtrip() {
        eprintln!("roundtrip failed");
        std::process::exit(1);
    }
    if !bench {
        println!("check ok simd {}", cfg!(feature = "simd"));
        return;
    }
    let n = 200;
    let mut fill = 5u8;
    let (mean, stdev, acc) = time_it(n, || {
        fill = fill.wrapping_add(1);
        let mut seed = [5u8; 32];
        seed[0] = fill;
        let kp = ml_dsa_65::generate_key_pair(seed);
        mix(kp.verification_key.as_slice())
    });
    emit("keygen", n, mean, stdev, acc);

    let kp = ml_dsa_65::generate_key_pair([5u8; 32]);
    let (mean, stdev, acc) = time_it(n, || {
        fill = fill.wrapping_add(1);
        let sig = ml_dsa_65::sign(&kp.signing_key, b"junebug", b"", [fill; 32]).expect("sign");
        mix(sig.as_slice())
    });
    emit("sign", n, mean, stdev, acc);

    let sig = ml_dsa_65::sign(&kp.signing_key, b"junebug", b"", [6u8; 32]).expect("sign");
    let (mean, stdev, acc) = time_it(n, || {
        let ok = ml_dsa_65::verify(&kp.verification_key, b"junebug", b"", &sig).is_ok();
        u64::from(ok)
    });
    emit("verify", n, mean, stdev, acc);
}
