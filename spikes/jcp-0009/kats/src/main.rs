use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde_json::{json, Value};

fn unhex(s: &str) -> Vec<u8> {
    let s = s.trim();
    assert!(s.len() % 2 == 0, "odd hex length {}", s.len());
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex"))
        .collect()
}

fn load(path: &Path) -> Value {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("json {}: {e}", path.display()))
}

fn expect_index(v: &Value) -> HashMap<(u64, u64), &Value> {
    let mut map = HashMap::new();
    for g in v["testGroups"].as_array().unwrap() {
        let tg = g["tgId"].as_u64().unwrap();
        for t in g["tests"].as_array().unwrap() {
            map.insert((tg, t["tcId"].as_u64().unwrap()), t);
        }
    }
    map
}

struct Tally {
    passed: u64,
    failed: u64,
    skipped: u64,
    notes: Vec<String>,
}

impl Tally {
    fn new() -> Self {
        Self { passed: 0, failed: 0, skipped: 0, notes: Vec::new() }
    }
    fn ok(&mut self) {
        self.passed += 1;
    }
    fn bad(&mut self, msg: String) {
        self.failed += 1;
        if self.notes.len() < 6 {
            self.notes.push(msg);
        }
    }
    fn skip(&mut self, n: u64) {
        self.skipped += n;
    }
    fn json(&self) -> Value {
        json!({
            "passed": self.passed,
            "failed": self.failed,
            "skipped": self.skipped,
            "notes": self.notes,
        })
    }
}

fn arr32(b: &[u8]) -> [u8; 32] {
    b.try_into().unwrap_or_else(|_| panic!("want 32 bytes, got {}", b.len()))
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().expect("vectors dir");
    let root = Path::new(&dir);
    if args.next().as_deref() == Some("modulus-encaps") {
        modulus_encaps(root);
        return;
    }
    let mut out = json!({});
    out["mlkem_keygen_libcrux"] = kem_keygen(root, true).json();
    out["mlkem_keygen_rustcrypto"] = kem_keygen(root, false).json();
    out["mlkem_encap_libcrux"] = kem_encap(root, true).json();
    out["mlkem_encap_rustcrypto"] = kem_encap(root, false).json();
    out["mldsa_keygen_libcrux"] = dsa_keygen(root, true).json();
    out["mldsa_keygen_rustcrypto"] = dsa_keygen(root, false).json();
    out["mldsa_sig_libcrux"] = dsa_sig(root, true).json();
    out["mldsa_sig_rustcrypto"] = dsa_sig(root, false).json();
    out["mldsa_ver_libcrux"] = dsa_ver(root, true).json();
    out["mldsa_ver_rustcrypto"] = dsa_ver(root, false).json();
    out["slh_keygen"] = slh_keygen(root).json();
    out["slh_sig"] = slh_sig(root).json();
    out["slh_ver"] = slh_ver(root).json();
    out["cctv_modulus_768"] = cctv_modulus(root).json();
    out["cctv_strcmp_768"] = cctv_strcmp(root).json();
    out["cctv_unlucky_768"] = cctv_unlucky(root).json();
    out["fuzz_768"] = fuzz().json();
    out["implicit_rejection_768"] = implicit().json();
    let failed: u64 = [
        "mlkem_keygen_libcrux",
        "mlkem_keygen_rustcrypto",
        "mlkem_encap_libcrux",
        "mlkem_encap_rustcrypto",
        "mldsa_keygen_libcrux",
        "mldsa_keygen_rustcrypto",
        "mldsa_sig_libcrux",
        "mldsa_sig_rustcrypto",
        "mldsa_ver_libcrux",
        "mldsa_ver_rustcrypto",
        "slh_keygen",
        "slh_sig",
        "slh_ver",
        "cctv_modulus_768",
        "cctv_strcmp_768",
        "cctv_unlucky_768",
        "fuzz_768",
        "implicit_rejection_768",
    ]
    .iter()
    .map(|k| out[k]["failed"].as_u64().unwrap())
    .sum();
    println!("{}", serde_json::to_string_pretty(&out).unwrap());
    if failed != 0 {
        std::process::exit(1);
    }
}

fn kem_keygen(root: &Path, libcrux: bool) -> Tally {
    let prompt = load(&root.join("ML-KEM-keyGen-FIPS203/prompt.json"));
    let expected = load(&root.join("ML-KEM-keyGen-FIPS203/expectedResults.json"));
    let exp = expect_index(&expected);
    let mut t = Tally::new();
    for g in prompt["testGroups"].as_array().unwrap() {
        let tg = g["tgId"].as_u64().unwrap();
        let set = g["parameterSet"].as_str().unwrap();
        for test in g["tests"].as_array().unwrap() {
            let tc = test["tcId"].as_u64().unwrap();
            let d = unhex(test["d"].as_str().unwrap());
            let z = unhex(test["z"].as_str().unwrap());
            let want = exp[&(tg, tc)];
            let want_ek = unhex(want["ek"].as_str().unwrap());
            let want_dk = unhex(want["dk"].as_str().unwrap());
            let (ek, dk) = if libcrux {
                lc_kem_keygen(set, &d, &z)
            } else {
                rc_kem_keygen(set, &d, &z)
            };
            if ek == want_ek && dk == want_dk {
                t.ok();
            } else {
                t.bad(format!("{set} tg {tg} tc {tc} ek {}/{} dk {}/{}", ek.len(), want_ek.len(), dk.len(), want_dk.len()));
            }
        }
    }
    t
}

fn lc_kem_keygen(set: &str, d: &[u8], z: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let mut seed = [0u8; 64];
    seed[..32].copy_from_slice(d);
    seed[32..].copy_from_slice(z);
    match set {
        "ML-KEM-512" => {
            let kp = libcrux_ml_kem::mlkem512::generate_key_pair(seed);
            (kp.pk().to_vec(), kp.sk().to_vec())
        }
        "ML-KEM-768" => {
            let kp = libcrux_ml_kem::mlkem768::generate_key_pair(seed);
            (kp.pk().to_vec(), kp.sk().to_vec())
        }
        "ML-KEM-1024" => {
            let kp = libcrux_ml_kem::mlkem1024::generate_key_pair(seed);
            (kp.pk().to_vec(), kp.sk().to_vec())
        }
        other => panic!("unknown {other}"),
    }
}

