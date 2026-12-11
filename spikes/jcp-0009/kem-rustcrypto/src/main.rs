use ml_kem::ml_kem_768::DecapsulationKey;
use ml_kem::{B32, Decapsulate, KeyExport, Seed};

fn mix(bytes: &[u8]) -> u64 {
    let mut x = 0u64;
    for (i, b) in bytes.iter().enumerate() {
        x ^= (*b as u64) << ((i % 8) * 8);
    }
    x
}

fn seed(fill: u8) -> Seed {
    [fill; 64].into()
}

fn roundtrip() -> bool {
    let dk = DecapsulationKey::from_seed(seed(7));
    let m: B32 = [9u8; 32].into();
    let (ct, ss1) = dk.encapsulation_key().encapsulate_deterministic(&m);
    let ss2 = dk.decapsulate(&ct);
    ss1.as_slice() == ss2.as_slice()
}

fn emit(op: &str, n: usize, mean: f64, stdev: f64, checksum: u64) {
    println!(
        "{{\"bin\":\"kem-rustcrypto\",\"op\":\"{op}\",\"n\":{n},\"mean_ns\":{mean:.1},\"stdev_ns\":{stdev:.1},\"checksum\":{checksum}}}"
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
        println!("check ok");
        return;
    }
    let n = 400;
    let mut fill = 7u8;
    let (mean, stdev, acc) = time_it(n, || {
        fill = fill.wrapping_add(1);
        let dk = DecapsulationKey::from_seed(seed(fill));
        mix(dk.encapsulation_key().to_bytes().as_slice())
    });
    emit("keygen", n, mean, stdev, acc);

    let dk = DecapsulationKey::from_seed(seed(7));
    let (mean, stdev, acc) = time_it(n, || {
        fill = fill.wrapping_add(1);
        let m: B32 = [fill; 32].into();
        let (ct, ss) = dk.encapsulation_key().encapsulate_deterministic(&m);
        mix(ct.as_ref()) ^ mix(ss.as_slice())
    });
    emit("encaps", n, mean, stdev, acc);

    let m: B32 = [9u8; 32].into();
    let (ct, _) = dk.encapsulation_key().encapsulate_deterministic(&m);
    let (mean, stdev, acc) = time_it(n, || {
        let ss = dk.decapsulate(&ct);
        mix(ss.as_slice())
    });
    emit("decaps", n, mean, stdev, acc);
}
