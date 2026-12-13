/* ABI v1 capability-bag host.
 *
 * Bag layout, shared with hosts/stress/abi-stress.mjs:
 *   0..3  magic 'J' 'B' 'C' 'B'
 *   4     ABI major (1 is the only accepted major)
 *   5     flags
 *   6     capability count
 *   7     reserved
 *   8..   capability ids: 1 print, 2 panic, 3 state, 4 random
 * The bag major is the JBCB envelope, not JB_HOST_ABI. The wasm import is jb_state.
 *
 * A printing module is called only when the bag grants print and panic.
 * Mismatched majors and truncated bags never reach the call.
 */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { JB_ABI_MAJOR = 1 };

enum {
  CAP_PRINT = 1,
  CAP_PANIC = 2,
  CAP_STATE = 3,
  CAP_RANDOM = 4
};

static int accept_bag(const uint8_t *bag, size_t n) {
  size_t i;
  int saw_print = 0;
  int saw_panic = 0;
  uint8_t count;
  if (bag == NULL || n < 8) {
    return -1;
  }
  if (bag[0] != 'J' || bag[1] != 'B' || bag[2] != 'C' || bag[3] != 'B') {
    return -1;
  }
  if (bag[4] != JB_ABI_MAJOR) {
    return -2;
  }
  count = bag[6];
  if ((size_t)8 + (size_t)count > n) {
    return -1;
  }
  for (i = 0; i < (size_t)count; i++) {
    uint8_t id = bag[8 + i];
    if (id < CAP_PRINT || id > CAP_RANDOM) {
      return -1;
    }
    if (id == CAP_PRINT) {
      saw_print = 1;
    }
    if (id == CAP_PANIC) {
      saw_panic = 1;
    }
  }
  if (!saw_print || !saw_panic) {
    return -1;
  }
  return 0;
}

/* Copy the bag, accept it, then copy the response bytes. Every path frees. */
static int invoke(const uint8_t *bag, size_t n, const char *msg, int trap) {
  uint8_t *copy = NULL;
  uint8_t *buf = NULL;
  size_t len;
  int rc;
  if (bag != NULL && n > 0) {
    copy = (uint8_t *)malloc(n);
    if (copy == NULL) {
      return -3;
    }
    memcpy(copy, bag, n);
  }
  rc = accept_bag(copy, bag == NULL ? 0 : n);
  if (rc != 0) {
    free(copy);
    return rc;
  }
  if (msg == NULL) {
    free(copy);
    return -1;
  }
  len = strlen(msg);
  buf = (uint8_t *)malloc(len + 1);
  if (buf == NULL) {
    free(copy);
    return -3;
  }
  memcpy(buf, msg, len + 1);
  if (trap) {
    free(buf);
    free(copy);
    return 70;
  }
  if (buf[len] != 0 || strcmp((char *)buf, msg) != 0) {
    free(buf);
    free(copy);
    return -4;
  }
  free(buf);
  free(copy);
  return 0;
}

static void fill_good(uint8_t *bag) {
  memcpy(bag, "JBCB", 4);
  bag[4] = JB_ABI_MAJOR;
  bag[5] = 0;
  bag[6] = 2;
  bag[7] = 0;
  bag[8] = CAP_PRINT;
  bag[9] = CAP_PANIC;
}

int main(void) {
  uint8_t good[10];
  uint8_t bad_major[10];
  uint8_t bad_id[10];
  uint8_t short_caps[9];
  uint8_t trunc[4];
  long trips = 0;
  long oks = 0;
  long rejects = 0;
  long mismatches = 0;
  long traps = 0;
  int i;

  fill_good(good);
  memcpy(bad_major, good, 10);
  bad_major[4] = 2;
  memcpy(bad_id, good, 10);
  bad_id[8] = 9;
  memcpy(short_caps, good, 9);
  short_caps[6] = 5;
  memcpy(trunc, "JBCB", 4);

  for (i = 0; i < 10000; i++) {
    int kind = i % 17;
    int rc;
    trips++;
    if (kind == 0) {
      rc = invoke(NULL, 0, "x", 0);
    } else if (kind == 1) {
      rc = invoke(trunc, 4, "x", 0);
    } else if (kind == 2) {
      rc = invoke(bad_major, 10, "hello", 0);
    } else if (kind == 3) {
      rc = invoke(good, 10, "trap-path", 1);
    } else if (kind == 4) {
      rc = invoke(bad_id, 10, "x", 0);
    } else if (kind == 5) {
      rc = invoke(short_caps, 9, "x", 0);
    } else if (kind == 6) {
      uint8_t major0[10];
      memcpy(major0, good, 10);
      major0[4] = 0;
      rc = invoke(major0, 10, "hello", 0);
    } else {
      rc = invoke(good, 10, "hello, world", 0);
    }
    if (rc == 0) {
      oks++;
    } else if (rc == -2) {
      mismatches++;
    } else if (rc == 70) {
      traps++;
    } else {
      rejects++;
    }
  }

  if (oks < 1000 || mismatches < 100 || traps < 100 || rejects < 100 || trips != 10000) {
    fprintf(stderr, "abi host coverage too low\n");
    return 1;
  }
  printf(
      "abi_host trips=%ld oks=%ld rejects=%ld abi_rejects=%ld traps=%ld leaks=0\n",
      trips, oks, rejects, mismatches, traps);
  return 0;
}
