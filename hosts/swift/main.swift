// Linux host for a native junebug artifact.
//
// Compiles against the Swift file from `jb build --emit-host swift`.
// ABI 2.1 is checked before JunebugModule.entry. Major 1 and major 3 are rejected first.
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

guard JB_HOST_ABI_MAJOR == 2, JB_HOST_ABI_MINOR == 1 else {
    die("JB_HOST_ABI_MAJOR.MINOR is \(JB_HOST_ABI_MAJOR).\(JB_HOST_ABI_MINOR), want 2.1")
}

do {
    try jb_host_abi_check(major: 2, minor: 0)
    try jb_host_abi_check(major: 2, minor: 1)
} catch {
    die("ABI 2.1 check threw \(error)")
}

var rejectedOld = false
do {
    try jb_host_abi_check(major: 1, minor: 0)
} catch let error as JunebugAbiError {
    rejectedOld = error.major == 1 && error.minor == 0
} catch {
    die("major 1 check threw \(error)")
}
if !rejectedOld {
    die("ABI major 1 was accepted")
}

var rejectedMajor = false
do {
    try jb_host_abi_check(major: 3, minor: 0)
} catch let error as JunebugAbiError {
    rejectedMajor = error.major == 3 && error.minor == 0
} catch {
    die("major 3 check threw \(error)")
}
if !rejectedMajor {
    die("ABI major 3 was accepted")
}

var rejectedMinor = false
do {
    try jb_host_abi_check(major: 2, minor: 2)
} catch is JunebugAbiError {
    rejectedMinor = true
} catch {
    die("newer minor check threw \(error)")
}
if !rejectedMinor {
    die("ABI minor newer than the contract was accepted")
}

do {
    _ = try JunebugHostBox(RecordingHost(), major: 1, minor: 0)
    die("JunebugHostBox accepted ABI major 1")
} catch is JunebugAbiError {
} catch {
    die("JunebugHostBox major 1 threw \(error)")
}
if JunebugHostBox.current != nil {
    die("a host was installed after ABI major 1 was rejected")
}

if rejectOnly {
    exit(0)
}

do {
    _ = try JunebugHostBox(RecordingHost(), major: JB_HOST_ABI_MAJOR, minor: JB_HOST_ABI_MINOR)
} catch {
    die("ABI 2.1 attach threw \(error)")
}

let status = JunebugModule.entry()
let halt = JunebugModule.haltCode()
if status != 0 || halt != 0 {
    die("jb_entry status \(status) halt \(halt)")
}
