use std::fmt;

/// Failure of an operation the program is allowed to match on.
///
/// `Rejected` is a bad tag, or an encapsulation key whose coefficients are
/// outside `0..3329`. `BadLength` is a byte string of the wrong size.
/// `Internal` is a caught failure inside a primitive (for example a malformed
/// expanded signing key that panics in `ml-dsa`). `verify` does not use this
/// type: a bad signature is `false`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CryptoError {
    Rejected,
    BadLength,
    Internal,
}

impl fmt::Display for CryptoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CryptoError::Rejected => f.write_str("rejected"),
            CryptoError::BadLength => f.write_str("bad length"),
            CryptoError::Internal => f.write_str("internal"),
        }
    }
}

impl std::error::Error for CryptoError {}
