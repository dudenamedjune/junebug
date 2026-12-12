/* Rust's wasm32-wasip1 standard library calls these pthread TLS entry
 * points. wasi-sdk builds that do not ship them (the non-threads libc in
 * wasi-sdk 24) still have to link a program that uses the crypto archive.
 * The definitions are weak, so a libc that already provides strong copies
 * is the one that runs.
 *
 * Single-threaded WASI keeps one value per key. Destructors are not run.
 */

typedef unsigned jb_pthread_key_t;

enum { JB_TLS_KEYS = 128 };

static void *jb_tls_values[JB_TLS_KEYS];
static unsigned jb_tls_next = 1;

__attribute__((weak)) int pthread_key_create(jb_pthread_key_t *key, void (*dtor)(void *)) {
    (void)dtor;
    if (jb_tls_next >= JB_TLS_KEYS) {
        return 1;
    }
    if (key) {
        *key = jb_tls_next;
    }
    jb_tls_values[jb_tls_next] = 0;
    jb_tls_next += 1;
    return 0;
}

__attribute__((weak)) int pthread_setspecific(jb_pthread_key_t key, const void *value) {
    if (key == 0 || key >= JB_TLS_KEYS) {
        return 1;
    }
    jb_tls_values[key] = (void *)value;
    return 0;
}

__attribute__((weak)) void *pthread_getspecific(jb_pthread_key_t key) {
    if (key == 0 || key >= JB_TLS_KEYS) {
        return 0;
    }
    return jb_tls_values[key];
}

__attribute__((weak)) int pthread_key_delete(jb_pthread_key_t key) {
    if (key == 0 || key >= JB_TLS_KEYS) {
        return 1;
    }
    jb_tls_values[key] = 0;
    return 0;
}
