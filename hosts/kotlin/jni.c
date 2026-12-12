/* JNI downcalls for the emitted JunebugJni external methods.
 * Symbols match kotlinc output for object JunebugJni in the default package:
 * Java_JunebugJni_jb_1entry and the other jb_* exports.
 *
 * The native runtime defines jb_fail_ptr as int32_t (a truncated address).
 * The declaration here matches that object file. The C contract header says
 * const uint8_t *. This shim zero-extends the 32-bit return into jlong.
 */
#include <jni.h>
#include <stdint.h>

extern int32_t jb_entry(void);
extern int32_t jb_fail_ptr(void);
extern int32_t jb_fail_len(void);
extern int32_t jb_halt_code_get(void);

JNIEXPORT jint JNICALL Java_JunebugJni_jb_1entry(JNIEnv *env, jclass cls) {
    (void)env;
    (void)cls;
    return jb_entry();
}

JNIEXPORT jlong JNICALL Java_JunebugJni_jb_1fail_1ptr(JNIEnv *env, jclass cls) {
    (void)env;
    (void)cls;
    return (jlong)(uint32_t)jb_fail_ptr();
}

JNIEXPORT jint JNICALL Java_JunebugJni_jb_1fail_1len(JNIEnv *env, jclass cls) {
    (void)env;
    (void)cls;
    return jb_fail_len();
}

JNIEXPORT jint JNICALL Java_JunebugJni_jb_1halt_1code_1get(JNIEnv *env, jclass cls) {
    (void)env;
    (void)cls;
    return jb_halt_code_get();
}

JNIEXPORT void JNICALL Java_JunebugJni_jb_1event(JNIEnv *env, jclass cls, jbyteArray bytes, jint len) {
    (void)env;
    (void)cls;
    (void)bytes;
    (void)len;
}
