/**
 * Hand-written boundary for a junebug `wasm32-unknown-unknown` module.
 *
 * The module imports from the `jb` namespace. `jb_paint` is absent unless
 * the program lowers a paint. `jb_event` is exported only when the program
 * lowers an event. There are no WASI imports.
 *
 * Pointers are indexes into the exported linear memory. Lengths are int32.
 */

export interface JunebugImports {
  jb: {
    /** Bytes are the printed text, including the trailing newline. */
    jb_print(ptr: number, len: number): void;
    /** One JSON panic line, including the trailing newline. */
    jb_panic(ptr: number, len: number): void;
    /**
     * Present only when the module paints.
     * Byte 0 is layout version 1. The rest is the node's description.
     */
    jb_paint?(ptr: number, len: number): void;
  };
}

export interface JunebugExports {
  memory: WebAssembly.Memory;
  /** Returns 0, 1 for a failure from main, or does not return on panic. */
  jb_entry(): number;
  /** Pointer to the failure description when `jb_entry` returns 1. */
  jb_fail_ptr(): number;
  jb_fail_len(): number;
  /** 70 after a panic import, 71 after an internal runtime fault. */
  jb_halt_code_get(): number;
  /** Present only when the module lowers an event. The adapter calls this. */
  jb_event?(ptr: number, len: number): void;
}

/** A vault handle. The bytes stay in the host. */
export type SigningKeyHandle = string & { readonly __brand: "SigningKey" };
export type DecapsulationKeyHandle = string & { readonly __brand: "DecapsulationKey" };
export type SecretBytesHandle = string & { readonly __brand: "SecretBytes" };