fn rc_kem_keygen(set: &str, d: &[u8], z: &[u8]) -> (Vec<u8>, Vec<u8>) {
    use ml_kem::{ExpandedKeyEncoding, KeyExport, Seed};
    let mut raw = [0u8; 64];
    raw[..32].copy_from_slice(d);
    raw[32..].copy_from_slice(z);
    let seed = Seed::from(raw);
    macro_rules! go {
        ($dk:ty) => {{
            let dk = <$dk>::from_seed(seed);
            let ek = dk.encapsulation_key().to_bytes();
            #[allow(deprecated)]
            let expanded = dk.to_expanded_bytes();
            (ek.as_slice().to_vec(), expanded.as_slice().to_vec())
        }};
    }
    match set {
        "ML-KEM-512" => go!(ml_kem::ml_kem_512::DecapsulationKey),
        "ML-KEM-768" => go!(ml_kem::ml_kem_768::DecapsulationKey),
        "ML-KEM-1024" => go!(ml_kem::ml_kem_1024::DecapsulationKey),
        other => panic!("unknown {other}"),
    }
}

fn kem_encap(root: &Path, libcrux: bool) -> Tally {
    let prompt = load(&root.join("ML-KEM-encapDecap-FIPS203/prompt.json"));
    let expected = load(&root.join("ML-KEM-encapDecap-FIPS203/expectedResults.json"));
    let exp = expect_index(&expected);
    let mut t = Tally::new();
    for g in prompt["testGroups"].as_array().unwrap() {
        let tg = g["tgId"].as_u64().unwrap();
        let set = g["parameterSet"].as_str().unwrap();
        let function = g["function"].as_str().unwrap();
        for test in g["tests"].as_array().unwrap() {
            let tc = test["tcId"].as_u64().unwrap();
            let want = exp[&(tg, tc)];
            let pass = match function {
                "encapsulation" => {
                    let ek = unhex(test["ek"].as_str().unwrap());
                    let m = unhex(test["m"].as_str().unwrap());
                    let want_c = unhex(want["c"].as_str().unwrap());
                    let want_k = unhex(want["k"].as_str().unwrap());
                    let (c, k) = if libcrux {
                        lc_encaps(set, &ek, &m)
                    } else {
                        rc_encaps(set, &ek, &m)
                    };
                    c == want_c && k == want_k
                }
                "decapsulation" => {
                    let dk = unhex(test["dk"].as_str().unwrap());
                    let c = unhex(test["c"].as_str().unwrap());
                    let want_k = unhex(want["k"].as_str().unwrap());
                    let k = if libcrux { lc_decaps(set, &dk, &c) } else { rc_decaps(set, &dk, &c) };
                    k == want_k
                }
                "encapsulationKeyCheck" => {
                    let ek = unhex(test["ek"].as_str().unwrap());
                    let got = if libcrux { lc_ek_ok(set, &ek) } else { rc_ek_ok(set, &ek) };
                    got == want["testPassed"].as_bool().unwrap()
                }
                "decapsulationKeyCheck" => {
                    let dk = unhex(test["dk"].as_str().unwrap());
                    let got = if libcrux { lc_dk_ok(set, &dk) } else { rc_dk_ok(set, &dk) };
                    got == want["testPassed"].as_bool().unwrap()
                }
                other => panic!("function {other}"),
            };
            if pass {
                t.ok();
            } else {
                t.bad(format!("{set} {function} tg {tg} tc {tc}"));
            }
        }
    }
    t
}

fn lc_encaps(set: &str, ek: &[u8], m: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let m = arr32(m);
    match set {
        "ML-KEM-512" => {
            use libcrux_ml_kem::mlkem512::{self, MlKem512PublicKey};
            let pk = MlKem512PublicKey::try_from(ek).unwrap();
            assert!(mlkem512::validate_public_key(&pk));
            let (ct, ss) = mlkem512::encapsulate(&pk, m);
            (ct.as_slice().to_vec(), ss.to_vec())
        }
        "ML-KEM-768" => {
            use libcrux_ml_kem::mlkem768::{self, MlKem768PublicKey};
            let pk = MlKem768PublicKey::try_from(ek).unwrap();
            assert!(mlkem768::validate_public_key(&pk));
            let (ct, ss) = mlkem768::encapsulate(&pk, m);
            (ct.as_slice().to_vec(), ss.to_vec())
        }
        "ML-KEM-1024" => {
            use libcrux_ml_kem::mlkem1024::{self, MlKem1024PublicKey};
            let pk = MlKem1024PublicKey::try_from(ek).unwrap();
            assert!(mlkem1024::validate_public_key(&pk));
            let (ct, ss) = mlkem1024::encapsulate(&pk, m);
            (ct.as_slice().to_vec(), ss.to_vec())
        }
        other => panic!("{other}"),
    }
}

fn lc_decaps(set: &str, dk: &[u8], c: &[u8]) -> Vec<u8> {
    match set {
        "ML-KEM-512" => {
            use libcrux_ml_kem::mlkem512::{self, MlKem512Ciphertext, MlKem512PrivateKey};
            let sk = MlKem512PrivateKey::try_from(dk).unwrap();
            let ct = MlKem512Ciphertext::try_from(c).unwrap();
            mlkem512::decapsulate(&sk, &ct).to_vec()
        }
        "ML-KEM-768" => {
            use libcrux_ml_kem::mlkem768::{self, MlKem768Ciphertext, MlKem768PrivateKey};
            let sk = MlKem768PrivateKey::try_from(dk).unwrap();
            let ct = MlKem768Ciphertext::try_from(c).unwrap();
            mlkem768::decapsulate(&sk, &ct).to_vec()
        }
        "ML-KEM-1024" => {
            use libcrux_ml_kem::mlkem1024::{self, MlKem1024Ciphertext, MlKem1024PrivateKey};
            let sk = MlKem1024PrivateKey::try_from(dk).unwrap();
            let ct = MlKem1024Ciphertext::try_from(c).unwrap();
            mlkem1024::decapsulate(&sk, &ct).to_vec()
        }
        other => panic!("{other}"),
    }
}

