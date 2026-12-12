# Emitted Kotlin ABI bugs

Observed with `jb build --emit-host kt` on main (`tools/codegen/src/host.rs`, `host_kotlin`). kotlinc-jvm 2.5.0 compiled the file. The emitter was not edited in this change. Hello and words still run: they do not call `jb_random`.

## `jb_random` drops bytes the host fills

ABI v1 says `jb_random` fills `len` bytes at the caller pointer and returns 0, or returns nonzero and writes nothing. The emitted method copies first, asks the host to fill the copy, and returns only the status:

```kotlin
private fun copy(bytes: ByteArray, len: Int): ByteArray {
    if (len <= 0) return ByteArray(0)
    if (len >= bytes.size) return bytes
    return bytes.copyOf(len)
}

/** JNI: Java_JunebugJni_jb_1random */
@JvmStatic
fun jb_random(bytes: ByteArray, len: Int): Int {
    return bound().jb_random(copy(bytes, len))
}
```

The host interface is `fun jb_random(bytes: ByteArray): Int`. It has no length, and there is no write-back into `bytes` when `copy` allocates. When `len < bytes.size` the filled array is discarded. When `len > bytes.size` the host sees a shorter array than `len`. The generated file also ships no JNI glue that copies a filled `ByteArray` back to the guest pointer. A crypto module cannot receive entropy through this binding.
