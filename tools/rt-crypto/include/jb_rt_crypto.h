#ifndef JB_RT_CRYPTO_H
#define JB_RT_CRYPTO_H

/* C ABI of libjb_rt_crypto. Callers own every buffer.
 * Secret outputs are wiped with jb_crypto_wipe.
 *
 * Status: 0 ok, 1 rejected, 2 bad length, 3 null pointer, 4 bad kind,
 * 5 internal (a panic was caught and did not unwind into the caller).
 * Overlapping output ranges are status 2 and are not written.
 * jb_crypto_verify returns 1 or 0, or -1 on a null pointer.
 * jb_fill_random panics if the operating system returns no bytes.
 * Every other entry point returns 5 instead of unwinding.
 *
 * KEM kind: 0 ML-KEM-768, 1 ML-KEM-1024.
 * Signer kind: 0 ML-DSA-65, 1 ML-DSA-87, 2 SLH-DSA-SHAKE-256s.
 *
 * On wasm32-unknown-unknown, jb_fill_random imports jb_random(out, len) -> i32.
 * A non-zero jb_random means the host returned no bytes.
 */

#include <stddef.h>
#include <stdint.h>

#define JB_CRYPTO_OK 0
#define JB_CRYPTO_REJECTED 1
#define JB_CRYPTO_BAD_LENGTH 2
#define JB_CRYPTO_NULL 3
#define JB_CRYPTO_BAD_KIND 4
#define JB_CRYPTO_INTERNAL 5

#define JB_KEM_ML_KEM_768 0u
#define JB_KEM_ML_KEM_1024 1u
#define JB_SIGNER_ML_DSA_65 0u
#define JB_SIGNER_ML_DSA_87 1u
#define JB_SIGNER_SLH_DSA_SHAKE_256S 2u

#define JB_AEAD_KEY 32u
#define JB_AEAD_NONCE 24u
#define JB_AEAD_TAG 16u
#define JB_AEAD_OVERHEAD 40u
#define JB_DIGEST 32u

#define JB_ML_KEM_768_EK 1184u
#define JB_ML_KEM_768_DK 2400u
#define JB_ML_KEM_768_CT 1088u
#define JB_ML_KEM_1024_EK 1568u
#define JB_ML_KEM_1024_DK 3168u
#define JB_ML_KEM_1024_CT 1568u
#define JB_SHARED 32u

#define JB_ML_DSA_65_VK 1952u
#define JB_ML_DSA_65_SK 4032u
#define JB_ML_DSA_65_SIG 3309u
#define JB_ML_DSA_87_VK 2592u
#define JB_ML_DSA_87_SK 4896u
#define JB_ML_DSA_87_SIG 4627u
#define JB_SLH_DSA_SHAKE_256S_VK 64u
#define JB_SLH_DSA_SHAKE_256S_SK 128u
#define JB_SLH_DSA_SHAKE_256S_SIG 29792u

int32_t jb_fill_random(uint8_t *out, size_t len);
int32_t jb_crypto_random(uint8_t *out, size_t len);
void jb_crypto_wipe(uint8_t *buf, size_t len);
int32_t jb_secret_eq(const uint8_t *a, size_t a_len, const uint8_t *b, size_t b_len);

int32_t jb_crypto_seal(const uint8_t *key, size_t key_len, const uint8_t *plain,
                       size_t plain_len, uint8_t *out, size_t out_cap, size_t *out_len);
int32_t jb_crypto_open(const uint8_t *key, size_t key_len, const uint8_t *boxed,
                       size_t boxed_len, uint8_t *out, size_t out_cap, size_t *out_len);

int32_t jb_crypto_kem_keygen(uint32_t kind, uint8_t *ek_out, size_t ek_cap, size_t *ek_len,
                             uint8_t *dk_out, size_t dk_cap, size_t *dk_len);
int32_t jb_crypto_encapsulate(uint32_t kind, const uint8_t *ek, size_t ek_len, uint8_t *ct_out,
                              size_t ct_cap, size_t *ct_len, uint8_t *ss_out, size_t ss_cap,
                              size_t *ss_len);
int32_t jb_crypto_decapsulate(uint32_t kind, const uint8_t *dk, size_t dk_len, const uint8_t *ct,
                              size_t ct_len, uint8_t *ss_out, size_t ss_cap, size_t *ss_len);

int32_t jb_crypto_signer_keygen(uint32_t kind, uint8_t *vk_out, size_t vk_cap, size_t *vk_len,
                                uint8_t *sk_out, size_t sk_cap, size_t *sk_len);
int32_t jb_crypto_sign(uint32_t kind, const uint8_t *sk, size_t sk_len, const uint8_t *msg,
                       size_t msg_len, uint8_t *sig_out, size_t sig_cap, size_t *sig_len);
int32_t jb_crypto_verify(uint32_t kind, const uint8_t *vk, size_t vk_len, const uint8_t *msg,
                         size_t msg_len, const uint8_t *sig, size_t sig_len);

int32_t jb_crypto_hash(const uint8_t *body, size_t body_len, uint8_t *out, size_t out_cap,
                       size_t *out_len);
int32_t jb_crypto_sha3(const uint8_t *body, size_t body_len, uint8_t *out, size_t out_cap,
                       size_t *out_len);
int32_t jb_crypto_shake(const uint8_t *body, size_t body_len, uint8_t *out, size_t out_cap,
                        size_t *out_len);
int32_t jb_crypto_derive(const uint8_t *secret, size_t secret_len, const uint8_t *salt,
                         size_t salt_len, const uint8_t *info, size_t info_len, uint8_t *out,
                         size_t out_cap, size_t *out_len);

/* Self-check. Returns 0 when ML-DSA-65 and XChaCha20-Poly1305 round-trip
 * and a flipped signature and tag are rejected. */
int32_t jb_crypto_prove(void);

#endif