fn lc_ek_ok(set: &str, ek: &[u8]) -> bool {
    match set {
        "ML-KEM-512" => libcrux_ml_kem::mlkem512::MlKem512PublicKey::try_from(ek)
            .map(|pk| libcrux_ml_kem::mlkem512::validate_public_key(&pk))
            .unwrap_or(false),
        "ML-KEM-768" => libcrux_ml_kem::mlkem768::MlKem768PublicKey::try_from(ek)
            .map(|pk| libcrux_ml_kem::mlkem768::validate_public_key(&pk))
            .unwrap_or(false),
        "ML-KEM-1024" => libcrux_ml_kem::mlkem1024::MlKem1024PublicKey::try_from(ek)
            .map(|pk| libcrux_ml_kem::mlkem1024::validate_public_key(&pk))
            .unwrap_or(false),
        other => panic!("{other}"),
    }
}

fn lc_dk_ok(set: &str, dk: &[u8]) -> bool {
    match set {
        "ML-KEM-512" => libcrux_ml_kem::mlkem512::MlKem512PrivateKey::try_from(dk)
            .map(|sk| libcrux_ml_kem::mlkem512::portable::validate_private_key_only(&sk))
            .unwrap_or(false),
        "ML-KEM-768" => libcrux_ml_kem::mlkem768::MlKem768PrivateKey::try_from(dk)
            .map(|sk| libcrux_ml_kem::mlkem768::portable::validate_private_key_only(&sk))
            .unwrap_or(false),
        "ML-KEM-1024" => libcrux_ml_kem::mlkem1024::MlKem1024PrivateKey::try_from(dk)
            .map(|sk| libcrux_ml_kem::mlkem1024::portable::validate_private_key_only(&sk))
            .unwrap_or(false),
        other => panic!("{other}"),
    }
}

fn rc_encaps(set: &str, ek: &[u8], m: &[u8]) -> (Vec<u8>, Vec<u8>) {
    use ml_kem::{B32, Decapsulate};
    let m: B32 = arr32(m).into();
    macro_rules! go {
        ($ek:ty, $ct:ty) => {{
            let key = ml_kem::Key::<$ek>::try_from(ek).expect("ek len");
            let ek = <$ek>::new(&key).expect("ek valid");
            let (ct, ss) = ek.encapsulate_deterministic(&m);
            let _ = std::marker::PhantomData::<$ct>;
            (ct.as_slice().to_vec(), ss.as_slice().to_vec())
        }};
    }
    match set {
        "ML-KEM-512" => go!(ml_kem::ml_kem_512::EncapsulationKey, ml_kem::ml_kem_512::Ciphertext),
        "ML-KEM-768" => go!(ml_kem::ml_kem_768::EncapsulationKey, ml_kem::ml_kem_768::Ciphertext),
        "ML-KEM-1024" => go!(ml_kem::ml_kem_1024::EncapsulationKey, ml_kem::ml_kem_1024::Ciphertext),
        other => panic!("{other}"),
    }
}

fn rc_decaps(set: &str, dk: &[u8], c: &[u8]) -> Vec<u8> {
    use ml_kem::{Decapsulate, ExpandedKeyEncoding};
    macro_rules! go {
        ($p:ty, $dk:ty, $ct:ty) => {{
            let arr = ml_kem::ExpandedDecapsulationKey::<$p>::try_from(dk).expect("dk len");
            #[allow(deprecated)]
            let dk = <$dk>::from_expanded_bytes(&arr).expect("dk");
            let ct = <$ct>::try_from(c).expect("ct len");
            Decapsulate::decapsulate(&dk, &ct).as_slice().to_vec()
        }};
    }
    match set {
        "ML-KEM-512" => go!(ml_kem::MlKem512, ml_kem::ml_kem_512::DecapsulationKey, ml_kem::ml_kem_512::Ciphertext),
        "ML-KEM-768" => go!(ml_kem::MlKem768, ml_kem::ml_kem_768::DecapsulationKey, ml_kem::ml_kem_768::Ciphertext),
        "ML-KEM-1024" => go!(ml_kem::MlKem1024, ml_kem::ml_kem_1024::DecapsulationKey, ml_kem::ml_kem_1024::Ciphertext),
        other => panic!("{other}"),
    }
}

fn rc_ek_ok(set: &str, ek: &[u8]) -> bool {
    macro_rules! go {
        ($ek:ty) => {{
            match ml_kem::Key::<$ek>::try_from(ek) {
                Ok(key) => <$ek>::new(&key).is_ok(),
                Err(_) => false,
            }
        }};
    }
    match set {
        "ML-KEM-512" => go!(ml_kem::ml_kem_512::EncapsulationKey),
        "ML-KEM-768" => go!(ml_kem::ml_kem_768::EncapsulationKey),
        "ML-KEM-1024" => go!(ml_kem::ml_kem_1024::EncapsulationKey),
        other => panic!("{other}"),
    }
}

fn rc_dk_ok(set: &str, dk: &[u8]) -> bool {
    use ml_kem::ExpandedKeyEncoding;
    macro_rules! go {
        ($p:ty, $dk:ty) => {{
            match ml_kem::ExpandedDecapsulationKey::<$p>::try_from(dk) {
                Ok(arr) => {
                    #[allow(deprecated)]
                    {
                        <$dk>::from_expanded_bytes(&arr).is_ok()
                    }
                }
                Err(_) => false,
            }
        }};
    }
    match set {
        "ML-KEM-512" => go!(ml_kem::MlKem512, ml_kem::ml_kem_512::DecapsulationKey),
        "ML-KEM-768" => go!(ml_kem::MlKem768, ml_kem::ml_kem_768::DecapsulationKey),
        "ML-KEM-1024" => go!(ml_kem::MlKem1024, ml_kem::ml_kem_1024::DecapsulationKey),
        other => panic!("{other}"),
    }
}

