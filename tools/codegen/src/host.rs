//! The host boundary, written once and emitted as C, TypeScript, Python,
//! Swift, and Kotlin.
//!
//! iOS (Swift), Android (Kotlin/JNI), Rust, Go, and C++ include the C header.
//! A TypeScript host includes the `.d.ts`. Python, Swift, and Kotlin hosts
//! include their own contract. All five describe the same functions and the
//! same ABI version.

pub const HOST_ABI_MAJOR: u32 = 2;
pub const HOST_ABI_MINOR: u32 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostLang {
    Ts,
    C,
    Py,
    Swift,
    Kt,
}

impl HostLang {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "ts" => Some(Self::Ts),
            "c" => Some(Self::C),
            "py" => Some(Self::Py),
            "swift" => Some(Self::Swift),
            "kt" => Some(Self::Kt),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Ts => "ts",
            Self::C => "c",
            Self::Py => "py",
            Self::Swift => "swift",
            Self::Kt => "kt",
        }
    }

    pub fn file_name(self) -> &'static str {
        match self {
            Self::Ts => "junebug-host.d.ts",
            Self::C => "junebug-host.h",
            Self::Py => "junebug_host.py",
            Self::Swift => "JunebugHost.swift",
            Self::Kt => "JunebugHost.kt",
        }
    }

    pub fn emit(self) -> String {
        match self {
            Self::Ts => host_dts(),
            Self::C => host_c_header(),
            Self::Py => host_py(),
            Self::Swift => host_swift(),
            Self::Kt => host_kotlin(),
        }
    }
}

pub fn host_c_header() -> String {
    let mut out = String::new();
    out.push_str("/* Generated from the junebug host boundary. */\n");
    out.push_str("#ifndef JUNEBUG_HOST_H\n");
    out.push_str("#define JUNEBUG_HOST_H\n\n");
    out.push_str("#include <stdint.h>\n\n");
    push_abi_c(&mut out);
    out.push_str("/*\n");
    out.push_str(" * Pointers are host pointers on native targets and indexes into the\n");
    out.push_str(" * exported linear memory on wasm32. Lengths are int32.\n");
    out.push_str(" *\n");
    out.push_str(" * The host implements imports. The module implements exports.\n");
    out.push_str(" * Optional functions are present only when the program references them.\n");
    out.push_str(" *\n");
    out.push_str(" * jb_host_abi_check returns 0 when major matches and minor is not newer\n");
    out.push_str(" * than this contract. Nonzero means stop: the ABI does not match.\n");
    out.push_str(" */\n\n");
    out.push_str("static inline int jb_host_abi_check(int32_t major, int32_t minor) {\n");
    out.push_str("    if (major != JB_HOST_ABI_MAJOR || minor > JB_HOST_ABI_MINOR) {\n");
    out.push_str("        return 1;\n");
    out.push_str("    }\n");
    out.push_str("    return 0;\n");
    out.push_str("}\n\n");
    for func in imports() {
        push_c_func(&mut out, func);
    }
    for func in exports() {
        push_c_func(&mut out, func);
    }
    out.push_str("/* Vault handles. The secret bytes stay in the host. */\n");
    for handle in HANDLES {
        out.push_str("typedef struct ");
        out.push_str(handle.c_struct);
        out.push_str(" ");
        out.push_str(handle.c_struct);
        out.push_str(";\n");
        out.push_str("typedef ");
        out.push_str(handle.c_struct);
        out.push_str(" *");
        out.push_str(handle.c_typedef);
        out.push_str(";\n");
    }
    out.push_str("\n#endif /* JUNEBUG_HOST_H */\n");
    out
}

pub fn host_dts() -> String {
    let mut out = String::new();
    out.push_str("/**\n");
    out.push_str(" * Generated from the junebug host boundary.\n");
    out.push_str(" *\n");
    out.push_str(" * The module imports from the `jb` namespace. `jb_state` is absent unless\n");
    out.push_str(" * the program is a state module. `jb_random` is absent unless the program\n");
    out.push_str(" * uses crypto. `jb_event` is exported only by a state module.\n");
    out.push_str(" * That module also exports `jb_event_buf_ptr` and `jb_event_buf_cap`.\n");
    out.push_str(" * There are no WASI imports.\n");
    out.push_str(" *\n");
    out.push_str(" * Pointers are indexes into the exported linear memory. Lengths are int32.\n");
    out.push_str(" *\n");
    out.push_str(" * jb_host_abi_check throws when major differs from JB_HOST_ABI_MAJOR or\n");
    out.push_str(" * minor is newer than JB_HOST_ABI_MINOR. Call it before the first import\n");
    out.push_str(" * or export.\n");
    out.push_str(" */\n\n");
    push_abi_ts(&mut out);
    out.push_str("/**\n");
    out.push_str(" * Fail fast. Throw when `major` is not JB_HOST_ABI_MAJOR or `minor` is\n");
    out.push_str(" * greater than JB_HOST_ABI_MINOR.\n");
    out.push_str(" */\n");
    out.push_str("export function jb_host_abi_check(major: number, minor: number): void;\n\n");
    out.push_str("export interface JunebugImports {\n");
    out.push_str("  jb: {\n");
    for func in imports() {
        push_ts_method(&mut out, func, "    ");
    }
    out.push_str("  };\n");
    out.push_str("}\n\n");
    out.push_str("export interface JunebugExports {\n");
    out.push_str("  memory: WebAssembly.Memory;\n");
    for func in exports() {
        push_ts_method(&mut out, func, "  ");
    }
    out.push_str("}\n\n");
    out.push_str("/** A vault handle. The bytes stay in the host. */\n");
    for handle in HANDLES {
        out.push_str("export type ");
        out.push_str(handle.ts_name);
        out.push_str(" = string & { readonly __brand: \"");
        out.push_str(handle.brand);
        out.push_str("\" };\n");
    }
    out
}

