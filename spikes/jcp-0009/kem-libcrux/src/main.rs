use libcrux_ml_kem::mlkem768;

fn mix(bytes: &[u8]) -> u64 {
    let mut x = 0u64;
    for (i, b) in bytes.iter().enumerate() {
        x ^= (*b as u64) << ((i % 8) * 8);
    }
    x
}

fn roundtrip() -> bool {
    let kp = mlkem768::generate_key_pair([7u8; 64]);
    let (ct, ss1) = mlkem768::encapsulate(kp.public_key(), [9u8; 32]);
    let ss2 = mlkem768::decapsulate(kp.private_key(), &ct);
    ss1 == ss2
}

fn emit(op: &str, n: usize, mean: f64, stdev: f64, checksum: u64) {
    println!(
        "{{\"bin\":\"kem-libcrux\",\"op\":\"{op}\",\"n\":{n},\"mean_ns\":{mean:.1},\"stdev_ns\":{stdev:.1},\"checksum\":{checksum}}}"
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
    let n = 400;
    let (mean, stdev, acc) = time_it(n, || {
        let mut seed = [7u8; 64];
        seed[0] = seed[0].wrapping_add(1);
        let kp = mlkem768::generate_key_pair(seed);
        mix(kp.pk())
    });
    emit("keygen", n, mean, stdev, acc);

    let kp = mlkem768::generate_key_pair([7u8; 64]);
    let (mean, stdev, acc) = time_it(n, || {
        let mut m = [9u8; 32];
        m[0] = m[0].wrapping_add(1);
        let (ct, ss) = mlkem768::encapsulate(kp.public_key(), m);
        mix(ct.as_slice()) ^ mix(&ss)
    });
    emit("encaps", n, mean, stdev, acc);

    let (ct, _) = mlkem768::encapsulate(kp.public_key(), [9u8; 32]);
    let (mean, stdev, acc) = time_it(n, || {
        let ss = mlkem768::decapsulate(kp.private_key(), &ct);
        mix(&ss)
    });
    emit("decaps", n, mean, stdev, acc);
}
