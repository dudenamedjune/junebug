/// Key-encapsulation parameter set. The unnamed default is ML-KEM-768.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum KemKind {
    #[default]
    MlKem768,
    MlKem1024,
}

/// Signature parameter set. The unnamed default is ML-DSA-65.
///
/// Packages and releases are ML-DSA-65. The root is SLH-DSA-SHAKE-256s.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SignerKind {
    #[default]
    MlDsa65,
    MlDsa87,
    SlhDsaShake256s,
}

impl KemKind {
    /// Encapsulation (public) key length, FIPS 203 Table 3.
    pub const fn encapsulation_len(self) -> usize {
        match self {
            KemKind::MlKem768 => 1184,
            KemKind::MlKem1024 => 1568,
        }
    }

    /// Expanded decapsulation key length, FIPS 203 Table 3.
    pub const fn decapsulation_len(self) -> usize {
        match self {
            KemKind::MlKem768 => 2400,
            KemKind::MlKem1024 => 3168,
        }
    }

    /// Ciphertext length, FIPS 203 Table 3.
    pub const fn ciphertext_len(self) -> usize {
        match self {
            KemKind::MlKem768 => 1088,
            KemKind::MlKem1024 => 1568,
        }
    }

    /// Shared secret length. Both parameter sets use 32 bytes.
    pub const fn shared_len(self) -> usize {
        let _ = self;
        32
    }
}

impl SignerKind {
    /// Verifying key length. ML-DSA is FIPS 204 Table 2. SLH-DSA is `2 * n`.
    pub const fn verifying_len(self) -> usize {
        match self {
            SignerKind::MlDsa65 => 1952,
            SignerKind::MlDsa87 => 2592,
            SignerKind::SlhDsaShake256s => 64,
        }
    }

    /// Expanded signing key length.
    ///
    /// ML-DSA stores the expanded key from FIPS 204 Table 2, not the 32-byte
    /// seed. SLH-DSA-SHAKE-256s is `4 * n` with `n = 32`.
    pub const fn signing_len(self) -> usize {
        match self {
            SignerKind::MlDsa65 => 4032,
            SignerKind::MlDsa87 => 4896,
            SignerKind::SlhDsaShake256s => 128,
        }
    }

    /// Signature length.
    pub const fn signature_len(self) -> usize {
        match self {
            SignerKind::MlDsa65 => 3309,
            SignerKind::MlDsa87 => 4627,
            SignerKind::SlhDsaShake256s => 29792,
        }
    }
}