pub fn host_py() -> String {
    let mut out = String::new();
    out.push_str("\"\"\"Generated from the junebug host boundary.\n\n");
    out.push_str("Pointers are host pointers on native targets and indexes into the exported\n");
    out.push_str("linear memory on wasm32. Lengths are int32.\n\n");
    out.push_str("The host implements imports. The module implements exports. Optional\n");
    out.push_str("functions are present only when the program references them.\n\n");
    out.push_str("Importing this module uses only the Python standard library. wasmtime is\n");
    out.push_str("imported inside load_wasm when a Wasm host is constructed.\n");
    out.push_str("\"\"\"\n\n");
    out.push_str("from __future__ import annotations\n\n");
    out.push_str("import ctypes\n");
    out.push_str("from typing import Protocol\n\n");
    out.push_str(&format!("JB_HOST_ABI_MAJOR = {HOST_ABI_MAJOR}\n"));
    out.push_str(&format!("JB_HOST_ABI_MINOR = {HOST_ABI_MINOR}\n\n"));
    out.push_str("class JunebugAbiError(RuntimeError):\n");
    out.push_str("    \"\"\"The module ABI is not supported by this contract.\"\"\"\n\n\n");
    out.push_str("def jb_host_abi_check(major: int, minor: int) -> None:\n");
    out.push_str(
        "    \"\"\"Fail fast when major differs or minor is newer than this contract.\"\"\"\n",
    );
    out.push_str("    if major != JB_HOST_ABI_MAJOR or minor > JB_HOST_ABI_MINOR:\n");
    out.push_str("        raise JunebugAbiError(\n");
    out.push_str("            f\"junebug host ABI {major}.{minor} is not supported \"\n");
    out.push_str("            f\"by contract {JB_HOST_ABI_MAJOR}.{JB_HOST_ABI_MINOR}\"\n");
    out.push_str("        )\n\n\n");
    for handle in HANDLES {
        out.push_str(&format!("class {}(str):\n", handle.py_name));
        out.push_str("    \"\"\"A vault handle. The secret bytes stay in the host.\"\"\"\n\n\n");
    }
    out.push_str("class JunebugImports(Protocol):\n");
    out.push_str("    \"\"\"Imports the module expects. Optional methods may be absent.\"\"\"\n\n");
    for func in imports() {
        push_py_protocol(&mut out, func);
    }
    out.push_str("class JunebugExports(Protocol):\n");
    out.push_str(
        "    \"\"\"Exports the module provides. Optional methods may be absent.\"\"\"\n\n",
    );
    for func in exports() {
        push_py_protocol(&mut out, func);
    }
    out.push_str("_c_i32 = ctypes.c_int32\n");
    out.push_str("_c_bytes = ctypes.POINTER(ctypes.c_uint8)\n\n");
    for func in FUNCS {
        out.push_str(&format!(
            "{} = ctypes.CFUNCTYPE({})\n",
            py_fn_alias(func),
            py_cfunctype(func)
        ));
    }
    out.push('\n');
    out.push_str("def read_bytes(ptr: int, length: int) -> bytes:\n");
    out.push_str("    \"\"\"Read length bytes at a native address.\"\"\"\n");
    out.push_str("    if ptr == 0 or length <= 0:\n");
    out.push_str("        return b\"\"\n");
    out.push_str("    return ctypes.string_at(ptr, length)\n\n\n");
    out.push_str("def read_text(ptr: int, length: int) -> str:\n");
    out.push_str("    \"\"\"Decode read_bytes as UTF-8.\"\"\"\n");
    out.push_str("    return read_bytes(ptr, length).decode(\"utf-8\", \"replace\")\n\n\n");
    out.push_str("def bind_native(\n");
    out.push_str("    path: str,\n");
    out.push_str("    *,\n");
    out.push_str("    abi_major: int = JB_HOST_ABI_MAJOR,\n");
    out.push_str("    abi_minor: int = JB_HOST_ABI_MINOR,\n");
    out.push_str(") -> ctypes.CDLL:\n");
    out.push_str("    \"\"\"Type the exports of a native shared library. Fails fast on ABI mismatch.\"\"\"\n");
    out.push_str("    jb_host_abi_check(abi_major, abi_minor)\n");
    out.push_str("    lib = ctypes.CDLL(path)\n");
    for func in exports() {
        if func.optional {
            out.push_str(&format!("    if hasattr(lib, \"{}\"):\n", func.name));
            out.push_str(&format!(
                "        lib.{}.argtypes = [{}]\n",
                func.name,
                py_argtypes(func)
            ));
            out.push_str(&format!(
                "        lib.{}.restype = {}\n",
                func.name,
                py_restype(func)
            ));
        } else {
            out.push_str(&format!(
                "    lib.{}.argtypes = [{}]\n",
                func.name,
                py_argtypes(func)
            ));
            out.push_str(&format!(
                "    lib.{}.restype = {}\n",
                func.name,
                py_restype(func)
            ));
        }
    }
    out.push_str("    return lib\n\n\n");
    out.push_str("class WasmModule:\n");
    out.push_str("    \"\"\"Typed exports of one wasmtime instance.\"\"\"\n\n");
    out.push_str("    def __init__(self, store: object, instance: object) -> None:\n");
    out.push_str("        self._store = store\n");
    out.push_str("        self._exports = instance.exports(store)\n");
    out.push_str("        self._memory = self._exports[\"memory\"]\n\n");
    for func in exports() {
        push_py_wasm_method(&mut out, func);
    }
    out.push_str("    def read_bytes(self, ptr: int, length: int) -> bytes:\n");
    out.push_str("        if length <= 0:\n");
    out.push_str("            return b\"\"\n");
    out.push_str(
        "        data = self._memory.read(self._store, int(ptr), int(ptr) + int(length))\n",
    );
    out.push_str("        return bytes(data)\n\n");
    out.push_str("    def read_text(self, ptr: int, length: int) -> str:\n");
    out.push_str("        return self.read_bytes(ptr, length).decode(\"utf-8\", \"replace\")\n\n");
    out.push_str("    def failure_text(self) -> str:\n");
    out.push_str("        return self.read_text(self.jb_fail_ptr(), self.jb_fail_len())\n\n\n");
    out.push_str("def load_wasm(\n");
    out.push_str("    path: str,\n");
    out.push_str("    imports: JunebugImports,\n");
    out.push_str("    *,\n");
    out.push_str("    abi_major: int = JB_HOST_ABI_MAJOR,\n");
    out.push_str("    abi_minor: int = JB_HOST_ABI_MINOR,\n");
    out.push_str(") -> WasmModule:\n");
    out.push_str(
        "    \"\"\"Instantiate a module. wasmtime is imported here, not at module import.\"\"\"\n",
    );
    out.push_str("    jb_host_abi_check(abi_major, abi_minor)\n");
    out.push_str("    import wasmtime\n\n");
    out.push_str("    engine = wasmtime.Engine()\n");
    out.push_str("    store = wasmtime.Store(engine)\n");
    out.push_str("    linker = wasmtime.Linker(engine)\n");
    for func in imports() {
        push_py_define(&mut out, func);
    }
    out.push_str("    module = wasmtime.Module.from_file(engine, path)\n");
    out.push_str("    instance = linker.instantiate(store, module)\n");
    out.push_str("    return WasmModule(store, instance)\n");
    out
}

