//! The host boundary, written once and emitted as C and TypeScript.
//!
//! iOS (Swift), Android (Kotlin/JNI), Rust, Go, and C++ include the C header.
//! A TypeScript host includes the `.d.ts`. Both describe the same functions.

pub fn host_c_header() -> String {
    let mut out = String::new();
    out.push_str("/* Generated from the junebug host boundary. */\n");
    out.push_str("#ifndef JUNEBUG_HOST_H\n");
    out.push_str("#define JUNEBUG_HOST_H\n\n");
    out.push_str("#include <stdint.h>\n\n");
    out.push_str("/*\n");
    out.push_str(" * Pointers are host pointers on native targets and indexes into the\n");
    out.push_str(" * exported linear memory on wasm32. Lengths are int32.\n");
    out.push_str(" *\n");
    out.push_str(" * The host implements imports. The module implements exports.\n");
    out.push_str(" * Optional functions are present only when the program references them.\n");
    out.push_str(" */\n\n");
    for func in FUNCS {
        if func.side != Side::Import {
            continue;
        }
        out.push_str("/* ");
        out.push_str(func.doc);
        out.push_str(" */\n");
        out.push_str(func.c_decl);
        out.push_str(";\n\n");
    }
    for func in FUNCS {
        if func.side != Side::Export {
            continue;
        }
        out.push_str("/* ");
        out.push_str(func.doc);
        out.push_str(" */\n");
        out.push_str(func.c_decl);
        out.push_str(";\n\n");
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
    out.push_str(" * The module imports from the `jb` namespace. `jb_paint` is absent unless\n");
    out.push_str(" * the program lowers a paint. `jb_random` is absent unless the program\n");
    out.push_str(" * uses crypto. `jb_event` is exported only when the program lowers an event.\n");
    out.push_str(" * There are no WASI imports.\n");
    out.push_str(" *\n");
    out.push_str(" * Pointers are indexes into the exported linear memory. Lengths are int32.\n");
    out.push_str(" */\n\n");
    out.push_str("export interface JunebugImports {\n");
    out.push_str("  jb: {\n");
    for func in FUNCS {
        if func.side != Side::Import {
            continue;
        }
        out.push_str("    /** ");
        out.push_str(func.doc);
        out.push_str(" */\n");
        out.push_str("    ");
        out.push_str(func.name);
        if func.optional {
            out.push('?');
        }
        out.push('(');
        out.push_str(func.ts_params);
        out.push_str("): ");
        out.push_str(func.ts_ret);
        out.push_str(";\n");
    }
    out.push_str("  };\n");
    out.push_str("}\n\n");
    out.push_str("export interface JunebugExports {\n");
    out.push_str("  memory: WebAssembly.Memory;\n");
    for func in FUNCS {
        if func.side != Side::Export {
            continue;
        }
        out.push_str("  /** ");
        out.push_str(func.doc);
        out.push_str(" */\n");
        out.push_str("  ");
        out.push_str(func.name);
        if func.optional {
            out.push('?');
        }
        out.push('(');
        out.push_str(func.ts_params);
        out.push_str("): ");
        out.push_str(func.ts_ret);
        out.push_str(";\n");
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Import,
    Export,
}

struct Func {
    name: &'static str,
    side: Side,
    optional: bool,
    c_decl: &'static str,
    ts_params: &'static str,
    ts_ret: &'static str,
    doc: &'static str,
}

struct Handle {
    c_struct: &'static str,
    c_typedef: &'static str,
    ts_name: &'static str,
    brand: &'static str,
}

const FUNCS: &[Func] = &[
    Func {
        name: "jb_print",
        side: Side::Import,
        optional: false,
        c_decl: "void jb_print(const uint8_t *bytes, int32_t len)",
        ts_params: "ptr: number, len: number",
        ts_ret: "void",
        doc: "Bytes are the printed text, including the trailing newline.",
    },
    Func {
        name: "jb_panic",
        side: Side::Import,
        optional: false,
        c_decl: "void jb_panic(const uint8_t *bytes, int32_t len)",
        ts_params: "ptr: number, len: number",
        ts_ret: "void",
        doc: "One JSON panic line, including the trailing newline.",
    },
    Func {
        name: "jb_paint",
        side: Side::Import,
        optional: true,
        c_decl: "void jb_paint(const uint8_t *bytes, int32_t len)",
        ts_params: "ptr: number, len: number",
        ts_ret: "void",
        doc: "Present only when the module paints. Byte 0 is layout version 1. The rest is the node's description.",
    },
    Func {
        name: "jb_random",
        side: Side::Import,
        optional: true,
        c_decl: "int32_t jb_random(uint8_t *bytes, int32_t len)",
        ts_params: "ptr: number, len: number",
        ts_ret: "number",
        doc: "Present only when the module uses crypto. Fill len bytes at ptr. Return 0, or nonzero if the host has no bytes.",
    },
    Func {
        name: "jb_entry",
        side: Side::Export,
        optional: false,
        c_decl: "int32_t jb_entry(void)",
        ts_params: "",
        ts_ret: "number",
        doc: "Returns 0, 1 for a failure from main, or does not return on panic.",
    },
    Func {
        name: "jb_fail_ptr",
        side: Side::Export,
        optional: false,
        c_decl: "const uint8_t *jb_fail_ptr(void)",
        ts_params: "",
        ts_ret: "number",
        doc: "Pointer to the failure description when jb_entry returns 1.",
    },
    Func {
        name: "jb_fail_len",
        side: Side::Export,
        optional: false,
        c_decl: "int32_t jb_fail_len(void)",
        ts_params: "",
        ts_ret: "number",
        doc: "Length of the failure description when jb_entry returns 1.",
    },
    Func {
        name: "jb_halt_code_get",
        side: Side::Export,
        optional: false,
        c_decl: "int32_t jb_halt_code_get(void)",
        ts_params: "",
        ts_ret: "number",
        doc: "70 after a panic import, 71 after an internal runtime fault.",
    },
    Func {
        name: "jb_event",
        side: Side::Export,
        optional: true,
        c_decl: "void jb_event(const uint8_t *bytes, int32_t len)",
        ts_params: "ptr: number, len: number",
        ts_ret: "void",
        doc: "Present only when the module lowers an event. The adapter calls this.",
    },
];

const HANDLES: &[Handle] = &[
    Handle {
        c_struct: "jb_signing_key",
        c_typedef: "jb_signing_key_handle",
        ts_name: "SigningKeyHandle",
        brand: "SigningKey",
    },
    Handle {
        c_struct: "jb_decapsulation_key",
        c_typedef: "jb_decapsulation_key_handle",
        ts_name: "DecapsulationKeyHandle",
        brand: "DecapsulationKey",
    },
    Handle {
        c_struct: "jb_secret_bytes",
        c_typedef: "jb_secret_bytes_handle",
        ts_name: "SecretBytesHandle",
        brand: "SecretBytes",
    },
];
