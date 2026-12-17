/**
 * Generated from the junebug host boundary.
 *
 * The module imports from the `jb` namespace. `jb_state` is absent unless
 * the program is a state module. `jb_view` is absent unless the program
 * has a view. `jb_random` is absent unless the program uses crypto.
 * `jb_event` is exported only by a state module.
 * That module also exports `jb_event_buf_ptr` and `jb_event_buf_cap`.
 * There are no WASI imports.
 *
 * Pointers are indexes into the exported linear memory. Lengths are int32.
 *
 * jb_host_abi_check throws when major differs from JB_HOST_ABI_MAJOR or
 * minor is newer than JB_HOST_ABI_MINOR. Call it before the first import
 * or export.
 */

export const JB_HOST_ABI_MAJOR: 2;
export const JB_HOST_ABI_MINOR: 1;

/**
 * Fail fast. Throw when `major` is not JB_HOST_ABI_MAJOR or `minor` is
 * greater than JB_HOST_ABI_MINOR.
 */
export function jb_host_abi_check(major: number, minor: number): void;

export interface JunebugImports {
  jb: {
    /** Bytes are the printed text, including the trailing newline. */
    jb_print(ptr: number, len: number): void;
    /** One JSON panic line, including the trailing newline. */
    jb_panic(ptr: number, len: number): void;
    /** Present only for a state module. Byte 0 is format version 1. The rest is compact UTF-8 JSON of the typed State. Copy the bytes before this call returns. */
    jb_state?(ptr: number, len: number): void;
    /** Present only when the module uses crypto. Fill len bytes at ptr. Return 0, or nonzero if the host has no bytes. */
    jb_random?(ptr: number, len: number): number;
    /** Present only when a state module lowers a view. Byte 0 is format version 1. Bytes 1..5 are the little-endian schema byte length. The schema JSON and the typed view JSON follow. Copy the bytes before this call returns. */
    jb_view?(ptr: number, len: number): void;
  };
}

export interface JunebugExports {
  memory: WebAssembly.Memory;
  /** Returns 0, 1 for a failure from main, or does not return on panic. */
  jb_entry(): number;
  /** Pointer to the failure description when jb_entry returns 1. */
  jb_fail_ptr(): number;
  /** Length of the failure description when jb_entry returns 1. */
  jb_fail_len(): number;
  /** 70 after a panic import, 71 after an internal runtime fault. */
  jb_halt_code_get(): number;
  /** Present only when the module lowers an event. The bytes are one self-describing action. The module copies every byte or traps. It does not truncate. */
  jb_event?(ptr: number, len: number): void;
  /** Present only beside jb_event. Guest pointer where the host writes the event envelope. */
  jb_event_buf_ptr?(): number;
  /** Present only beside jb_event. Exact capacity in bytes. A longer jb_event traps. The module does not truncate. */
  jb_event_buf_cap?(): number;
}

/** A vault handle. The bytes stay in the host. */
export type SigningKeyHandle = string & { readonly __brand: "SigningKey" };
export type DecapsulationKeyHandle = string & { readonly __brand: "DecapsulationKey" };
export type SecretBytesHandle = string & { readonly __brand: "SecretBytes" };