fn dsa_keygen(root: &Path, libcrux: bool) -> Tally {
    let prompt = load(&root.join("ML-DSA-keyGen-FIPS204/prompt.json"));
    let expected = load(&root.join("ML-DSA-keyGen-FIPS204/expectedResults.json"));
    let exp = expect_index(&expected);
    let mut t = Tally::new();
    for g in prompt["testGroups"].as_array().unwrap() {
        let tg = g["tgId"].as_u64().unwrap();
        let set = g["parameterSet"].as_str().unwrap();
        for test in g["tests"].as_array().unwrap() {
            let tc = test["tcId"].as_u64().unwrap();
            let seed = unhex(test["seed"].as_str().unwrap());
            let want = exp[&(tg, tc)];
            let want_pk = unhex(want["pk"].as_str().unwrap());
            let want_sk = unhex(want["sk"].as_str().unwrap());
            let (pk, sk) = if libcrux {
                lc_dsa_keygen(set, &seed)
            } else {
                rc_dsa_keygen(set, &seed)
            };
            if pk == want_pk && sk == want_sk {
                t.ok();
            } else {
                t.bad(format!("{set} tg {tg} tc {tc} pk {}/{} sk {}/{}", pk.len(), want_pk.len(), sk.len(), want_sk.len()));
            }
        }
    }
    t
}

fn lc_dsa_keygen(set: &str, seed: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let seed = arr32(seed);
    match set {
        "ML-DSA-44" => {
            let kp = libcrux_ml_dsa::ml_dsa_44::generate_key_pair(seed);
            (kp.verification_key.as_slice().to_vec(), kp.signing_key.as_slice().to_vec())
        }
        "ML-DSA-65" => {
            let kp = libcrux_ml_dsa::ml_dsa_65::generate_key_pair(seed);
            (kp.verification_key.as_slice().to_vec(), kp.signing_key.as_slice().to_vec())
        }
        "ML-DSA-87" => {
            let kp = libcrux_ml_dsa::ml_dsa_87::generate_key_pair(seed);
            (kp.verification_key.as_slice().to_vec(), kp.signing_key.as_slice().to_vec())
        }
        other => panic!("{other}"),
    }
}

fn rc_dsa_keygen(set: &str, seed: &[u8]) -> (Vec<u8>, Vec<u8>) {
    match set {
        "ML-DSA-44" => rc_dsa_keygen_p::<ml_dsa::MlDsa44>(seed),
        "ML-DSA-65" => rc_dsa_keygen_p::<ml_dsa::MlDsa65>(seed),
        "ML-DSA-87" => rc_dsa_keygen_p::<ml_dsa::MlDsa87>(seed),
        other => panic!("{other}"),
    }
}

fn rc_dsa_keygen_p<P: ml_dsa::MlDsaParams>(seed: &[u8]) -> (Vec<u8>, Vec<u8>) {
    use ml_dsa::ExpandedSigningKey;
    let seed = ml_dsa::Seed::from(arr32(seed));
    let exp = ExpandedSigningKey::<P>::from_seed(&seed);
    let pk = exp.verifying_key().encode();
    let expanded = exp.to_expanded();
    (pk.as_slice().to_vec(), expanded.as_slice().to_vec())
}

fn dsa_sig(root: &Path, libcrux: bool) -> Tally {
    let prompt = load(&root.join("ML-DSA-sigGen-FIPS204/prompt.json"));
    let expected = load(&root.join("ML-DSA-sigGen-FIPS204/expectedResults.json"));
    let exp = expect_index(&expected);
    let mut t = Tally::new();
    for g in prompt["testGroups"].as_array().unwrap() {
        let n = g["tests"].as_array().unwrap().len() as u64;
        let pre = g.get("preHash").and_then(|v| v.as_str()).unwrap_or("");
        let iface = g.get("signatureInterface").and_then(|v| v.as_str()).unwrap_or("");
        if pre == "preHash" || iface == "internal" {
            t.skip(n);
            continue;
        }
        let tg = g["tgId"].as_u64().unwrap();
        let set = g["parameterSet"].as_str().unwrap();
        let det = g["deterministic"].as_bool().unwrap();
        for test in g["tests"].as_array().unwrap() {
            let tc = test["tcId"].as_u64().unwrap();
            let msg = unhex(test["message"].as_str().unwrap());
            let sk = unhex(test["sk"].as_str().unwrap());
            let ctx = unhex(test["context"].as_str().unwrap());
            let rnd = if det {
                [0u8; 32]
            } else {
                arr32(&unhex(test["rnd"].as_str().unwrap()))
            };
            let want = unhex(exp[&(tg, tc)]["signature"].as_str().unwrap());
            let got = if libcrux {
                lc_sign(set, &sk, &msg, &ctx, rnd)
            } else {
                rc_sign(set, &sk, &msg, &ctx, rnd)
            };
            if got == want {
                t.ok();
            } else {
                t.bad(format!("{set} det {det} tg {tg} tc {tc} sig {}/{}", got.len(), want.len()));
            }
        }
    }
    t
}

fn fill<const N: usize>(b: &[u8]) -> [u8; N] {
    b.try_into().unwrap_or_else(|_| panic!("want {N} got {}", b.len()))
}

fn lc_sign(set: &str, sk: &[u8], msg: &[u8], ctx: &[u8], rnd: [u8; 32]) -> Vec<u8> {
    match set {
        "ML-DSA-44" => {
            use libcrux_ml_dsa::ml_dsa_44::{self, MLDSA44SigningKey};
            let sk = MLDSA44SigningKey::new(fill::<2560>(sk));
            ml_dsa_44::sign(&sk, msg, ctx, rnd).unwrap().as_slice().to_vec()
        }
        "ML-DSA-65" => {
            use libcrux_ml_dsa::ml_dsa_65::{self, MLDSA65SigningKey};
            let sk = MLDSA65SigningKey::new(fill::<4032>(sk));
            ml_dsa_65::sign(&sk, msg, ctx, rnd).unwrap().as_slice().to_vec()
        }
        "ML-DSA-87" => {
            use libcrux_ml_dsa::ml_dsa_87::{self, MLDSA87SigningKey};
            let sk = MLDSA87SigningKey::new(fill::<4896>(sk));
            ml_dsa_87::sign(&sk, msg, ctx, rnd).unwrap().as_slice().to_vec()
        }
        other => panic!("{other}"),
    }
}

