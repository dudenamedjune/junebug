# Emitted Kotlin ABI bugs

Resolved. `JunebugJni.jb_random` asks the host to fill a buffer of exactly `len` bytes and, on status 0, copies those bytes into the caller's array. A nonzero status leaves the caller unchanged. `hosts/kotlin/verify.sh` checks that non-zero bytes reach the caller when `len` is shorter than the array, equal to it, and longer than it.