pub fn host_swift() -> String {
    let mut out = String::new();
    out.push_str("// Generated from the junebug host boundary.\n");
    out.push_str("// Pointers are host pointers on native targets and indexes into the\n");
    out.push_str("// exported linear memory on wasm32. Lengths are int32.\n");
    out.push_str("//\n");
    out.push_str("// The host implements imports. The module implements exports.\n");
    out.push_str("// Optional functions are present only when the program references them.\n\n");
    out.push_str("import Foundation\n\n");
    out.push_str(&format!(
        "public let JB_HOST_ABI_MAJOR: Int32 = {HOST_ABI_MAJOR}\n"
    ));
    out.push_str(&format!(
        "public let JB_HOST_ABI_MINOR: Int32 = {HOST_ABI_MINOR}\n\n"
    ));
    out.push_str("public struct JunebugAbiError: Error, CustomStringConvertible {\n");
    out.push_str("    public let major: Int32\n");
    out.push_str("    public let minor: Int32\n\n");
    out.push_str("    public var description: String {\n");
    out.push_str("        \"junebug host ABI \\(major).\\(minor) is not supported by contract \\(JB_HOST_ABI_MAJOR).\\(JB_HOST_ABI_MINOR)\"\n");
    out.push_str("    }\n");
    out.push_str("}\n\n");
    out.push_str("public func jb_host_abi_check(major: Int32, minor: Int32) throws {\n");
    out.push_str("    if major != JB_HOST_ABI_MAJOR || minor > JB_HOST_ABI_MINOR {\n");
    out.push_str("        throw JunebugAbiError(major: major, minor: minor)\n");
    out.push_str("    }\n");
    out.push_str("}\n\n");
    out.push_str("public enum JunebugBytes {\n");
    out.push_str(
        "    public static func string(_ bytes: UnsafePointer<UInt8>?, _ len: Int32) -> String {\n",
    );
    out.push_str("        guard let bytes, len > 0 else { return \"\" }\n");
    out.push_str("        let buf = UnsafeBufferPointer(start: bytes, count: Int(len))\n");
    out.push_str("        return String(decoding: buf, as: UTF8.self)\n");
    out.push_str("    }\n\n");
    out.push_str(
        "    public static func data(_ bytes: UnsafePointer<UInt8>?, _ len: Int32) -> Data {\n",
    );
    out.push_str("        guard let bytes, len > 0 else { return Data() }\n");
    out.push_str("        return Data(bytes: bytes, count: Int(len))\n");
    out.push_str("    }\n");
    out.push_str("}\n\n");
    out.push_str("public protocol JunebugHost: AnyObject {\n");
    for func in imports() {
        out.push_str("    /// ");
        out.push_str(func.doc);
        out.push('\n');
        out.push_str("    func ");
        out.push_str(&swift_protocol_method(func));
        out.push('\n');
    }
    out.push_str("}\n\n");
    out.push_str("public extension JunebugHost {\n");
    for func in imports() {
        if !func.optional {
            continue;
        }
        out.push_str("    func ");
        out.push_str(&swift_protocol_method(func));
        out.push_str(" {");
        if func.ret == Ty::I32 {
            out.push_str(" 1 ");
        } else {
            out.push(' ');
        }
        out.push_str("}\n");
    }
    out.push_str("}\n\n");
    out.push_str("public final class JunebugHostBox {\n");
    out.push_str("    public static var current: JunebugHost?\n\n");
    out.push_str("    public init(_ host: JunebugHost, major: Int32, minor: Int32) throws {\n");
    out.push_str("        try jb_host_abi_check(major: major, minor: minor)\n");
    out.push_str("        Self.current = host\n");
    out.push_str("    }\n");
    out.push_str("}\n\n");
    for func in imports() {
        push_swift_cdecl(&mut out, func);
    }
    for func in exports() {
        if func.optional {
            // Optional export. A strong @_silgen_name reference is an undefined
            // symbol, so a module that does not lower an event fails to link.
            // Weak linkage resolves to the module's symbol when it exists and
            // to a null address when it does not. Darwin C symbols carry a
            // leading underscore; ELF symbols do not. The thin-function cast is
            // the symbol address. A C convention cast of the Swift declaration
            // would be a thunk, which stays non-null even when jb_event is absent.
            push_swift_weak_symbol(&mut out, func);
            if func.name == "jb_event" {
                out.push('\n');
                out.push_str("private typealias JunebugEventC = @convention(c) (UnsafePointer<UInt8>?, Int32) -> Void\n");
                out.push_str("private typealias JunebugEventThin = @convention(thin) (UnsafePointer<UInt8>?, Int32) -> Void\n\n");
                out.push_str("@_optimize(none)\n");
                out.push_str("private func c_jb_event_address() -> UInt {\n");
                out.push_str("    unsafeBitCast(c_jb_event as JunebugEventThin, to: UInt.self)\n");
                out.push_str("}\n");
            }
            continue;
        }
        out.push_str("@_silgen_name(\"");
        out.push_str(func.name);
        out.push_str("\")\n");
        out.push_str("private func c_");
        out.push_str(func.name);
        out.push_str(&swift_c_signature(func));
        out.push('\n');
    }
    out.push('\n');
    out.push_str("public enum JunebugModule {\n");
    out.push_str("    public static func entry() -> Int32 { c_jb_entry() }\n");
    out.push_str("    public static func haltCode() -> Int32 { c_jb_halt_code_get() }\n");
    out.push_str("    public static func failureText() -> String {\n");
    out.push_str("        JunebugBytes.string(c_jb_fail_ptr(), c_jb_fail_len())\n");
    out.push_str("    }\n");
    out.push_str("    public static func send(_ data: Data) {\n");
    out.push_str("        let addr = c_jb_event_address()\n");
    out.push_str("        if addr == 0 { return }\n");
    out.push_str("        let event = unsafeBitCast(addr, to: JunebugEventC.self)\n");
    out.push_str("        data.withUnsafeBytes { raw in\n");
    out.push_str("            let ptr = raw.bindMemory(to: UInt8.self).baseAddress\n");
    out.push_str("            event(ptr, Int32(raw.count))\n");
    out.push_str("        }\n");
    out.push_str("    }\n");
    out.push_str("}\n\n");
    for handle in HANDLES {
        out.push_str("public struct ");
        out.push_str(handle.ts_name);
        out.push_str(": Hashable {\n");
        out.push_str("    public let id: String\n");
        out.push_str("    public init(_ id: String) { self.id = id }\n");
        out.push_str("}\n\n");
    }
    out
}

