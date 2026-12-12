/* Generated from the junebug host boundary. */
#ifndef JUNEBUG_HOST_H
#define JUNEBUG_HOST_H

#include <stdint.h>

/*
 * Pointers are host pointers on native targets and indexes into the
 * exported linear memory on wasm32. Lengths are int32.
 *
 * The host implements imports. The module implements exports.
 * Optional functions are present only when the program references them.
 */

/* Bytes are the printed text, including the trailing newline. */
void jb_print(const uint8_t *bytes, int32_t len);

/* One JSON panic line, including the trailing newline. */
void jb_panic(const uint8_t *bytes, int32_t len);

/* Present only when the module paints. Byte 0 is layout version 1. The rest is the node's description. */
void jb_paint(const uint8_t *bytes, int32_t len);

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

/* Present only when the module lowers an event. The adapter calls this. */
void jb_event(const uint8_t *bytes, int32_t len);

/* Vault handles. The secret bytes stay in the host. */
typedef struct jb_signing_key jb_signing_key;
typedef jb_signing_key *jb_signing_key_handle;
typedef struct jb_decapsulation_key jb_decapsulation_key;
typedef jb_decapsulation_key *jb_decapsulation_key_handle;
typedef struct jb_secret_bytes jb_secret_bytes;
typedef jb_secret_bytes *jb_secret_bytes_handle;

#endif /* JUNEBUG_HOST_H */
