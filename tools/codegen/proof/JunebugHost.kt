// Generated from the junebug host boundary.
// Pointers are host pointers on native targets and indexes into the
// exported linear memory on wasm32. Lengths are int32.
//
// The host implements imports. The module implements exports.
// Optional functions are present only when the program supports them:
// jb_state, jb_schema, jb_effects, jb_random, jb_event, and jb_restore.

const val JB_HOST_ABI_MAJOR: Int = 2
const val JB_HOST_ABI_MINOR: Int = 1

class JunebugAbiException(message: String) : IllegalStateException(message)

fun jb_host_abi_check(major: Int, minor: Int) {
    if (major != JB_HOST_ABI_MAJOR || minor > JB_HOST_ABI_MINOR) {
        throw JunebugAbiException(
            "junebug host ABI $major.$minor is not supported by contract $JB_HOST_ABI_MAJOR.$JB_HOST_ABI_MINOR"
        )
    }
}

fun ByteArray.asJunebugText(): String = decodeToString()

fun String.junebugBytes(): ByteArray = encodeToByteArray()

interface JunebugHost {
    /** Bytes are the printed text, including the trailing newline. */
    fun jb_print(text: String)
    /** One JSON panic line, including the trailing newline. */
    fun jb_panic(text: String)
    /** Present only for a state module. Byte 0 is format version 1. The rest is compact UTF-8 JSON of the typed State. Copy the bytes before this call returns. */
    fun jb_state(bytes: ByteArray) {}
    /** Present for state modules. Byte 0 is format version 1. The rest is the compact UTF-8 JSON contract for the module types. */
    fun jb_schema(bytes: ByteArray) {}
    /** Present when the module defines request. Byte 0 is format version 1. The rest is a compact UTF-8 JSON array of effects. */
    fun jb_effects(bytes: ByteArray) {}
    /** Present only when the module uses crypto. Fill len bytes at ptr. Return 0, or nonzero if the host has no bytes. */
    fun jb_random(bytes: ByteArray): Int = 1
}

@JvmInline
value class SigningKeyHandle(val id: String)

@JvmInline
value class DecapsulationKeyHandle(val id: String)

@JvmInline
value class SecretBytesHandle(val id: String)

object JunebugJni {
    @Volatile
    private var host: JunebugHost? = null

    fun attach(host: JunebugHost, major: Int, minor: Int) {
        jb_host_abi_check(major, minor)
        this.host = host
    }

    private fun bound(): JunebugHost {
        return host ?: throw IllegalStateException("junebug host is not attached")
    }

    private fun copy(bytes: ByteArray, len: Int): ByteArray {
        if (len <= 0) return ByteArray(0)
        if (len >= bytes.size) return bytes
        return bytes.copyOf(len)
    }

    /** JNI: Java_JunebugJni_jb_1print */
    @JvmStatic
    fun jb_print(bytes: ByteArray, len: Int) {
        bound().jb_print(copy(bytes, len).asJunebugText())
    }

    /** JNI: Java_JunebugJni_jb_1panic */
    @JvmStatic
    fun jb_panic(bytes: ByteArray, len: Int) {
        bound().jb_panic(copy(bytes, len).asJunebugText())
    }

    /** JNI: Java_JunebugJni_jb_1state */
    @JvmStatic
    fun jb_state(bytes: ByteArray, len: Int) {
        bound().jb_state(copy(bytes, len))
    }

    /** JNI: Java_JunebugJni_jb_1schema */
    @JvmStatic
    fun jb_schema(bytes: ByteArray, len: Int) {
        bound().jb_schema(copy(bytes, len))
    }

    /** JNI: Java_JunebugJni_jb_1effects */
    @JvmStatic
    fun jb_effects(bytes: ByteArray, len: Int) {
        bound().jb_effects(copy(bytes, len))
    }

    /** JNI: Java_JunebugJni_jb_1random */
    @JvmStatic
    fun jb_random(bytes: ByteArray, len: Int): Int {
        return bound().jb_random(copy(bytes, len))
    }

    /** JNI: Java_JunebugJni_jb_1entry */
    @JvmStatic
    external fun jb_entry(): Int
    /** JNI: Java_JunebugJni_jb_1fail_1ptr */
    @JvmStatic
    external fun jb_fail_ptr(): Long
    /** JNI: Java_JunebugJni_jb_1fail_1len */
    @JvmStatic
    external fun jb_fail_len(): Int
    /** JNI: Java_JunebugJni_jb_1halt_1code_1get */
    @JvmStatic
    external fun jb_halt_code_get(): Int
    /** JNI: Java_JunebugJni_jb_1event */
    @JvmStatic
    external fun jb_event(bytes: ByteArray, len: Int)
    /** JNI: Java_JunebugJni_jb_1restore */
    @JvmStatic
    external fun jb_restore(bytes: ByteArray, len: Int)
    /** JNI: Java_JunebugJni_jb_1event_1buf_1ptr */
    @JvmStatic
    external fun jb_event_buf_ptr(): Long
    /** JNI: Java_JunebugJni_jb_1event_1buf_1cap */
    @JvmStatic
    external fun jb_event_buf_cap(): Int
}