pub fn host_kotlin() -> String {
    let mut out = String::new();
    out.push_str("// Generated from the junebug host boundary.\n");
    out.push_str("// Pointers are host pointers on native targets and indexes into the\n");
    out.push_str("// exported linear memory on wasm32. Lengths are int32.\n");
    out.push_str("//\n");
    out.push_str("// The host implements imports. The module implements exports.\n");
    out.push_str("// Optional functions are present only when the program references them.\n\n");
    out.push_str(&format!(
        "const val JB_HOST_ABI_MAJOR: Int = {HOST_ABI_MAJOR}\n"
    ));
    out.push_str(&format!(
        "const val JB_HOST_ABI_MINOR: Int = {HOST_ABI_MINOR}\n\n"
    ));
    out.push_str("class JunebugAbiException(message: String) : IllegalStateException(message)\n\n");
    out.push_str("fun jb_host_abi_check(major: Int, minor: Int) {\n");
    out.push_str("    if (major != JB_HOST_ABI_MAJOR || minor > JB_HOST_ABI_MINOR) {\n");
    out.push_str("        throw JunebugAbiException(\n");
    out.push_str("            \"junebug host ABI $major.$minor is not supported by contract $JB_HOST_ABI_MAJOR.$JB_HOST_ABI_MINOR\"\n");
    out.push_str("        )\n");
    out.push_str("    }\n");
    out.push_str("}\n\n");
    out.push_str("fun ByteArray.asJunebugText(): String = decodeToString()\n\n");
    out.push_str("fun String.junebugBytes(): ByteArray = encodeToByteArray()\n\n");
    out.push_str("interface JunebugHost {\n");
    for func in imports() {
        out.push_str("    /** ");
        out.push_str(func.doc);
        out.push_str(" */\n");
        out.push_str("    fun ");
        out.push_str(&kotlin_interface_method(func));
        if func.optional {
            if func.ret == Ty::I32 {
                out.push_str(" = 1");
            } else {
                out.push_str(" {}");
            }
        }
        out.push('\n');
    }
    out.push_str("}\n\n");
    for handle in HANDLES {
        out.push_str("@JvmInline\n");
        out.push_str("value class ");
        out.push_str(handle.kt_name);
        out.push_str("(val id: String)\n\n");
    }
    out.push_str("object JunebugJni {\n");
    out.push_str("    @Volatile\n");
    out.push_str("    private var host: JunebugHost? = null\n\n");
    out.push_str("    fun attach(host: JunebugHost, major: Int, minor: Int) {\n");
    out.push_str("        jb_host_abi_check(major, minor)\n");
    out.push_str("        this.host = host\n");
    out.push_str("    }\n\n");
    out.push_str("    private fun bound(): JunebugHost {\n");
    out.push_str(
        "        return host ?: throw IllegalStateException(\"junebug host is not attached\")\n",
    );
    out.push_str("    }\n\n");
    out.push_str("    private fun copy(bytes: ByteArray, len: Int): ByteArray {\n");
    out.push_str("        if (len <= 0) return ByteArray(0)\n");
    out.push_str("        if (len >= bytes.size) return bytes\n");
    out.push_str("        return bytes.copyOf(len)\n");
    out.push_str("    }\n\n");
    for func in imports() {
        out.push_str("    /** JNI: ");
        out.push_str(&jni_symbol(func.name));
        out.push_str(" */\n");
        out.push_str("    @JvmStatic\n");
        out.push_str("    fun ");
        out.push_str(func.name);
        out.push_str("(bytes: ByteArray, len: Int)");
        if func.ret == Ty::I32 {
            out.push_str(": Int");
        }
        out.push_str(" {\n");
        match func.kind {
            Kind::Text => {
                out.push_str("        ");
                if func.ret == Ty::I32 {
                    out.push_str("return ");
                }
                out.push_str("bound().");
                out.push_str(func.name);
                out.push_str("(copy(bytes, len).asJunebugText())\n");
            }
            Kind::Fill => {
                // The host fills a buffer of exactly `len` bytes. Copy those
                // bytes into the caller's array on success. A nonzero status
                // leaves the caller unchanged.
                out.push_str("        val dest = if (len > 0) ByteArray(len) else ByteArray(0)\n");
                out.push_str("        val status = bound().");
                out.push_str(func.name);
                out.push_str("(dest)\n");
                out.push_str("        if (status == 0 && len > 0 && bytes.isNotEmpty()) {\n");
                out.push_str("            val n = if (len < bytes.size) len else bytes.size\n");
                out.push_str("            dest.copyInto(bytes, endIndex = n)\n");
                out.push_str("        }\n");
                out.push_str("        return status\n");
            }
            Kind::Bytes => {
                out.push_str("        bound().");
                out.push_str(func.name);
                out.push_str("(copy(bytes, len))\n");
            }
            Kind::Status | Kind::Ptr => {}
        }
        out.push_str("    }\n\n");
    }
    for func in exports() {
        out.push_str("    /** JNI: ");
        out.push_str(&jni_symbol(func.name));
        out.push_str(" */\n");
        out.push_str("    @JvmStatic\n");
        out.push_str("    external fun ");
        out.push_str(func.name);
        out.push('(');
        if !func.params.is_empty() {
            out.push_str("bytes: ByteArray, len: Int");
        }
        out.push(')');
        if func.ret == Ty::I32 || func.ret == Ty::Bytes {
            out.push_str(": ");
            out.push_str(if func.ret == Ty::Bytes { "Long" } else { "Int" });
        }
        out.push('\n');
    }
    out.push_str("}\n");
    out
}