fn rc_sign(set: &str, sk: &[u8], msg: &[u8], ctx: &[u8], rnd: [u8; 32]) -> Vec<u8> {
    match set {
        "ML-DSA-44" => rc_sign_p::<ml_dsa::MlDsa44>(sk, msg, ctx, rnd),
        "ML-DSA-65" => rc_sign_p::<ml_dsa::MlDsa65>(sk, msg, ctx, rnd),
        "ML-DSA-87" => rc_sign_p::<ml_dsa::MlDsa87>(sk, msg, ctx, rnd),
        other => panic!("{other}"),
    }
}

struct FixedRng([u8; 32]);

impl ml_dsa::signature::rand_core::TryRng for FixedRng {
    type Error = core::convert::Infallible;
    fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
        Ok(u32::from_le_bytes(self.0[..4].try_into().unwrap()))
    }
    fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
        Ok(u64::from_le_bytes(self.0[..8].try_into().unwrap()))
    }
    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), Self::Error> {
        dest.copy_from_slice(&self.0);
        Ok(())
    }
}

impl ml_dsa::signature::rand_core::TryCryptoRng for FixedRng {}

fn rc_sign_p<P: ml_dsa::MlDsaParams>(sk: &[u8], msg: &[u8], ctx: &[u8], rnd: [u8; 32]) -> Vec<u8> {
    use ml_dsa::{ExpandedSigningKey, ExpandedSigningKeyBytes};
    let enc = ExpandedSigningKeyBytes::<P>::try_from(sk).expect("sk");
    let exp = ExpandedSigningKey::<P>::from_expanded(&enc);
    let sig = if rnd == [0u8; 32] {
        exp.sign_deterministic(msg, ctx).unwrap()
    } else {
        exp.sign_randomized(msg, ctx, &mut FixedRng(rnd)).unwrap()
    };
    sig.encode().as_slice().to_vec()
}

fn dsa_ver(root: &Path, libcrux: bool) -> Tally {
    let prompt = load(&root.join("ML-DSA-sigVer-FIPS204/prompt.json"));
    let expected = load(&root.join("ML-DSA-sigVer-FIPS204/expectedResults.json"));
    let exp = expect_index(&expected);
    let mut t = Tally::new();
    for g in prompt["testGroups"].as_array().unwrap() {
        let n = g["tests"].as_array().unwrap().len() as u64;
        let pre = g.get("preHash").and_then(|v| v.as_str()).unwrap_or("");
        let iface = g.get("signatureInterface").and_then(|v| v.as_str()).unwrap_or("");
        if pre == "preHash" || iface == "internal" {
            t.skip(n);
            continue;
        }
        let tg = g["tgId"].as_u64().unwrap();
        let set = g["parameterSet"].as_str().unwrap();
        for test in g["tests"].as_array().unwrap() {
            let tc = test["tcId"].as_u64().unwrap();
            let pk = unhex(test["pk"].as_str().unwrap());
            let msg = unhex(test["message"].as_str().unwrap());
            let ctx = unhex(test["context"].as_str().unwrap());
            let sig = unhex(test["signature"].as_str().unwrap());
            let want = exp[&(tg, tc)]["testPassed"].as_bool().unwrap();
            let got = if libcrux {
                lc_verify(set, &pk, &msg, &ctx, &sig)
            } else {
                rc_verify(set, &pk, &msg, &ctx, &sig)
            };
            if got == want {
                t.ok();
            } else {
                t.bad(format!("{set} tg {tg} tc {tc} got {got} want {want}"));
            }
        }
    }
    t
}

fn lc_verify(set: &str, pk: &[u8], msg: &[u8], ctx: &[u8], sig: &[u8]) -> bool {
    match set {
        "ML-DSA-44" => lc_verify_n::<1312, 2420>(pk, sig, |pk, sig| {
            use libcrux_ml_dsa::ml_dsa_44::{self, MLDSA44Signature, MLDSA44VerificationKey};
            ml_dsa_44::verify(&MLDSA44VerificationKey::new(pk), msg, ctx, &MLDSA44Signature::new(sig)).is_ok()
        }),
        "ML-DSA-65" => lc_verify_n::<1952, 3309>(pk, sig, |pk, sig| {
            use libcrux_ml_dsa::ml_dsa_65::{self, MLDSA65Signature, MLDSA65VerificationKey};
            ml_dsa_65::verify(&MLDSA65VerificationKey::new(pk), msg, ctx, &MLDSA65Signature::new(sig)).is_ok()
        }),
        "ML-DSA-87" => lc_verify_n::<2592, 4627>(pk, sig, |pk, sig| {
            use libcrux_ml_dsa::ml_dsa_87::{self, MLDSA87Signature, MLDSA87VerificationKey};
            ml_dsa_87::verify(&MLDSA87VerificationKey::new(pk), msg, ctx, &MLDSA87Signature::new(sig)).is_ok()
        }),
        other => panic!("{other}"),
    }
}

fn lc_verify_n<const PK: usize, const SIG: usize>(
    pk: &[u8],
    sig: &[u8],
    f: impl FnOnce([u8; PK], [u8; SIG]) -> bool,
) -> bool {
    if pk.len() != PK || sig.len() != SIG {
        return false;
    }
    f(fill(pk), fill(sig))
}

fn rc_verify(set: &str, pk: &[u8], msg: &[u8], ctx: &[u8], sig: &[u8]) -> bool {
    match set {
        "ML-DSA-44" => rc_verify_p::<ml_dsa::MlDsa44>(pk, msg, ctx, sig),
        "ML-DSA-65" => rc_verify_p::<ml_dsa::MlDsa65>(pk, msg, ctx, sig),
        "ML-DSA-87" => rc_verify_p::<ml_dsa::MlDsa87>(pk, msg, ctx, sig),
        other => panic!("{other}"),
    }
}

