// Generated from the junebug host boundary.
// Pointers are host pointers on native targets and indexes into the
// exported linear memory on wasm32. Lengths are int32.
//
// The host implements imports. The module implements exports.
// Optional functions are present only when the program references them.

import Foundation

public let JB_HOST_ABI_MAJOR: Int32 = 2
public let JB_HOST_ABI_MINOR: Int32 = 0

public struct JunebugAbiError: Error, CustomStringConvertible {
    public let major: Int32
    public let minor: Int32

    public var description: String {
        "junebug host ABI \(major).\(minor) is not supported by contract \(JB_HOST_ABI_MAJOR).\(JB_HOST_ABI_MINOR)"
    }
}

public func jb_host_abi_check(major: Int32, minor: Int32) throws {
    if major != JB_HOST_ABI_MAJOR || minor > JB_HOST_ABI_MINOR {
        throw JunebugAbiError(major: major, minor: minor)
    }
}

public enum JunebugBytes {
    public static func string(_ bytes: UnsafePointer<UInt8>?, _ len: Int32) -> String {
        guard let bytes, len > 0 else { return "" }
        let buf = UnsafeBufferPointer(start: bytes, count: Int(len))
        return String(decoding: buf, as: UTF8.self)
    }

    public static func data(_ bytes: UnsafePointer<UInt8>?, _ len: Int32) -> Data {
        guard let bytes, len > 0 else { return Data() }
        return Data(bytes: bytes, count: Int(len))
    }
}

public protocol JunebugHost: AnyObject {
    /// Bytes are the printed text, including the trailing newline.
    func jb_print(_ text: String)
    /// One JSON panic line, including the trailing newline.
    func jb_panic(_ text: String)
    /// Present only for a state module. Byte 0 is format version 1. The rest is compact UTF-8 JSON of the typed State. Copy the bytes before this call returns.
    func jb_state(_ bytes: Data)
    /// Present only when the module uses crypto. Fill len bytes at ptr. Return 0, or nonzero if the host has no bytes.
    func jb_random(_ bytes: UnsafeMutableRawBufferPointer) -> Int32
}

public extension JunebugHost {
    func jb_state(_ bytes: Data) { }
    func jb_random(_ bytes: UnsafeMutableRawBufferPointer) -> Int32 { 1 }
}

public final class JunebugHostBox {
    public static var current: JunebugHost?

    public init(_ host: JunebugHost, major: Int32, minor: Int32) throws {
        try jb_host_abi_check(major: major, minor: minor)
        Self.current = host
    }
}

@_cdecl("jb_print")
public func jb_print(_ bytes: UnsafePointer<UInt8>?, _ len: Int32) {
    JunebugHostBox.current?.jb_print(JunebugBytes.string(bytes, len))
}

@_cdecl("jb_panic")
public func jb_panic(_ bytes: UnsafePointer<UInt8>?, _ len: Int32) {
    JunebugHostBox.current?.jb_panic(JunebugBytes.string(bytes, len))
}

@_cdecl("jb_state")
public func jb_state(_ bytes: UnsafePointer<UInt8>?, _ len: Int32) {
    JunebugHostBox.current?.jb_state(JunebugBytes.data(bytes, len))
}

@_cdecl("jb_random")
public func jb_random(_ bytes: UnsafeMutablePointer<UInt8>?, _ len: Int32) -> Int32 {
    guard let host = JunebugHostBox.current else { return 1 }
    guard let bytes, len > 0 else {
        return host.jb_random(UnsafeMutableRawBufferPointer(start: nil, count: 0))
    }
    let buf = UnsafeMutableRawBufferPointer(start: bytes, count: Int(len))
    return host.jb_random(buf)
}

@_silgen_name("jb_entry")
private func c_jb_entry() -> Int32
@_silgen_name("jb_fail_ptr")
private func c_jb_fail_ptr() -> UnsafePointer<UInt8>?
@_silgen_name("jb_fail_len")
private func c_jb_fail_len() -> Int32
@_silgen_name("jb_halt_code_get")
private func c_jb_halt_code_get() -> Int32
#if canImport(Darwin)
@_silgen_name("_jb_event")
#else
@_silgen_name("jb_event")
#endif
@_weakLinked
private func c_jb_event(_ bytes: UnsafePointer<UInt8>?, _ len: Int32)

private typealias JunebugEventC = @convention(c) (UnsafePointer<UInt8>?, Int32) -> Void
private typealias JunebugEventThin = @convention(thin) (UnsafePointer<UInt8>?, Int32) -> Void

@_optimize(none)
private func c_jb_event_address() -> UInt {
    unsafeBitCast(c_jb_event as JunebugEventThin, to: UInt.self)
}
#if canImport(Darwin)
@_silgen_name("_jb_event_buf_ptr")
#else
@_silgen_name("jb_event_buf_ptr")
#endif
@_weakLinked
private func c_jb_event_buf_ptr() -> UnsafePointer<UInt8>?
#if canImport(Darwin)
@_silgen_name("_jb_event_buf_cap")
#else
@_silgen_name("jb_event_buf_cap")
#endif
@_weakLinked
private func c_jb_event_buf_cap() -> Int32

public enum JunebugModule {
    public static func entry() -> Int32 { c_jb_entry() }
    public static func haltCode() -> Int32 { c_jb_halt_code_get() }
    public static func failureText() -> String {
        JunebugBytes.string(c_jb_fail_ptr(), c_jb_fail_len())
    }
    public static func send(_ data: Data) {
        let addr = c_jb_event_address()
        if addr == 0 { return }
        let event = unsafeBitCast(addr, to: JunebugEventC.self)
        data.withUnsafeBytes { raw in
            let ptr = raw.bindMemory(to: UInt8.self).baseAddress
            event(ptr, Int32(raw.count))
        }
    }
}

public struct SigningKeyHandle: Hashable {
    public let id: String
    public init(_ id: String) { self.id = id }
}

public struct DecapsulationKeyHandle: Hashable {
    public let id: String
    public init(_ id: String) { self.id = id }
}

public struct SecretBytesHandle: Hashable {
    public let id: String
    public init(_ id: String) { self.id = id }
}

