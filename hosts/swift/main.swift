// Linux host for a native junebug artifact.
//
// Compiles against the Swift file from `jb build --emit-host swift`.
// ABI v1 is checked before JunebugModule.entry. Major 2 is rejected first.
// Diagnostics go to stderr. Program text stays on stdout.

import Foundation
import Glibc

final class RecordingHost: JunebugHost {
    func jb_print(_ text: String) {}

    func jb_panic(_ text: String) {
        _ = text.withCString { fputs($0, stderr) }
    }
}

func report(_ message: String) {
    _ = (message + "\n").withCString { fputs($0, stderr) }
}

func die(_ message: String) -> Never {
    report(message)
    exit(1)
}

let rejectOnly = CommandLine.arguments.contains("--reject-only")

guard JB_HOST_ABI_MAJOR == 1, JB_HOST_ABI_MINOR == 1 else {
    die("JB_HOST_ABI_MAJOR.MINOR is \(JB_HOST_ABI_MAJOR).\(JB_HOST_ABI_MINOR), want 1.1")
}

do {
    try jb_host_abi_check(major: 1, minor: 0)
} catch {
    die("ABI 1.0 module was rejected by a 1.1 host: \(error)")
}

do {
    try jb_host_abi_check(major: JB_HOST_ABI_MAJOR, minor: JB_HOST_ABI_MINOR)
} catch {
    die("ABI 1.1 check threw \(error)")
}

var rejectedMajor = false
do {
    try jb_host_abi_check(major: 2, minor: 0)
} catch let error as JunebugAbiError {
    rejectedMajor = error.major == 2 && error.minor == 0
} catch {
    die("major 2 check threw \(error)")
}
if !rejectedMajor {
    die("ABI major 2 was accepted")
}

var rejectedMinor = false
do {
    try jb_host_abi_check(major: 1, minor: JB_HOST_ABI_MINOR + 1)
} catch is JunebugAbiError {
    rejectedMinor = true
} catch {
    die("newer minor check threw \(error)")
}
if !rejectedMinor {
    die("ABI minor newer than the contract was accepted")
}

do {
    _ = try JunebugHostBox(RecordingHost(), major: 2, minor: 0)
    die("JunebugHostBox accepted ABI major 2")
} catch is JunebugAbiError {
} catch {
    die("JunebugHostBox major 2 threw \(error)")
}
if JunebugHostBox.current != nil {
    die("a host was installed after ABI major 2 was rejected")
}

if rejectOnly {
    exit(0)
}

do {
    _ = try JunebugHostBox(RecordingHost(), major: JB_HOST_ABI_MAJOR, minor: JB_HOST_ABI_MINOR)
} catch {
    die("ABI 1.1 attach threw \(error)")
}

let status = JunebugModule.entry()
let halt = JunebugModule.haltCode()
if status != 0 || halt != 0 {
    die("jb_entry status \(status) halt \(halt)")
}