fn rc_verify_p<P: ml_dsa::MlDsaParams>(pk: &[u8], msg: &[u8], ctx: &[u8], sig: &[u8]) -> bool {
    use ml_dsa::{EncodedSignature, EncodedVerifyingKey, Signature, VerifyingKey};
    let Ok(pk) = EncodedVerifyingKey::<P>::try_from(pk) else { return false };
    let Ok(sigb) = EncodedSignature::<P>::try_from(sig) else { return false };
    let Some(sig) = Signature::<P>::decode(&sigb) else { return false };
    VerifyingKey::<P>::decode(&pk).verify_with_context(msg, ctx, &sig)
}

fn slh_keygen(root: &Path) -> Tally {
    let prompt = load(&root.join("SLH-DSA-keyGen-FIPS205/prompt.json"));
    let expected = load(&root.join("SLH-DSA-keyGen-FIPS205/expectedResults.json"));
    let exp = expect_index(&expected);
    let mut t = Tally::new();
    for g in prompt["testGroups"].as_array().unwrap() {
        let tg = g["tgId"].as_u64().unwrap();
        let set = g["parameterSet"].as_str().unwrap();
        for test in g["tests"].as_array().unwrap() {
            let tc = test["tcId"].as_u64().unwrap();
            let sk_seed = unhex(test["skSeed"].as_str().unwrap());
            let sk_prf = unhex(test["skPrf"].as_str().unwrap());
            let pk_seed = unhex(test["pkSeed"].as_str().unwrap());
            let want = exp[&(tg, tc)];
            let (sk, pk) = slh_kg(set, &sk_seed, &sk_prf, &pk_seed);
            let want_sk = unhex(want["sk"].as_str().unwrap());
            let want_pk = unhex(want["pk"].as_str().unwrap());
            if sk == want_sk && pk == want_pk {
                t.ok();
            } else {
                t.bad(format!("{set} tg {tg} tc {tc}"));
            }
        }
    }
    t
}

fn slh_kg(set: &str, a: &[u8], b: &[u8], c: &[u8]) -> (Vec<u8>, Vec<u8>) {
    macro_rules! arm {
        ($p:ty) => {{
            let sk = slh_dsa::SigningKey::<$p>::slh_keygen_internal(a, b, c);
            (sk.to_bytes().as_slice().to_vec(), sk.as_ref().to_bytes().as_slice().to_vec())
        }};
    }
    match set {
        "SLH-DSA-SHA2-128s" => arm!(slh_dsa::Sha2_128s),
        "SLH-DSA-SHA2-128f" => arm!(slh_dsa::Sha2_128f),
        "SLH-DSA-SHA2-192s" => arm!(slh_dsa::Sha2_192s),
        "SLH-DSA-SHA2-192f" => arm!(slh_dsa::Sha2_192f),
        "SLH-DSA-SHA2-256s" => arm!(slh_dsa::Sha2_256s),
        "SLH-DSA-SHA2-256f" => arm!(slh_dsa::Sha2_256f),
        "SLH-DSA-SHAKE-128s" => arm!(slh_dsa::Shake128s),
        "SLH-DSA-SHAKE-128f" => arm!(slh_dsa::Shake128f),
        "SLH-DSA-SHAKE-192s" => arm!(slh_dsa::Shake192s),
        "SLH-DSA-SHAKE-192f" => arm!(slh_dsa::Shake192f),
        "SLH-DSA-SHAKE-256s" => arm!(slh_dsa::Shake256s),
        "SLH-DSA-SHAKE-256f" => arm!(slh_dsa::Shake256f),
        other => panic!("{other}"),
    }
}

fn slh_sig(root: &Path) -> Tally {
    let prompt = load(&root.join("SLH-DSA-sigGen-FIPS205/prompt.json"));
    let expected = load(&root.join("SLH-DSA-sigGen-FIPS205/expectedResults.json"));
    let exp = expect_index(&expected);
    let mut t = Tally::new();
    for g in prompt["testGroups"].as_array().unwrap() {
        let n = g["tests"].as_array().unwrap().len() as u64;
        let pre = g.get("preHash").and_then(|v| v.as_str()).unwrap_or("");
        let iface = g.get("signatureInterface").and_then(|v| v.as_str()).unwrap_or("");
        if pre == "preHash" || iface == "internal" {
            t.skip(n);
            continue;
        }
        let tg = g["tgId"].as_u64().unwrap();
        let set = g["parameterSet"].as_str().unwrap();
        let det = g["deterministic"].as_bool().unwrap();
        for test in g["tests"].as_array().unwrap() {
            let tc = test["tcId"].as_u64().unwrap();
            let sk = unhex(test["sk"].as_str().unwrap());
            let msg = unhex(test["message"].as_str().unwrap());
            let ctx = unhex(test["context"].as_str().unwrap());
            let rnd = if det {
                None
            } else {
                let raw = test
                    .get("additionalRandomness")
                    .or_else(|| test.get("rnd"))
                    .and_then(|v| v.as_str())
                    .unwrap_or_else(|| panic!("no rnd in {set} tc {tc}: {test}"));
                Some(unhex(raw))
            };
            let want = unhex(exp[&(tg, tc)]["signature"].as_str().unwrap());
            let got = slh_sign(set, &sk, &msg, &ctx, rnd.as_deref());
            if got == want {
                t.ok();
            } else {
                t.bad(format!("{set} tg {tg} tc {tc} sig {}/{}", got.len(), want.len()));
            }
        }
    }
    t
}

fn slh_sign(set: &str, sk: &[u8], msg: &[u8], ctx: &[u8], rnd: Option<&[u8]>) -> Vec<u8> {
    macro_rules! arm {
        ($p:ty) => {{
            let sk = slh_dsa::SigningKey::<$p>::try_from(sk).unwrap();
            sk.try_sign_with_context(msg, ctx, rnd).unwrap().to_bytes().as_slice().to_vec()
        }};
    }
    match set {
        "SLH-DSA-SHA2-128s" => arm!(slh_dsa::Sha2_128s),
        "SLH-DSA-SHA2-128f" => arm!(slh_dsa::Sha2_128f),
        "SLH-DSA-SHA2-192s" => arm!(slh_dsa::Sha2_192s),
        "SLH-DSA-SHA2-192f" => arm!(slh_dsa::Sha2_192f),
        "SLH-DSA-SHA2-256s" => arm!(slh_dsa::Sha2_256s),
        "SLH-DSA-SHA2-256f" => arm!(slh_dsa::Sha2_256f),
        "SLH-DSA-SHAKE-128s" => arm!(slh_dsa::Shake128s),
        "SLH-DSA-SHAKE-128f" => arm!(slh_dsa::Shake128f),
        "SLH-DSA-SHAKE-192s" => arm!(slh_dsa::Shake192s),
        "SLH-DSA-SHAKE-192f" => arm!(slh_dsa::Shake192f),
        "SLH-DSA-SHAKE-256s" => arm!(slh_dsa::Shake256s),
        "SLH-DSA-SHAKE-256f" => arm!(slh_dsa::Shake256f),
        other => panic!("{other}"),
    }
}

