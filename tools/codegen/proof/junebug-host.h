/* Generated from the junebug host boundary. */
#ifndef JUNEBUG_HOST_H
#define JUNEBUG_HOST_H

#include <stdint.h>

#define JB_HOST_ABI_MAJOR 2
#define JB_HOST_ABI_MINOR 1

/*
 * Pointers are host pointers on native targets and indexes into the
 * exported linear memory on wasm32. Lengths are int32.
 *
 * The host implements imports. The module implements exports.
 * Optional functions are present only when the program supports them:
 * jb_state, jb_schema, jb_effects, jb_random, jb_event, and jb_restore.
 *
 * jb_host_abi_check returns 0 when major matches and minor is not newer
 * than this contract. Nonzero means stop: the ABI does not match.
 */

static inline int jb_host_abi_check(int32_t major, int32_t minor) {
    if (major != JB_HOST_ABI_MAJOR || minor > JB_HOST_ABI_MINOR) {
        return 1;
    }
    return 0;
}

/* Bytes are the printed text, including the trailing newline. */
void jb_print(const uint8_t *bytes, int32_t len);

/* One JSON panic line, including the trailing newline. */
void jb_panic(const uint8_t *bytes, int32_t len);

/* Present only for a state module. Byte 0 is format version 1. The rest is compact UTF-8 JSON of the typed State. Copy the bytes before this call returns. */
void jb_state(const uint8_t *bytes, int32_t len);

/* Present for state modules. Byte 0 is format version 1. The rest is the compact UTF-8 JSON contract for the module types. */
void jb_schema(const uint8_t *bytes, int32_t len);

/* Present when the module defines request. Byte 0 is format version 1. The rest is a compact UTF-8 JSON array of effects. */
void jb_effects(const uint8_t *bytes, int32_t len);

/* Present only when the module uses crypto. Fill len bytes at ptr. Return 0, or nonzero if the host has no bytes. */
int32_t jb_random(uint8_t *bytes, int32_t len);

/* Returns 0, 1 for a failure from main, or does not return on panic. */
int32_t jb_entry(void);

/* Pointer to the failure description when jb_entry returns 1. */
const uint8_t *jb_fail_ptr(void);

/* Length of the failure description when jb_entry returns 1. */
int32_t jb_fail_len(void);

/* 70 after a panic import, 71 after an internal runtime fault. */
int32_t jb_halt_code_get(void);

/* Present only when the module lowers an event. The bytes are one self-describing action. The module copies every byte or traps. It does not truncate. */
void jb_event(const uint8_t *bytes, int32_t len);

/* Present for state modules. Input bytes are [0x01, state JSON]. Replaces retained state and emits jb_state (and jb_effects when present). */
void jb_restore(const uint8_t *bytes, int32_t len);

/* Present only beside jb_event. Guest pointer where the host writes the event envelope. */
const uint8_t *jb_event_buf_ptr(void);

/* Present only beside jb_event. Exact capacity in bytes. A longer jb_event traps. The module does not truncate. */
int32_t jb_event_buf_cap(void);

/* Vault handles. The secret bytes stay in the host. */
typedef struct jb_signing_key jb_signing_key;
typedef jb_signing_key *jb_signing_key_handle;
typedef struct jb_decapsulation_key jb_decapsulation_key;
typedef jb_decapsulation_key *jb_decapsulation_key_handle;
typedef struct jb_secret_bytes jb_secret_bytes;
typedef jb_secret_bytes *jb_secret_bytes_handle;

#endif /* JUNEBUG_HOST_H */
