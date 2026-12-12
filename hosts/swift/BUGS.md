# Emitted Swift ABI bugs

Observed with `jb build --emit-host swift` on main (`tools/codegen/src/host.rs`, `host_swift`). Swift 6.4.3 (`swift-6.4.3-RELEASE`, `x86_64-unknown-linux-gnu`). The emitter was not edited in this change.

## `jb_event` is referenced even when the module does not export it

ABI v1 says `jb_event` is present only when the program lowers an event. The emitted file still always declares the C symbol and calls it from `JunebugModule.send`:

```swift
@_silgen_name("jb_event")
private func c_jb_event(_ bytes: UnsafePointer<UInt8>?, _ len: Int32)

public enum JunebugModule {
    public static func entry() -> Int32 { c_jb_entry() }
    public static func haltCode() -> Int32 { c_jb_halt_code_get() }
    public static func failureText() -> String {
        JunebugBytes.string(c_jb_fail_ptr(), c_jb_fail_len())
    }
    public static func send(_ data: Data) {
        data.withUnsafeBytes { raw in
            let ptr = raw.bindMemory(to: UInt8.self).baseAddress
            c_jb_event(ptr, Int32(raw.count))
        }
    }
}
```

`swiftc` emits `send` into the host binary. Linking that file with `examples/01-hello` (native object + `tools/codegen/rt/rt.c`, no `JB_LINK_EVENT`) fails:

```text
error: link command failed with exit code 1 (use -v to see invocation)
undefined reference to 'jb_event'
clang: error: linker command failed with exit code 1 (use -v to see invocation)
```

`hosts/swift/event_stub.c` provides a weak `jb_event` so hello and words can link. A module that exports a strong `jb_event` keeps that symbol. This does not change the emitted Swift.