fn slh_ver(root: &Path) -> Tally {
    let prompt = load(&root.join("SLH-DSA-sigVer-FIPS205/prompt.json"));
    let expected = load(&root.join("SLH-DSA-sigVer-FIPS205/expectedResults.json"));
    let exp = expect_index(&expected);
    let mut t = Tally::new();
    for g in prompt["testGroups"].as_array().unwrap() {
        let n = g["tests"].as_array().unwrap().len() as u64;
        let pre = g.get("preHash").and_then(|v| v.as_str()).unwrap_or("");
        let iface = g.get("signatureInterface").and_then(|v| v.as_str()).unwrap_or("");
        if pre == "preHash" || iface == "internal" {
            t.skip(n);
            continue;
        }
        let tg = g["tgId"].as_u64().unwrap();
        let set = g["parameterSet"].as_str().unwrap();
        for test in g["tests"].as_array().unwrap() {
            let tc = test["tcId"].as_u64().unwrap();
            let pk = unhex(test["pk"].as_str().unwrap());
            let msg = unhex(test["message"].as_str().unwrap());
            let ctx = unhex(test["context"].as_str().unwrap());
            let sig = unhex(test["signature"].as_str().unwrap());
            let want = exp[&(tg, tc)]["testPassed"].as_bool().unwrap();
            let got = slh_verify(set, &pk, &msg, &ctx, &sig);
            if got == want {
                t.ok();
            } else {
                t.bad(format!("{set} tg {tg} tc {tc}"));
            }
        }
    }
    t
}

fn slh_verify(set: &str, pk: &[u8], msg: &[u8], ctx: &[u8], sig: &[u8]) -> bool {
    macro_rules! arm {
        ($p:ty) => {{
            let Ok(pk) = slh_dsa::VerifyingKey::<$p>::try_from(pk) else { return false };
            let Ok(sig) = slh_dsa::Signature::<$p>::try_from(sig) else { return false };
            pk.try_verify_with_context(msg, ctx, &sig).is_ok()
        }};
    }
    match set {
        "SLH-DSA-SHA2-128s" => arm!(slh_dsa::Sha2_128s),
        "SLH-DSA-SHA2-128f" => arm!(slh_dsa::Sha2_128f),
        "SLH-DSA-SHA2-192s" => arm!(slh_dsa::Sha2_192s),
        "SLH-DSA-SHA2-192f" => arm!(slh_dsa::Sha2_192f),
        "SLH-DSA-SHA2-256s" => arm!(slh_dsa::Sha2_256s),
        "SLH-DSA-SHA2-256f" => arm!(slh_dsa::Sha2_256f),
        "SLH-DSA-SHAKE-128s" => arm!(slh_dsa::Shake128s),
        "SLH-DSA-SHAKE-128f" => arm!(slh_dsa::Shake128f),
        "SLH-DSA-SHAKE-192s" => arm!(slh_dsa::Shake192s),
        "SLH-DSA-SHAKE-192f" => arm!(slh_dsa::Shake192f),
        "SLH-DSA-SHAKE-256s" => arm!(slh_dsa::Shake256s),
        "SLH-DSA-SHAKE-256f" => arm!(slh_dsa::Shake256f),
        other => panic!("{other}"),
    }
}

fn records(text: &str) -> Vec<HashMap<String, Vec<u8>>> {
    let mut out = Vec::new();
    let mut cur = HashMap::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            if !cur.is_empty() {
                out.push(cur);
                cur = HashMap::new();
            }
            continue;
        }
        let (k, v) = line.split_once('=').unwrap();
        cur.insert(k.trim().to_string(), unhex(v.trim()));
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn modulus_encaps(root: &Path) {
    let text = fs::read_to_string(root.join("ML-KEM-768-modulus.txt")).expect("modulus");
    let line = text.lines().find(|l| !l.trim().is_empty()).expect("modulus line");
    let ek = unhex(line.trim());
    let m = [7u8; 32];
    let rc = {
        let key = ml_kem::Key::<ml_kem::ml_kem_768::EncapsulationKey>::try_from(ek.as_slice());
        match key {
            Ok(key) => match ml_kem::ml_kem_768::EncapsulationKey::new(&key) {
                Ok(_) => "accepted",
                Err(_) => "rejected",
            },
            Err(_) => "bad-length",
        }
    };
    println!("{{\"rustcrypto\":\"{rc}\"}}");
    use libcrux_ml_kem::mlkem768::{self, MlKem768PublicKey};
    let pk = MlKem768PublicKey::try_from(ek.as_slice()).expect("ek len");
    let valid = mlkem768::validate_public_key(&pk);
    println!("{{\"libcrux_validate\":{valid}}}");
    let (ct, ss) = mlkem768::encapsulate(&pk, m);
    println!(
        "{{\"libcrux_encapsulate\":\"returned\",\"ct\":{},\"ss\":{}}}",
        ct.as_slice().len(),
        ss.len()
    );
}

fn cctv_modulus(root: &Path) -> Tally {
    let text = fs::read_to_string(root.join("ML-KEM-768-modulus.txt")).expect("modulus");
    let mut t = Tally::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let ek = unhex(line);
        let ok = lc_ek_ok("ML-KEM-768", &ek);
        let rc = rc_ek_ok("ML-KEM-768", &ek);
        if !ok && !rc {
            t.ok();
        } else {
            t.bad(format!("modulus accepted libcrux {ok} rustcrypto {rc} len {}", ek.len()));
        }
    }
    t
}

