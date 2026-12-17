// Linux/JVM host for a native junebug artifact.
//
// Compiles against the Kotlin file from `jb build --emit-host kt`.
// ABI 2.1 is checked before JunebugJni.jb_entry. Major 1 and major 3 are rejected first.
// Diagnostics go to stderr. Program text stays on stdout.

class RecordingHost : JunebugHost {
    override fun jb_print(text: String) {}

    override fun jb_panic(text: String) {
        System.err.print(text)
    }
}

private fun die(message: String): Nothing {
    System.err.println(message)
    kotlin.system.exitProcess(1)
}

fun main(args: Array<String>) {
    val rejectOnly = args.contains("--reject-only")
    if (JB_HOST_ABI_MAJOR != 2 || JB_HOST_ABI_MINOR != 1) {
        die("JB_HOST_ABI_MAJOR.MINOR is $JB_HOST_ABI_MAJOR.$JB_HOST_ABI_MINOR, want 2.1")
    }
    jb_host_abi_check(2, 0)
    jb_host_abi_check(2, 1)

    var rejectedOld = false
    try {
        jb_host_abi_check(1, 0)
    } catch (e: JunebugAbiException) {
        rejectedOld = e.message?.contains("1.0") == true
    }
    if (!rejectedOld) {
        die("ABI major 1 was accepted")
    }

    var rejectedMajor = false
    try {
        jb_host_abi_check(3, 0)
    } catch (e: JunebugAbiException) {
        rejectedMajor = e.message?.contains("3.0") == true
    }
    if (!rejectedMajor) {
        die("ABI major 3 was accepted")
    }

    var rejectedMinor = false
    try {
        jb_host_abi_check(2, 2)
    } catch (e: JunebugAbiException) {
        rejectedMinor = true
    }
    if (!rejectedMinor) {
        die("ABI minor newer than the contract was accepted")
    }

    try {
        JunebugJni.attach(RecordingHost(), 1, 0)
        die("JunebugJni.attach accepted ABI major 1")
    } catch (e: JunebugAbiException) {
    }
    try {
        JunebugJni.jb_print(ByteArray(0), 0)
        die("jb_print ran without an attached host")
    } catch (e: IllegalStateException) {
    }

    if (rejectOnly) {
        return
    }

    val lib = args.firstOrNull { !it.startsWith("--") } ?: die("missing shared library")
    System.load(lib)
    JunebugJni.attach(RecordingHost(), JB_HOST_ABI_MAJOR, JB_HOST_ABI_MINOR)
    val status = JunebugJni.jb_entry()
    val halt = JunebugJni.jb_halt_code_get()
    if (status != 0 || halt != 0) {
        die("jb_entry status $status halt $halt")
    }
}