fn push_abi_c(out: &mut String) {
    out.push_str(&format!("#define JB_HOST_ABI_MAJOR {HOST_ABI_MAJOR}\n"));
    out.push_str(&format!("#define JB_HOST_ABI_MINOR {HOST_ABI_MINOR}\n\n"));
}

fn push_abi_ts(out: &mut String) {
    out.push_str(&format!(
        "export const JB_HOST_ABI_MAJOR: {HOST_ABI_MAJOR};\n"
    ));
    out.push_str(&format!(
        "export const JB_HOST_ABI_MINOR: {HOST_ABI_MINOR};\n\n"
    ));
}

fn push_c_func(out: &mut String, func: &Func) {
    out.push_str("/* ");
    out.push_str(func.doc);
    out.push_str(" */\n");
    out.push_str(&c_decl(func));
    out.push_str(";\n\n");
}

fn push_ts_method(out: &mut String, func: &Func, indent: &str) {
    out.push_str(indent);
    out.push_str("/** ");
    out.push_str(func.doc);
    out.push_str(" */\n");
    out.push_str(indent);
    out.push_str(func.name);
    if func.optional {
        out.push('?');
    }
    out.push('(');
    out.push_str(&ts_params(func));
    out.push_str("): ");
    out.push_str(ts_ret(func.ret));
    out.push_str(";\n");
}