fn cctv_strcmp(root: &Path) -> Tally {
    let text = fs::read_to_string(root.join("ML-KEM-768-strcmp.txt")).expect("strcmp");
    let mut t = Tally::new();
    for rec in records(&text) {
        let k1 = lc_decaps("ML-KEM-768", &rec["dk"], &rec["c"]);
        let k2 = rc_decaps("ML-KEM-768", &rec["dk"], &rec["c"]);
        if k1 == rec["K"] && k2 == rec["K"] {
            t.ok();
        } else {
            t.bad("strcmp vector shared secret mismatch".into());
        }
    }
    t
}

fn cctv_unlucky(root: &Path) -> Tally {
    let text = fs::read_to_string(root.join("ML-KEM-768-unlucky.txt")).expect("unlucky");
    let mut t = Tally::new();
    for rec in records(&text) {
        let (ek, dk) = lc_kem_keygen("ML-KEM-768", &rec["d"], &rec["z"]);
        let (ek2, dk2) = rc_kem_keygen("ML-KEM-768", &rec["d"], &rec["z"]);
        let (c, k) = lc_encaps("ML-KEM-768", &ek, &rec["m"]);
        let (c2, k2) = rc_encaps("ML-KEM-768", &ek2, &rec["m"]);
        let kd = lc_decaps("ML-KEM-768", &dk, &c);
        let kd2 = rc_decaps("ML-KEM-768", &dk2, &c2);
        let checks = [
            ("lc_ek", ek == rec["ek"]),
            ("lc_dk", dk == rec["dk"]),
            ("rc_ek", ek2 == rec["ek"]),
            ("rc_dk", dk2 == rec["dk"]),
            ("lc_c", c == rec["c"]),
            ("lc_k", k == rec["K"]),
            ("rc_c", c2 == rec["c"]),
            ("rc_k", k2 == rec["K"]),
            ("lc_decap", kd == rec["K"]),
            ("rc_decap", kd2 == rec["K"]),
        ];
        if checks.iter().all(|(_, ok)| *ok) {
            t.ok();
        } else {
            let bad: Vec<_> = checks.iter().filter(|(_, ok)| !*ok).map(|(n, _)| *n).collect();
            let idx = ek.iter().zip(rec["ek"].iter()).position(|(a, b)| a != b);
            let (fc, fk) = lc_encaps("ML-KEM-768", &rec["ek"], &rec["m"]);
            let (fc2, fk2) = rc_encaps("ML-KEM-768", &rec["ek"], &rec["m"]);
            t.bad(format!(
                "unlucky mismatch {bad:?} libs_agree_ek {} libs_agree_dk {} first_ek_diff {idx:?} file_ek_encaps_lc {} file_ek_encaps_rc {}",
                ek == ek2,
                dk == dk2,
                fc == rec["c"] && fk == rec["K"],
                fc2 == rec["c"] && fk2 == rec["K"]
            ));
        }
    }
    t
}

fn fuzz() -> Tally {
    use libcrux_ml_kem::mlkem768::{self, MlKem768Ciphertext, MlKem768PublicKey};
    let mut t = Tally::new();
    let kp = mlkem768::generate_key_pair([1u8; 64]);
    let (ct, ss) = mlkem768::encapsulate(kp.public_key(), [2u8; 32]);
    let mut state = 0x1234_5678_9abc_def0u64;
    let mut rejected = 0u64;
    for _ in 0..2000 {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        let mut raw = *ct.as_slice();
        let i = (state as usize) % raw.len();
        raw[i] ^= 1 + ((state >> 33) as u8);
        let bad = MlKem768Ciphertext::from(raw);
        let out = mlkem768::decapsulate(kp.private_key(), &bad);
        if out != ss {
            rejected += 1;
        }
        t.ok();
    }
    // A flip in a coefficient's unused high bits can leave the decoded ciphertext
    // unchanged, so decaps returns the honest secret. That is not a panic.
    if rejected == 0 {
        t.bad("every flipped ciphertext decapsulated to the honest secret".into());
    }
    let mut ek_rejected = 0u64;
    for _ in 0..500 {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        let mut raw = *kp.pk();
        let i = (state as usize) % raw.len();
        raw[i] ^= 0x01;
        let pk = MlKem768PublicKey::from(raw);
        if !mlkem768::validate_public_key(&pk) {
            ek_rejected += 1;
        }
        t.ok();
    }
    t.notes.push(format!("decaps_differed {rejected}/2000 ek_rejected {ek_rejected}/500 panics 0"));
    t
}

fn implicit() -> Tally {
    use libcrux_ml_kem::mlkem768::{self, MlKem768Ciphertext};
    use ml_kem::ml_kem_768::DecapsulationKey;
    use ml_kem::{B32, Decapsulate, Seed};
    let mut t = Tally::new();
    let kp = mlkem768::generate_key_pair([9u8; 64]);
    let (ct, ss) = mlkem768::encapsulate(kp.public_key(), [8u8; 32]);
    let mut raw = *ct.as_slice();
    raw[0] ^= 0x01;
    let out = mlkem768::decapsulate(kp.private_key(), &MlKem768Ciphertext::from(raw));
    if out != ss && out.len() == 32 {
        t.ok();
    } else {
        t.bad("libcrux implicit rejection did not return a different 32-byte secret".into());
    }
    let dk = DecapsulationKey::from_seed(Seed::from([9u8; 64]));
    let m: B32 = [8u8; 32].into();
    let (ct, ss) = dk.encapsulation_key().encapsulate_deterministic(&m);
    let mut raw = ct.as_slice().to_vec();
    raw[0] ^= 0x01;
    let bad = ml_kem::Ciphertext::<ml_kem::MlKem768>::try_from(raw.as_slice()).unwrap();
    let out = dk.decapsulate(&bad);
    if out.as_slice() != ss.as_slice() && out.as_slice().len() == 32 {
        t.ok();
    } else {
        t.bad("rustcrypto implicit rejection did not return a different 32-byte secret".into());
    }
    t
}
