use libcrux_ml_kem::mlkem768;

/// One ML-KEM-768 round trip, so a linker that pulls this archive member
/// pulls the cipher. libcrux-ml-kem depends on std, so this staticlib does too.
#[no_mangle]
pub extern "C" fn jb_crypto_touch() -> u8 {
    let kp = mlkem768::generate_key_pair([7u8; 64]);
    let (ct, ss1) = mlkem768::encapsulate(kp.public_key(), [9u8; 32]);
    let ss2 = mlkem768::decapsulate(kp.private_key(), &ct);
    ss1[0] ^ ss2[0]
}