fn push_py_protocol(out: &mut String, func: &Func) {
    out.push_str("    def ");
    out.push_str(func.name);
    out.push_str("(self");
    for param in func.params {
        out.push_str(", ");
        out.push_str(py_param(param));
        out.push_str(": int");
    }
    out.push_str(") -> ");
    out.push_str(if func.ret == Ty::Void { "None" } else { "int" });
    out.push_str(":\n");
    out.push_str("        \"\"\"");
    out.push_str(func.doc);
    out.push_str("\"\"\"\n");
    out.push_str("        ...\n\n");
}

fn push_py_wasm_method(out: &mut String, func: &Func) {
    out.push_str("    def ");
    out.push_str(func.name);
    out.push_str("(self");
    for param in func.params {
        out.push_str(", ");
        out.push_str(py_param(param));
        out.push_str(": int");
    }
    out.push_str(") -> ");
    out.push_str(if func.ret == Ty::Void { "None" } else { "int" });
    out.push_str(":\n");
    out.push_str("        \"\"\"");
    out.push_str(func.doc);
    out.push_str("\"\"\"\n");
    if func.optional {
        out.push_str("        try:\n");
        out.push_str("            fn = self._exports[\"");
        out.push_str(func.name);
        out.push_str("\"]\n");
        out.push_str("        except (KeyError, AttributeError, TypeError):\n");
        out.push_str("            raise JunebugAbiError(\"");
        out.push_str(func.name);
        out.push_str(" is not exported\") from None\n");
    } else {
        out.push_str("        fn = self._exports[\"");
        out.push_str(func.name);
        out.push_str("\"]\n");
    }
    out.push_str("        result = fn(self._store");
    for param in func.params {
        out.push_str(", int(");
        out.push_str(py_param(param));
        out.push(')');
    }
    out.push_str(")\n");
    if func.ret == Ty::Void {
        out.push_str("        del result\n");
    } else {
        out.push_str("        return int(result)\n");
    }
    out.push('\n');
}

fn push_py_define(out: &mut String, func: &Func) {
    let indent = if func.optional {
        out.push_str("    if callable(getattr(imports, \"");
        out.push_str(func.name);
        out.push_str("\", None)):\n");
        "        "
    } else {
        "    "
    };
    out.push_str(indent);
    out.push_str("def _");
    out.push_str(func.name);
    out.push_str("(_caller: object");
    for param in func.params {
        out.push_str(", ");
        out.push_str(py_param(param));
        out.push_str(": int");
    }
    out.push_str(")");
    if func.ret == Ty::I32 {
        out.push_str(" -> int");
    } else {
        out.push_str(" -> None");
    }
    out.push_str(":\n");
    out.push_str(indent);
    out.push_str("    ");
    if func.ret == Ty::I32 {
        out.push_str("return int(");
    }
    out.push_str("imports.");
    out.push_str(func.name);
    out.push('(');
    for (i, param) in func.params.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str("int(");
        out.push_str(py_param(param));
        out.push(')');
    }
    out.push(')');
    if func.ret == Ty::I32 {
        out.push(')');
    }
    out.push('\n');
    out.push_str(indent);
    out.push_str("linker.define(\n");
    out.push_str(indent);
    out.push_str("    store,\n");
    out.push_str(indent);
    out.push_str("    \"jb\",\n");
    out.push_str(indent);
    out.push_str("    \"");
    out.push_str(func.name);
    out.push_str("\",\n");
    out.push_str(indent);
    out.push_str("    wasmtime.Func(\n");
    out.push_str(indent);
    out.push_str("        store,\n");
    out.push_str(indent);
    out.push_str("        wasmtime.FuncType([");
    for (i, _) in func.params.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str("wasmtime.ValType.i32()");
    }
    out.push_str("], [");
    if func.ret == Ty::I32 {
        out.push_str("wasmtime.ValType.i32()");
    }
    out.push_str("]),\n");
    out.push_str(indent);
    out.push_str("        _");
    out.push_str(func.name);
    out.push_str(",\n");
    out.push_str(indent);
    out.push_str("    ),\n");
    out.push_str(indent);
    out.push_str(")\n");
}

fn push_swift_weak_symbol(out: &mut String, func: &Func) {
    out.push_str("#if canImport(Darwin)\n");
    out.push_str(&format!("@_silgen_name(\"_{}\")\n", func.name));
    out.push_str("#else\n");
    out.push_str(&format!("@_silgen_name(\"{}\")\n", func.name));
    out.push_str("#endif\n");
    out.push_str("@_weakLinked\n");
    out.push_str("private func c_");
    out.push_str(func.name);
    out.push_str(&swift_c_signature(func));
    out.push('\n');
}

