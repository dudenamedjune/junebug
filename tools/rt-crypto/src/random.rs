//! The one random source behind `random`, `seal`, key generation,
//! `encapsulate`, and hedged `sign`.
//!
//! Host: `getrandom`. `wasm32-wasip1`: WASI `random_get` through the same
//! crate. `wasm32-unknown-unknown`: the import `jb_random`, which the browser
//! loader fills from `crypto.getRandomValues`.

/// Fill `buf` from the operating system.
///
/// An empty buffer returns without a call. If the operating system returns
/// no bytes, this panics with the message
/// `the operating system returned no random bytes` (JB5000).
pub fn fill_random(buf: &mut [u8]) {
    if buf.is_empty() {
        return;
    }
    if os_fill(buf).is_err() {
        panic!("the operating system returned no random bytes");
    }
}

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
fn os_fill(buf: &mut [u8]) -> Result<(), ()> {
    getrandom::fill(buf).map_err(|_| ())
}

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
fn os_fill(buf: &mut [u8]) -> Result<(), ()> {
    // The browser loader defines this import. A non-zero return means it
    // could not fill the buffer.
    #[link(wasm_import_module = "jb")]
    #[allow(unsafe_code)]
    extern "C" {
        fn jb_random(out: *mut u8, len: usize) -> i32;
    }
    #[allow(unsafe_code)]
    let rc = unsafe { jb_random(buf.as_mut_ptr(), buf.len()) };
    if rc == 0 {
        Ok(())
    } else {
        Err(())
    }
}

#[cfg(test)]
mod tests {
    use super::fill_random;

    #[test]
    fn empty_fill_is_a_no_op() {
        let mut buf = [];
        fill_random(&mut buf);
    }

    #[test]
    fn fill_writes_the_buffer() {
        let mut a = [0u8; 32];
        let mut b = [0u8; 32];
        fill_random(&mut a);
        fill_random(&mut b);
        assert_ne!(a, [0u8; 32]);
        assert_ne!(a, b);
    }
}
