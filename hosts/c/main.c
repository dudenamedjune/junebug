/* C99 host for a native junebug artifact.
 * Compiles against the emitted tools/codegen/proof/junebug-host.h.
 * The host implements the import side of that header and calls jb_entry.
 */
#include "junebug-host.h"

#include <stdio.h>

void jb_print(const uint8_t *bytes, int32_t len) {
  if (bytes != NULL && len > 0) {
    size_t n = (size_t)len;
    if (fwrite(bytes, 1, n, stdout) != n) {
      return;
    }
    fflush(stdout);
  }
}

void jb_panic(const uint8_t *bytes, int32_t len) {
  if (bytes != NULL && len > 0) {
    size_t n = (size_t)len;
    if (fwrite(bytes, 1, n, stderr) != n) {
      return;
    }
    fflush(stderr);
  }
}

void jb_paint(const uint8_t *bytes, int32_t len) {
  (void)bytes;
  (void)len;
}

int32_t jb_random(uint8_t *bytes, int32_t len) {
  (void)bytes;
  (void)len;
  /* Native crypto reads the operating system. This is the wasm import. */
  return 1;
}

int main(void) {
  return jb_entry();
}