fn push_swift_cdecl(out: &mut String, func: &Func) {
    out.push_str("@_cdecl(\"");
    out.push_str(func.name);
    out.push_str("\")\n");
    out.push_str("public func ");
    out.push_str(func.name);
    out.push_str(&swift_c_signature(func));
    out.push_str(" {\n");
    match func.kind {
        Kind::Text => {
            out.push_str("    JunebugHostBox.current?.");
            out.push_str(func.name);
            out.push_str("(JunebugBytes.string(bytes, len))\n");
        }
        Kind::Bytes => {
            out.push_str("    JunebugHostBox.current?.");
            out.push_str(func.name);
            out.push_str("(JunebugBytes.data(bytes, len))\n");
        }
        Kind::Fill => {
            out.push_str("    guard let host = JunebugHostBox.current else { return 1 }\n");
            out.push_str("    guard let bytes, len > 0 else {\n");
            out.push_str("        return host.jb_random(UnsafeMutableRawBufferPointer(start: nil, count: 0))\n");
            out.push_str("    }\n");
            out.push_str(
                "    let buf = UnsafeMutableRawBufferPointer(start: bytes, count: Int(len))\n",
            );
            out.push_str("    return host.jb_random(buf)\n");
        }
        Kind::Status | Kind::Ptr => {}
    }
    out.push_str("}\n\n");
}

fn c_decl(func: &Func) -> String {
    let mut out = String::new();
    out.push_str(c_ret(func.ret));
    if !matches!(func.ret, Ty::Bytes | Ty::BytesMut) {
        out.push(' ');
    }
    out.push_str(func.name);
    out.push('(');
    if func.params.is_empty() {
        out.push_str("void");
    } else {
        for (i, param) in func.params.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&c_param(param));
        }
    }
    out.push(')');
    out
}

fn c_ret(ty: Ty) -> &'static str {
    match ty {
        Ty::Void => "void",
        Ty::I32 => "int32_t",
        Ty::Bytes => "const uint8_t *",
        Ty::BytesMut => "uint8_t *",
    }
}

fn c_param(param: &Param) -> String {
    match param.ty {
        Ty::I32 => format!("int32_t {}", param.c_name),
        Ty::Bytes => format!("const uint8_t *{}", param.c_name),
        Ty::BytesMut => format!("uint8_t *{}", param.c_name),
        Ty::Void => String::new(),
    }
}

fn ts_params(func: &Func) -> String {
    func.params
        .iter()
        .map(|param| format!("{}: number", param.ts_name))
        .collect::<Vec<_>>()
        .join(", ")
}

fn ts_ret(ty: Ty) -> &'static str {
    match ty {
        Ty::Void => "void",
        _ => "number",
    }
}

fn py_param(param: &Param) -> &'static str {
    if param.c_name == "len" {
        "length"
    } else {
        "ptr"
    }
}

fn py_fn_alias(func: &Func) -> String {
    format!("{}_fn", func.name)
}

fn py_cfunctype(func: &Func) -> String {
    let mut parts = Vec::new();
    parts.push(py_restype(func).to_string());
    for param in func.params {
        parts.push(py_c_ty(param.ty).to_string());
    }
    parts.join(", ")
}

fn py_argtypes(func: &Func) -> String {
    func.params
        .iter()
        .map(|param| py_c_ty(param.ty))
        .collect::<Vec<_>>()
        .join(", ")
}

fn py_restype(func: &Func) -> &'static str {
    match func.ret {
        Ty::Void => "None",
        Ty::I32 => "_c_i32",
        Ty::Bytes | Ty::BytesMut => "_c_bytes",
    }
}

fn py_c_ty(ty: Ty) -> &'static str {
    match ty {
        Ty::Void => "None",
        Ty::I32 => "_c_i32",
        Ty::Bytes | Ty::BytesMut => "_c_bytes",
    }
}

fn swift_protocol_method(func: &Func) -> String {
    match func.kind {
        Kind::Text => format!("{}(_ text: String)", func.name),
        Kind::Bytes => format!("{}(_ bytes: Data)", func.name),
        Kind::Fill => format!(
            "{}(_ bytes: UnsafeMutableRawBufferPointer) -> Int32",
            func.name
        ),
        Kind::Status | Kind::Ptr => func.name.to_string(),
    }
}

fn swift_c_signature(func: &Func) -> String {
    let params = if func.params.is_empty() {
        "()".to_string()
    } else {
        let mut parts = Vec::new();
        for param in func.params {
            let ty = match param.ty {
                Ty::Bytes => "UnsafePointer<UInt8>?",
                Ty::BytesMut => "UnsafeMutablePointer<UInt8>?",
                Ty::I32 => "Int32",
                Ty::Void => "Void",
            };
            parts.push(format!("_ {}: {}", param.c_name, ty));
        }
        format!("({})", parts.join(", "))
    };
    let ret = match func.ret {
        Ty::Void => String::new(),
        Ty::I32 => " -> Int32".to_string(),
        Ty::Bytes | Ty::BytesMut => " -> UnsafePointer<UInt8>?".to_string(),
    };
    format!("{params}{ret}")
}

fn kotlin_interface_method(func: &Func) -> String {
    match func.kind {
        Kind::Text => format!("{}(text: String)", func.name),
        Kind::Bytes | Kind::Fill => {
            let ret = if func.ret == Ty::I32 { ": Int" } else { "" };
            format!("{}(bytes: ByteArray){ret}", func.name)
        }
        Kind::Status | Kind::Ptr => func.name.to_string(),
    }
}

fn jni_symbol(name: &str) -> String {
    format!("Java_JunebugJni_{}", name.replace('_', "_1"))
}

fn imports() -> impl Iterator<Item = &'static Func> {
    FUNCS.iter().filter(|func| func.side == Side::Import)
}

fn exports() -> impl Iterator<Item = &'static Func> {
    FUNCS.iter().filter(|func| func.side == Side::Export)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Import,
    Export,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ty {
    Void,
    I32,
    Bytes,
    BytesMut,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Text,
    Bytes,
    Fill,
    Status,
    Ptr,
}

struct Param {
    c_name: &'static str,
    ts_name: &'static str,
    ty: Ty,
}

struct Func {
    name: &'static str,
    side: Side,
    optional: bool,
    params: &'static [Param],
    ret: Ty,
    kind: Kind,
    doc: &'static str,
}

struct Handle {
    c_struct: &'static str,
    c_typedef: &'static str,
    ts_name: &'static str,
    brand: &'static str,
    py_name: &'static str,
    kt_name: &'static str,
}

const PTR_LEN: &[Param] = &[
    Param {
        c_name: "bytes",
        ts_name: "ptr",
        ty: Ty::Bytes,
    },
    Param {
        c_name: "len",
        ts_name: "len",
        ty: Ty::I32,
    },
];

const MUT_PTR_LEN: &[Param] = &[
    Param {
        c_name: "bytes",
        ts_name: "ptr",
        ty: Ty::BytesMut,
    },
    Param {
        c_name: "len",
        ts_name: "len",
        ty: Ty::I32,
    },
];

const NO_PARAMS: &[Param] = &[];

const FUNCS: &[Func] = &[
    Func {
        name: "jb_print",
        side: Side::Import,
        optional: false,
        params: PTR_LEN,
        ret: Ty::Void,
        kind: Kind::Text,
        doc: "Bytes are the printed text, including the trailing newline.",
    },
    Func {
        name: "jb_panic",
        side: Side::Import,
        optional: false,
        params: PTR_LEN,
        ret: Ty::Void,
        kind: Kind::Text,
        doc: "One JSON panic line, including the trailing newline.",
    },
    Func {
        name: "jb_state",
        side: Side::Import,
        optional: true,
        params: PTR_LEN,
        ret: Ty::Void,
        kind: Kind::Bytes,
        doc: "Present only for a state module. Byte 0 is format version 1. The rest is compact UTF-8 JSON of the typed State. Copy the bytes before this call returns.",
    },
    Func {
        name: "jb_random",
        side: Side::Import,
        optional: true,
        params: MUT_PTR_LEN,
        ret: Ty::I32,
        kind: Kind::Fill,
        doc: "Present only when the module uses crypto. Fill len bytes at ptr. Return 0, or nonzero if the host has no bytes.",
    },
    Func {
        name: "jb_entry",
        side: Side::Export,
        optional: false,
        params: NO_PARAMS,
        ret: Ty::I32,
        kind: Kind::Status,
        doc: "Returns 0, 1 for a failure from main, or does not return on panic.",
    },
    Func {
        name: "jb_fail_ptr",
        side: Side::Export,
        optional: false,
        params: NO_PARAMS,
        ret: Ty::Bytes,
        kind: Kind::Ptr,
        doc: "Pointer to the failure description when jb_entry returns 1.",
    },
    Func {
        name: "jb_fail_len",
        side: Side::Export,
        optional: false,
        params: NO_PARAMS,
        ret: Ty::I32,
        kind: Kind::Status,
        doc: "Length of the failure description when jb_entry returns 1.",
    },
    Func {
        name: "jb_halt_code_get",
        side: Side::Export,
        optional: false,
        params: NO_PARAMS,
        ret: Ty::I32,
        kind: Kind::Status,
        doc: "70 after a panic import, 71 after an internal runtime fault.",
    },
    Func {
        name: "jb_event",
        side: Side::Export,
        optional: true,
        params: PTR_LEN,
        ret: Ty::Void,
        kind: Kind::Bytes,
        doc: "Present only when the module lowers an event. The bytes are one self-describing action. The module copies every byte or traps. It does not truncate.",
    },
    Func {
        name: "jb_event_buf_ptr",
        side: Side::Export,
        optional: true,
        params: NO_PARAMS,
        ret: Ty::Bytes,
        kind: Kind::Ptr,
        doc: "Present only beside jb_event. Guest pointer where the host writes the event envelope.",
    },
    Func {
        name: "jb_event_buf_cap",
        side: Side::Export,
        optional: true,
        params: NO_PARAMS,
        ret: Ty::I32,
        kind: Kind::Status,
        doc: "Present only beside jb_event. Exact capacity in bytes. A longer jb_event traps. The module does not truncate.",
    },
];

const HANDLES: &[Handle] = &[
    Handle {
        c_struct: "jb_signing_key",
        c_typedef: "jb_signing_key_handle",
        ts_name: "SigningKeyHandle",
        brand: "SigningKey",
        py_name: "SigningKeyHandle",
        kt_name: "SigningKeyHandle",
    },
    Handle {
        c_struct: "jb_decapsulation_key",
        c_typedef: "jb_decapsulation_key_handle",
        ts_name: "DecapsulationKeyHandle",
        brand: "DecapsulationKey",
        py_name: "DecapsulationKeyHandle",
        kt_name: "DecapsulationKeyHandle",
    },
    Handle {
        c_struct: "jb_secret_bytes",
        c_typedef: "jb_secret_bytes_handle",
        ts_name: "SecretBytesHandle",
        brand: "SecretBytes",
        py_name: "SecretBytesHandle",
        kt_name: "SecretBytesHandle",
    },
];
