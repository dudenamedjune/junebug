/* Runtime linked with the emitted LLVM IR.
 *
 * Values are a tag plus an i64 payload. Pointers are stored in that payload.
 * Every allocation is a chunk in one arena. jb_rt_shutdown frees the chunks
 * on a hosted target and resets the bump pointer on freestanding wasm32.
 *
 * jb_val matches `%jb.val = type { i32, i64 }` in the emitted LLVM IR.
 *
 * -DJB_FREESTANDING is wasm32-unknown-unknown: no WASI, no libc.
 * Imports are jb.jb_print and jb.jb_panic. jb.jb_paint is imported only
 * with -DJB_LINK_PAINT. jb_event, jb_event_buf_ptr, and jb_event_buf_cap
 * are exported only with -DJB_LINK_EVENT. -DJB_HAS_SCREEN keeps screen
 * state outside the scratch bump.
 */

#include <stddef.h>
#include <stdint.h>
#ifdef JB_FREESTANDING
void *memcpy(void *dst, const void *src, size_t n);
void *memmove(void *dst, const void *src, size_t n);
void *memset(void *dst, int c, size_t n);
int memcmp(const void *a, const void *b, size_t n);
size_t strlen(const char *s);
#else
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#endif
#include "showf.c"

enum {
  JB_NOTHING = 0,
  JB_INT = 1,
  JB_FLOAT = 2,
  JB_BOOL = 3,
  JB_TEXT = 4,
  JB_LIST = 5,
  JB_MAP = 6,
  JB_SET = 7,
  JB_RECORD = 8,
  JB_OR = 9,
  JB_FUNC = 10,
  JB_ENUM = 11
};

typedef struct {
  int32_t tag;
  int64_t payload;
} jb_val;

typedef struct {
  int64_t len;
  char *bytes;
} jb_text;

typedef struct {
  int64_t len;
  int64_t cap;
  jb_val *data;
} jb_seq;

typedef struct {
  int32_t n;
  jb_val *fields;
} jb_rec;

typedef struct {
  int32_t kind; /* 0 nothing, 1 success, 2 failure */
  jb_val payload;
} jb_or;

typedef struct {
  int32_t tag;
  int32_t n;
  jb_val *fields;
} jb_enum;

typedef void (*jb_fn)(jb_val *out, jb_val *args, int32_t argc);

#ifdef JB_FREESTANDING
__attribute__((import_module("jb"), import_name("jb_print"))) void
jb_host_print(const void *p, int32_t n);
__attribute__((import_module("jb"), import_name("jb_panic"))) void
jb_host_panic(const void *p, int32_t n);

void *memcpy(void *dst, const void *src, size_t n) {
  unsigned char *d = dst;
  const unsigned char *s = src;
  for (size_t i = 0; i < n; i++) {
    d[i] = s[i];
  }
  return dst;
}

void *memmove(void *dst, const void *src, size_t n) {
  unsigned char *d = dst;
  const unsigned char *s = src;
  if (d == s || n == 0) {
    return dst;
  }
  if ((uintptr_t)d < (uintptr_t)s) {
    for (size_t i = 0; i < n; i++) {
      d[i] = s[i];
    }
  } else {
    for (size_t i = n; i > 0; i--) {
      d[i - 1] = s[i - 1];
    }
  }
  return dst;
}

void *memset(void *dst, int c, size_t n) {
  unsigned char *d = dst;
  for (size_t i = 0; i < n; i++) {
    d[i] = (unsigned char)c;
  }
  return dst;
}

int memcmp(const void *a, const void *b, size_t n) {
  const unsigned char *x = a;
  const unsigned char *y = b;
  for (size_t i = 0; i < n; i++) {
    if (x[i] != y[i]) {
      return x[i] < y[i] ? -1 : 1;
    }
  }
  return 0;
}

size_t strlen(const char *s) {
  size_t n = 0;
  while (s[n]) {
    n++;
  }
  return n;
}
#endif

static int32_t jb_halt_code;
static const char *jb_fail_bytes;
static int32_t jb_fail_len_v;

int32_t jb_fail_ptr(void) { return (int32_t)(uintptr_t)jb_fail_bytes; }

int32_t jb_fail_len(void) { return jb_fail_len_v; }

int32_t jb_halt_code_get(void) { return jb_halt_code; }

static void jb_halt(int code) __attribute__((noreturn));
static void jb_halt(int code) {
#ifdef JB_FREESTANDING
  (void)code;
  __builtin_trap();
#else
  exit(code);
#endif
}

static void bad(const char *msg) {
  jb_halt_code = 71;
#ifdef JB_FREESTANDING
  jb_host_panic(msg, (int32_t)strlen(msg));
#else
  fprintf(stderr, "jb-rt: %s\n", msg);
#endif
  jb_halt(71);
}

typedef struct jb_hdr {
  struct jb_hdr *next;
  void *raw;
  size_t size;
  uint64_t force_align;
} jb_hdr;

static jb_hdr *jb_chunks;

#ifdef JB_FREESTANDING
extern unsigned char __heap_base;
static uintptr_t jb_bump;

static void *raw_alloc(size_t n) {
  if (jb_bump == 0) {
    jb_bump = ((uintptr_t)&__heap_base + 7u) & ~(uintptr_t)7;
  }
  n = (n + 7u) & ~(size_t)7;
  uintptr_t end = (uintptr_t)__builtin_wasm_memory_size(0) << 16;
  if (jb_bump + n > end) {
    size_t pages = (size_t)((jb_bump + n - end + 65535u) >> 16);
    if (pages == 0) {
      pages = 1;
    }
    if (__builtin_wasm_memory_grow(0, pages) == (size_t)-1) {
      bad("out of memory");
    }
  }
  void *p = (void *)jb_bump;
  jb_bump += n;
  return p;
}
#else
static void *raw_alloc(size_t n) {
  void *p = malloc(n ? n : 1);
  if (!p) {
    bad("out of memory");
  }
  return p;
}
#endif

static void *xalloc(size_t n) {
  if (n == 0) {
    n = 1;
  }
  unsigned char *raw = raw_alloc(sizeof(jb_hdr) + n + 16);
  uintptr_t user = ((uintptr_t)raw + sizeof(jb_hdr) + 7u) & ~(uintptr_t)7;
  jb_hdr *h = (jb_hdr *)(user - sizeof(jb_hdr));
  h->next = jb_chunks;
  h->raw = raw;
  h->size = n;
  h->force_align = 0;
  jb_chunks = h;
  return (void *)user;
}

static void *xrealloc(void *p, size_t n) {
  if (!p) {
    return xalloc(n);
  }
  if (n == 0) {
    n = 1;
  }
  jb_hdr *h = (jb_hdr *)((unsigned char *)p - sizeof(jb_hdr));
  if (n <= h->size) {
    return p;
  }
  void *q = xalloc(n);
  memcpy(q, p, h->size);
  return q;
}

/* Set by jb_rt_screen_retain. Event-driven screens keep their state in
 * side arenas, not in this bump. */
static int jb_screen_live;

static void jb_scratch_reset(void) {
#ifndef JB_FREESTANDING
  jb_hdr *c = jb_chunks;
  while (c) {
    jb_hdr *next = c->next;
    void *raw = c->raw;
    free(raw);
    c = next;
  }
#endif
  jb_chunks = 0;
#ifdef JB_FREESTANDING
  jb_bump = 0;
#endif
}

void jb_rt_scratch_reset(void) { jb_scratch_reset(); }

void jb_rt_shutdown(void) {
#ifdef JB_FREESTANDING
  /* The host always provides both imports. A module that never panics
     still names jb_panic so the trap line has somewhere to go. */
  static volatile int jb_keep;
  if (jb_keep) {
    jb_host_print("", 0);
    jb_host_panic("", 0);
  }
#endif
  if (jb_screen_live) {
    /* Drop per-paint and per-event scratch only. jb_screen_state stays. */
    jb_scratch_reset();
    return;
  }
  jb_scratch_reset();
}

static jb_text *text_ptr(jb_val v) {
  if (v.tag != JB_TEXT || v.payload == 0) {
    bad("expected text");
  }
  return (jb_text *)(uintptr_t)v.payload;
}

static jb_seq *seq_ptr(jb_val v, int32_t tag, const char *what) {
  if (v.tag != tag || v.payload == 0) {
    bad(what);
  }
  return (jb_seq *)(uintptr_t)v.payload;
}

static jb_rec *rec_ptr(jb_val v) {
  if (v.tag != JB_RECORD || v.payload == 0) {
    bad("expected record");
  }
  return (jb_rec *)(uintptr_t)v.payload;
}

static jb_or *or_ptr(jb_val v) {
  if (v.tag != JB_OR || v.payload == 0) {
    bad("expected or");
  }
  return (jb_or *)(uintptr_t)v.payload;
}

static jb_fn fn_ptr(jb_val v) {
  if (v.tag != JB_FUNC || v.payload == 0) {
    bad("expected function");
  }
  return (jb_fn)(uintptr_t)v.payload;
}

static jb_val tagged(int32_t tag, int64_t payload) {
  jb_val v;
  v.tag = tag;
  v.payload = payload;
  return v;
}

static jb_val ptr_val(int32_t tag, void *p) {
  return tagged(tag, (int64_t)(uintptr_t)p);
}

static jb_text *text_new(const char *bytes, int64_t len) {
  if (len < 0) {
    bad("negative text");
  }
  jb_text *t = xalloc(sizeof(jb_text));
  char *b = xalloc((size_t)len + 1);
  if (len > 0) {
    memcpy(b, bytes, (size_t)len);
  }
  b[len] = 0;
  t->len = len;
  t->bytes = b;
  return t;
}

static jb_val text_val(jb_text *t) { return ptr_val(JB_TEXT, t); }

static jb_seq *seq_new(void) {
  jb_seq *s = xalloc(sizeof(jb_seq));
  s->len = 0;
  s->cap = 0;
  s->data = NULL;
  return s;
}

static void seq_push(jb_seq *s, jb_val item) {
  if (s->len == s->cap) {
    int64_t cap = s->cap == 0 ? 4 : s->cap * 2;
    s->data = xrealloc(s->data, (size_t)cap * sizeof(jb_val));
    s->cap = cap;
  }
  s->data[s->len++] = item;
}

static jb_seq *seq_clone(const jb_seq *src) {
  jb_seq *d = seq_new();
  for (int64_t i = 0; i < src->len; i++) {
    seq_push(d, src->data[i]);
  }
  return d;
}

static void map_append(jb_seq *m, jb_val key, jb_val val) {
  if (m->len == m->cap) {
    int64_t cap = m->cap == 0 ? 4 : m->cap * 2;
    m->data = xrealloc(m->data, (size_t)cap * 2 * sizeof(jb_val));
    m->cap = cap;
  }
  m->data[2 * m->len] = key;
  m->data[2 * m->len + 1] = val;
  m->len++;
}

static jb_seq *map_clone(const jb_seq *src) {
  jb_seq *d = seq_new();
  for (int64_t i = 0; i < src->len; i++) {
    map_append(d, src->data[2 * i], src->data[2 * i + 1]);
  }
  return d;
}

static double bits_to_f64(int64_t bits) {
  double d;
  uint64_t u = (uint64_t)bits;
  memcpy(&d, &u, sizeof d);
  return d;
}

static int jb_nan_bits(uint64_t u) {
  return (u & 0x7fffffffffffffffULL) > 0x7ff0000000000000ULL;
}

static int jb_inf_bits(uint64_t u) {
  return (u & 0x7fffffffffffffffULL) == 0x7ff0000000000000ULL;
}

static int jb_fmt_i64(char *buf, size_t n, int64_t v) {
  if (n < 2) {
    return 0;
  }
  if (v == 0) {
    buf[0] = '0';
    buf[1] = 0;
    return 1;
  }
  int neg = v < 0;
  uint64_t u;
  if (v == INT64_MIN) {
    u = (uint64_t)1 << 63;
  } else if (neg) {
    u = (uint64_t)(-v);
  } else {
    u = (uint64_t)v;
  }
  char tmp[24];
  int i = 0;
  while (u) {
    tmp[i++] = (char)('0' + (u % 10));
    u /= 10;
  }
  int k = 0;
  if (neg) {
    buf[k++] = '-';
  }
  while (i > 0 && (size_t)k + 1 < n) {
    buf[k++] = tmp[--i];
  }
  buf[k] = 0;
  return k;
}

static void jb_fmt_u32(char *buf, int32_t v) {
  if (v < 0) {
    v = 0;
  }
  char tmp[16];
  int i = 0;
  uint32_t u = (uint32_t)v;
  if (u == 0) {
    buf[0] = '0';
    buf[1] = 0;
    return;
  }
  while (u) {
    tmp[i++] = (char)('0' + (u % 10));
    u /= 10;
  }
  int k = 0;
  while (i > 0) {
    buf[k++] = tmp[--i];
  }
  buf[k] = 0;
}

static int jb_eq(jb_val a, jb_val b);

static int64_t map_find(const jb_seq *m, jb_val key) {
  for (int64_t i = 0; i < m->len; i++) {
    if (jb_eq(m->data[2 * i], key)) {
      return i;
    }
  }
  return -1;
}

static int jb_eq(jb_val a, jb_val b) {
  if (a.tag != b.tag) {
    return 0;
  }
  switch (a.tag) {
  case JB_NOTHING:
    return 1;
  case JB_INT:
  case JB_BOOL:
  case JB_FUNC:
    return a.payload == b.payload;
  case JB_FLOAT: {
    if (jb_nan_bits((uint64_t)a.payload) || jb_nan_bits((uint64_t)b.payload)) {
      return 0;
    }
    double x = bits_to_f64(a.payload);
    double y = bits_to_f64(b.payload);
    return x == y;
  }
  case JB_TEXT: {
    jb_text *x = text_ptr(a);
    jb_text *y = text_ptr(b);
    return x->len == y->len && memcmp(x->bytes, y->bytes, (size_t)x->len) == 0;
  }
  case JB_LIST:
  case JB_SET: {
    jb_seq *x = seq_ptr(a, a.tag, "seq");
    jb_seq *y = seq_ptr(b, b.tag, "seq");
    if (a.tag == JB_LIST) {
      if (x->len != y->len) {
        return 0;
      }
      for (int64_t i = 0; i < x->len; i++) {
        if (!jb_eq(x->data[i], y->data[i])) {
          return 0;
        }
      }
      return 1;
    }
    if (x->len != y->len) {
      return 0;
    }
    for (int64_t i = 0; i < x->len; i++) {
      int found = 0;
      for (int64_t j = 0; j < y->len; j++) {
        if (jb_eq(x->data[i], y->data[j])) {
          found = 1;
          break;
        }
      }
      if (!found) {
        return 0;
      }
    }
    return 1;
  }
  case JB_MAP: {
    jb_seq *x = seq_ptr(a, JB_MAP, "map");
    jb_seq *y = seq_ptr(b, JB_MAP, "map");
    if (x->len != y->len) {
      return 0;
    }
    for (int64_t i = 0; i < x->len; i++) {
      int64_t j = map_find(y, x->data[2 * i]);
      if (j < 0 || !jb_eq(x->data[2 * i + 1], y->data[2 * j + 1])) {
        return 0;
      }
    }
    return 1;
  }
  case JB_RECORD: {
    jb_rec *x = rec_ptr(a);
    jb_rec *y = rec_ptr(b);
    if (x->n != y->n) {
      return 0;
    }
    for (int32_t i = 0; i < x->n; i++) {
      if (!jb_eq(x->fields[i], y->fields[i])) {
        return 0;
      }
    }
    return 1;
  }
  case JB_OR: {
    jb_or *x = or_ptr(a);
    jb_or *y = or_ptr(b);
    if (x->kind != y->kind) {
      return 0;
    }
    if (x->kind == 0) {
      return 1;
    }
    return jb_eq(x->payload, y->payload);
  }
  case JB_ENUM: {
    jb_enum *x = (jb_enum *)(uintptr_t)a.payload;
    jb_enum *y = (jb_enum *)(uintptr_t)b.payload;
    if (!x || !y || x->tag != y->tag || x->n != y->n) {
      return 0;
    }
    for (int32_t i = 0; i < x->n; i++) {
      if (!jb_eq(x->fields[i], y->fields[i])) {
        return 0;
      }
    }
    return 1;
  }
  default:
    return 0;
  }
}

/* Ordered compare for sortedBy. Equal keys stay in insertion order. */
static int jb_cmp(jb_val a, jb_val b) {
  if (a.tag != b.tag) {
    return a.tag < b.tag ? -1 : 1;
  }
  switch (a.tag) {
  case JB_INT:
  case JB_BOOL:
    if (a.payload < b.payload) {
      return -1;
    }
    if (a.payload > b.payload) {
      return 1;
    }
    return 0;
  case JB_FLOAT: {
    if (jb_nan_bits((uint64_t)a.payload) || jb_nan_bits((uint64_t)b.payload)) {
      return 0;
    }
    double x = bits_to_f64(a.payload);
    double y = bits_to_f64(b.payload);
    if (x < y) {
      return -1;
    }
    if (x > y) {
      return 1;
    }
    return 0;
  }
  case JB_TEXT: {
    jb_text *x = text_ptr(a);
    jb_text *y = text_ptr(b);
    int64_t n = x->len < y->len ? x->len : y->len;
    int c = n == 0 ? 0 : memcmp(x->bytes, y->bytes, (size_t)n);
    if (c < 0) {
      return -1;
    }
    if (c > 0) {
      return 1;
    }
    if (x->len < y->len) {
      return -1;
    }
    if (x->len > y->len) {
      return 1;
    }
    return 0;
  }
  default:
    if (jb_eq(a, b)) {
      return 0;
    }
    return a.payload < b.payload ? -1 : 1;
  }
}

int32_t jb_rt_cmp(jb_val *a, jb_val *b) {
  jb_val av = *a;
  jb_val bv = *b;
  return jb_cmp(av, bv);
}

typedef struct {
  char *p;
  size_t n;
  size_t cap;
} JbBuf;

static void jb_buf_add(JbBuf *b, const char *s, size_t n) {
  if (b->n + n + 1 > b->cap) {
    size_t cap = b->cap ? b->cap * 2 : 64;
    while (b->n + n + 1 > cap) {
      cap *= 2;
    }
    char *q = xalloc(cap);
    if (b->n && b->p) {
      memcpy(q, b->p, b->n);
    }
    b->p = q;
    b->cap = cap;
  }
  if (n && s) {
    memcpy(b->p + b->n, s, n);
  }
  b->n += n;
  b->p[b->n] = 0;
}

static void jb_add_str(JbBuf *b, const char *s) { jb_buf_add(b, s, strlen(s)); }

static void jb_add_esc(JbBuf *b, const char *s, size_t n) {
  static const char hex[] = "0123456789abcdef";
  for (size_t i = 0; i < n; i++) {
    unsigned char c = (unsigned char)s[i];
    if (c == '"' || c == '\\') {
      char tmp[2];
      tmp[0] = '\\';
      tmp[1] = (char)c;
      jb_buf_add(b, tmp, 2);
    } else if (c == '\n') {
      jb_buf_add(b, "\\n", 2);
    } else if (c < 0x20) {
      char tmp[6];
      tmp[0] = '\\';
      tmp[1] = 'u';
      tmp[2] = '0';
      tmp[3] = '0';
      tmp[4] = hex[c >> 4];
      tmp[5] = hex[c & 0xf];
      jb_buf_add(b, tmp, 6);
    } else {
      char ch = (char)c;
      jb_buf_add(b, &ch, 1);
    }
  }
}

static void jb_write_out(const void *p, size_t n) {
  if (n == 0 || !p) {
    return;
  }
#ifdef JB_FREESTANDING
  if (n > 0x7fffffff) {
    n = 0x7fffffff;
  }
  jb_host_print(p, (int32_t)n);
#else
  fwrite(p, 1, n, stdout);
  fflush(stdout);
#endif
}

static void jb_write_err(const void *p, size_t n) {
  if (!p) {
    return;
  }
#ifdef JB_FREESTANDING
  jb_host_panic(p, (int32_t)n);
#else
  if (n) {
    fwrite(p, 1, n, stderr);
  }
  fflush(stderr);
#endif
}

static const char *panic_sentence(int32_t code) {
  switch (code) {
  case 5001:
    return "integer overflow";
  case 5002:
    return "index out of range";
  case 5003:
    return "division by zero";
  default:
    return "panic";
  }
}

static void write_panic(int32_t code, const char *file, int32_t line, int32_t col,
                        const char *msg, int64_t msg_len) __attribute__((noreturn));

static void write_panic(int32_t code, const char *file, int32_t line, int32_t col,
                        const char *msg, int64_t msg_len) {
  JbBuf b;
  b.p = 0;
  b.n = 0;
  b.cap = 0;
  char codebuf[8];
  int c = code;
  if (c < 0) {
    c = 0;
  }
  if (c > 9999) {
    c = 9999;
  }
  codebuf[0] = 'J';
  codebuf[1] = 'B';
  codebuf[2] = (char)('0' + (c / 1000) % 10);
  codebuf[3] = (char)('0' + (c / 100) % 10);
  codebuf[4] = (char)('0' + (c / 10) % 10);
  codebuf[5] = (char)('0' + c % 10);
  codebuf[6] = 0;
  jb_add_str(&b, "{\"code\":\"");
  jb_add_esc(&b, codebuf, 6);
  jb_add_str(&b, "\",\"severity\":\"panic\",\"file\":\"");
  jb_add_esc(&b, file ? file : "", file ? strlen(file) : 0);
  jb_add_str(&b, "\",\"line\":");
  char num[16];
  jb_fmt_u32(num, line);
  jb_add_str(&b, num);
  jb_add_str(&b, ",\"end_line\":");
  jb_fmt_u32(num, line);
  jb_add_str(&b, num);
  jb_add_str(&b, ",\"col\":");
  jb_fmt_u32(num, col);
  jb_add_str(&b, num);
  jb_add_str(&b, ",\"message\":\"");
  jb_add_esc(&b, msg ? msg : "", msg_len < 0 ? 0 : (size_t)msg_len);
  jb_add_str(&b, "\"}\n");
  jb_halt_code = 70;
  jb_write_err(b.p, b.n);
  jb_rt_shutdown();
  jb_halt(70);
}

void jb_rt_panic(int32_t code, const char *file, int32_t line, int32_t col) {
  const char *msg = panic_sentence(code);
  write_panic(code, file, line, col, msg, (int64_t)strlen(msg));
}

void jb_rt_panic_msg(const char *file, int32_t line, int32_t col, jb_val *msg) {
  jb_val mv = *msg;
  if (mv.tag == JB_TEXT) {
    jb_text *t = text_ptr(mv);
    write_panic(5000, file, line, col, t->bytes, t->len);
  }
  write_panic(5000, file, line, col, "panic", 5);
}

static void show_f(char *buf, size_t n, double v) {
  uint64_t bits = 0;
  memcpy(&bits, &v, sizeof bits);
  jb_format_float(buf, n, bits);
}

static jb_text *show_text(jb_val v);

static jb_text *show_text(jb_val v) {
  char buf[128];
  switch (v.tag) {
  case JB_INT:
    jb_fmt_i64(buf, sizeof buf, (int64_t)v.payload);
    return text_new(buf, (int64_t)strlen(buf));
  case JB_BOOL:
    return text_new(v.payload ? "true" : "false", v.payload ? 4 : 5);
  case JB_FLOAT: {
    char *wide = xalloc(1400);
    show_f(wide, 1400, bits_to_f64(v.payload));
    return text_new(wide, (int64_t)strlen(wide));
  }
  case JB_TEXT:
    return text_ptr(v);
  case JB_NOTHING:
    return text_new("nothing", 7);
  case JB_LIST: {
    jb_seq *xs = seq_ptr(v, JB_LIST, "list");
    size_t cap = 2;
    char *acc = xalloc(cap);
    size_t len = 0;
    acc[len++] = '[';
    for (int64_t i = 0; i < xs->len; i++) {
      if (i > 0) {
        const char *sep = ", ";
        size_t sl = 2;
        if (len + sl + 1 >= cap) {
          cap = (len + sl + 16) * 2;
          acc = xrealloc(acc, cap);
        }
        memcpy(acc + len, sep, sl);
        len += sl;
      }
      jb_text *part = show_text(xs->data[i]);
      if (len + (size_t)part->len + 2 >= cap) {
        cap = (len + (size_t)part->len + 16) * 2;
        acc = xrealloc(acc, cap);
      }
      memcpy(acc + len, part->bytes, (size_t)part->len);
      len += (size_t)part->len;
    }
    acc[len++] = ']';
    acc[len] = 0;
    return text_new(acc, (int64_t)len);
  }
  default:
    return text_new("value", 5);
  }
}

void jb_rt_show(jb_val *out, jb_val *v) {
  jb_val src = *v;
  *out = text_val(show_text(src));
}

void jb_rt_print(jb_val *v) {
  jb_val src = *v;
  jb_text *t = src.tag == JB_TEXT ? text_ptr(src) : show_text(src);
  if (t->len > 0) {
    jb_write_out(t->bytes, (size_t)t->len);
  }
  jb_write_out("\n", 1);
}

void jb_rt_text_concat(jb_val *out, jb_val *a, jb_val *b) {
  jb_text *x = text_ptr(*a);
  jb_text *y = text_ptr(*b);
  int64_t n = x->len + y->len;
  char *buf = xalloc((size_t)n + 1);
  if (x->len > 0) {
    memcpy(buf, x->bytes, (size_t)x->len);
  }
  if (y->len > 0) {
    memcpy(buf + x->len, y->bytes, (size_t)y->len);
  }
  buf[n] = 0;
  jb_text *t = xalloc(sizeof(jb_text));
  t->len = n;
  t->bytes = buf;
  *out = text_val(t);
}

static int is_ws(unsigned char c) {
  return c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\v' || c == '\f';
}

void jb_rt_text_words(jb_val *out, jb_val *text) {
  jb_text *t = text_ptr(*text);
  jb_seq *xs = seq_new();
  int64_t i = 0;
  while (i < t->len) {
    while (i < t->len && is_ws((unsigned char)t->bytes[i])) {
      i++;
    }
    int64_t start = i;
    while (i < t->len && !is_ws((unsigned char)t->bytes[i])) {
      i++;
    }
    if (i > start) {
      seq_push(xs, text_val(text_new(t->bytes + start, i - start)));
    }
  }
  *out = ptr_val(JB_LIST, xs);
}

void jb_rt_list_empty(jb_val *out) { *out = ptr_val(JB_LIST, seq_new()); }

void jb_rt_list_push(jb_val *out, jb_val *list, jb_val *item) {
  jb_val lv = *list;
  jb_val iv = *item;
  jb_seq *src = seq_ptr(lv, JB_LIST, "list");
  jb_seq *dst = seq_clone(src);
  seq_push(dst, iv);
  *out = ptr_val(JB_LIST, dst);
}

void jb_rt_list_concat(jb_val *out, jb_val *a, jb_val *b) {
  jb_seq *x = seq_ptr(*a, JB_LIST, "list");
  jb_seq *y = seq_ptr(*b, JB_LIST, "list");
  jb_seq *dst = seq_clone(x);
  for (int64_t i = 0; i < y->len; i++) {
    seq_push(dst, y->data[i]);
  }
  *out = ptr_val(JB_LIST, dst);
}

void jb_rt_list_len(jb_val *out, jb_val *list) {
  jb_seq *xs = seq_ptr(*list, JB_LIST, "list");
  *out = tagged(JB_INT, xs->len);
}

void jb_rt_list_get(jb_val *out, jb_val *list, jb_val *index, const char *file, int32_t line,
                    int32_t col) {
  jb_val lv = *list;
  jb_val iv = *index;
  jb_seq *xs = seq_ptr(lv, JB_LIST, "list");
  int64_t i = iv.payload;
  if (iv.tag != JB_INT || i < 0 || i >= xs->len) {
    jb_rt_panic(5002, file, line, col);
  }
  *out = xs->data[i];
}

void jb_rt_list_join(jb_val *out, jb_val *list, jb_val *sep) {
  jb_seq *xs = seq_ptr(*list, JB_LIST, "list");
  jb_text *sp = text_ptr(*sep);
  if (xs->len == 0) {
    *out = text_val(text_new("", 0));
    return;
  }
  int64_t total = 0;
  for (int64_t i = 0; i < xs->len; i++) {
    total += text_ptr(xs->data[i])->len;
  }
  total += sp->len * (xs->len - 1);
  char *buf = xalloc((size_t)total + 1);
  int64_t at = 0;
  for (int64_t i = 0; i < xs->len; i++) {
    if (i > 0 && sp->len > 0) {
      memcpy(buf + at, sp->bytes, (size_t)sp->len);
      at += sp->len;
    }
    jb_text *part = text_ptr(xs->data[i]);
    if (part->len > 0) {
      memcpy(buf + at, part->bytes, (size_t)part->len);
      at += part->len;
    }
  }
  buf[at] = 0;
  jb_text *t = xalloc(sizeof(jb_text));
  t->len = at;
  t->bytes = buf;
  *out = text_val(t);
}

void jb_rt_list_reduce(jb_val *out, jb_val *list, jb_val *start, jb_val *func) {
  jb_val lv = *list;
  jb_val acc = *start;
  jb_fn f = fn_ptr(*func);
  jb_seq *xs = seq_ptr(lv, JB_LIST, "list");
  for (int64_t i = 0; i < xs->len; i++) {
    jb_val args[2];
    args[0] = acc;
    args[1] = xs->data[i];
    f(&acc, args, 2);
  }
  *out = acc;
}

void jb_rt_list_filter(jb_val *out, jb_val *list, jb_val *func) {
  jb_val lv = *list;
  jb_fn f = fn_ptr(*func);
  jb_seq *xs = seq_ptr(lv, JB_LIST, "list");
  jb_seq *dst = seq_new();
  for (int64_t i = 0; i < xs->len; i++) {
    jb_val args[1];
    args[0] = xs->data[i];
    jb_val keep;
    f(&keep, args, 1);
    if (keep.tag == JB_BOOL && keep.payload != 0) {
      seq_push(dst, xs->data[i]);
    }
  }
  *out = ptr_val(JB_LIST, dst);
}

void jb_rt_list_map(jb_val *out, jb_val *list, jb_val *func) {
  jb_val lv = *list;
  jb_fn f = fn_ptr(*func);
  jb_seq *xs = seq_ptr(lv, JB_LIST, "list");
  jb_seq *dst = seq_new();
  for (int64_t i = 0; i < xs->len; i++) {
    jb_val args[1];
    args[0] = xs->data[i];
    jb_val item;
    f(&item, args, 1);
    seq_push(dst, item);
  }
  *out = ptr_val(JB_LIST, dst);
}

void jb_rt_list_sorted_by(jb_val *out, jb_val *list, jb_val *func) {
  jb_val lv = *list;
  jb_fn f = fn_ptr(*func);
  jb_seq *xs = seq_ptr(lv, JB_LIST, "list");
  int64_t n = xs->len;
  jb_seq *dst = seq_new();
  if (n == 0) {
    *out = ptr_val(JB_LIST, dst);
    return;
  }
  jb_val *keys = xalloc((size_t)n * sizeof(jb_val));
  int64_t *idx = xalloc((size_t)n * sizeof(int64_t));
  for (int64_t i = 0; i < n; i++) {
    idx[i] = i;
    jb_val args[1];
    args[0] = xs->data[i];
    f(&keys[i], args, 1);
  }
  for (int64_t i = 1; i < n; i++) {
    int64_t id = idx[i];
    jb_val key = keys[id];
    int64_t j = i;
    while (j > 0 && jb_cmp(keys[idx[j - 1]], key) > 0) {
      idx[j] = idx[j - 1];
      j--;
    }
    idx[j] = id;
  }
  for (int64_t i = 0; i < n; i++) {
    seq_push(dst, xs->data[idx[i]]);
  }
  *out = ptr_val(JB_LIST, dst);
}

void jb_rt_map_empty(jb_val *out) { *out = ptr_val(JB_MAP, seq_new()); }

void jb_rt_map_set(jb_val *out, jb_val *map, jb_val *key, jb_val *val) {
  jb_seq *src = seq_ptr(*map, JB_MAP, "map");
  jb_val kv = *key;
  jb_val vv = *val;
  jb_seq *dst = map_clone(src);
  int64_t i = map_find(dst, kv);
  if (i >= 0) {
    dst->data[2 * i + 1] = vv;
  } else {
    map_append(dst, kv, vv);
  }
  *out = ptr_val(JB_MAP, dst);
}

static jb_val or_new(int32_t kind, jb_val payload) {
  jb_or *o = xalloc(sizeof(jb_or));
  o->kind = kind;
  o->payload = payload;
  return ptr_val(JB_OR, o);
}

void jb_rt_map_get(jb_val *out, jb_val *map, jb_val *key) {
  jb_seq *m = seq_ptr(*map, JB_MAP, "map");
  int64_t i = map_find(m, *key);
  if (i < 0) {
    *out = or_new(0, tagged(JB_NOTHING, 0));
  } else {
    *out = or_new(1, m->data[2 * i + 1]);
  }
}

void jb_rt_map_remove(jb_val *out, jb_val *map, jb_val *key) {
  jb_seq *src = seq_ptr(*map, JB_MAP, "map");
  jb_val kv = *key;
  jb_seq *dst = seq_new();
  for (int64_t i = 0; i < src->len; i++) {
    if (!jb_eq(src->data[2 * i], kv)) {
      map_append(dst, src->data[2 * i], src->data[2 * i + 1]);
    }
  }
  *out = ptr_val(JB_MAP, dst);
}

void jb_rt_map_keys(jb_val *out, jb_val *map) {
  jb_seq *m = seq_ptr(*map, JB_MAP, "map");
  jb_seq *xs = seq_new();
  for (int64_t i = 0; i < m->len; i++) {
    seq_push(xs, m->data[2 * i]);
  }
  *out = ptr_val(JB_LIST, xs);
}

void jb_rt_map_values(jb_val *out, jb_val *map) {
  jb_seq *m = seq_ptr(*map, JB_MAP, "map");
  jb_seq *xs = seq_new();
  for (int64_t i = 0; i < m->len; i++) {
    seq_push(xs, m->data[2 * i + 1]);
  }
  *out = ptr_val(JB_LIST, xs);
}

void jb_rt_record_new(jb_val *out, int32_t n, jb_val *fields) {
  if (n < 0) {
    bad("record");
  }
  jb_rec *r = xalloc(sizeof(jb_rec));
  r->n = n;
  r->fields = NULL;
  if (n > 0) {
    r->fields = xalloc((size_t)n * sizeof(jb_val));
    memcpy(r->fields, fields, (size_t)n * sizeof(jb_val));
  }
  *out = ptr_val(JB_RECORD, r);
}

void jb_rt_map_entries(jb_val *out, jb_val *map) {
  jb_seq *m = seq_ptr(*map, JB_MAP, "map");
  jb_seq *xs = seq_new();
  for (int64_t i = 0; i < m->len; i++) {
    jb_val fields[2];
    fields[0] = m->data[2 * i];
    fields[1] = m->data[2 * i + 1];
    jb_val rec;
    jb_rt_record_new(&rec, 2, fields);
    seq_push(xs, rec);
  }
  *out = ptr_val(JB_LIST, xs);
}

void jb_rt_map_len(jb_val *out, jb_val *map) {
  jb_seq *m = seq_ptr(*map, JB_MAP, "map");
  *out = tagged(JB_INT, m->len);
}

void jb_rt_map_contains(jb_val *out, jb_val *map, jb_val *key) {
  jb_seq *m = seq_ptr(*map, JB_MAP, "map");
  int64_t i = map_find(m, *key);
  *out = tagged(JB_BOOL, i >= 0 ? 1 : 0);
}

void jb_rt_set_empty(jb_val *out) { *out = ptr_val(JB_SET, seq_new()); }

void jb_rt_set_add(jb_val *out, jb_val *set, jb_val *item) {
  jb_seq *src = seq_ptr(*set, JB_SET, "set");
  jb_val iv = *item;
  jb_seq *dst = seq_clone(src);
  int found = 0;
  for (int64_t i = 0; i < dst->len; i++) {
    if (jb_eq(dst->data[i], iv)) {
      found = 1;
      break;
    }
  }
  if (!found) {
    seq_push(dst, iv);
  }
  *out = ptr_val(JB_SET, dst);
}

void jb_rt_set_remove(jb_val *out, jb_val *set, jb_val *item) {
  jb_seq *src = seq_ptr(*set, JB_SET, "set");
  jb_val iv = *item;
  jb_seq *dst = seq_new();
  for (int64_t i = 0; i < src->len; i++) {
    if (!jb_eq(src->data[i], iv)) {
      seq_push(dst, src->data[i]);
    }
  }
  *out = ptr_val(JB_SET, dst);
}

void jb_rt_set_items(jb_val *out, jb_val *set) {
  jb_seq *src = seq_ptr(*set, JB_SET, "set");
  *out = ptr_val(JB_LIST, seq_clone(src));
}

void jb_rt_set_len(jb_val *out, jb_val *set) {
  jb_seq *s = seq_ptr(*set, JB_SET, "set");
  *out = tagged(JB_INT, s->len);
}

void jb_rt_set_contains(jb_val *out, jb_val *set, jb_val *item) {
  jb_seq *s = seq_ptr(*set, JB_SET, "set");
  jb_val iv = *item;
  int found = 0;
  for (int64_t i = 0; i < s->len; i++) {
    if (jb_eq(s->data[i], iv)) {
      found = 1;
      break;
    }
  }
  *out = tagged(JB_BOOL, found ? 1 : 0);
}

void jb_rt_field_get(jb_val *out, jb_val *rec, int32_t index) {
  jb_rec *r = rec_ptr(*rec);
  if (index < 0 || index >= r->n) {
    bad("field index");
  }
  *out = r->fields[index];
}

void jb_rt_record_with(jb_val *out, jb_val *rec, int32_t index, jb_val *val) {
  jb_rec *src = rec_ptr(*rec);
  jb_val vv = *val;
  if (index < 0 || index >= src->n) {
    bad("field index");
  }
  jb_rec *r = xalloc(sizeof(jb_rec));
  r->n = src->n;
  r->fields = xalloc((size_t)src->n * sizeof(jb_val));
  memcpy(r->fields, src->fields, (size_t)src->n * sizeof(jb_val));
  r->fields[index] = vv;
  *out = ptr_val(JB_RECORD, r);
}

void jb_rt_or_success(jb_val *out, jb_val *v) { *out = or_new(1, *v); }

void jb_rt_or_nothing(jb_val *out) { *out = or_new(0, tagged(JB_NOTHING, 0)); }

void jb_rt_or_failure(jb_val *out, jb_val *v) { *out = or_new(2, *v); }

void jb_rt_or_is_success(jb_val *out, jb_val *v) {
  jb_or *o = or_ptr(*v);
  *out = tagged(JB_BOOL, o->kind == 1 ? 1 : 0);
}

void jb_rt_or_success_value(jb_val *out, jb_val *v) {
  jb_or *o = or_ptr(*v);
  if (o->kind != 1) {
    bad("success value");
  }
  *out = o->payload;
}

void jb_rt_or_failure_value(jb_val *out, jb_val *v) {
  jb_or *o = or_ptr(*v);
  if (o->kind != 2) {
    bad("failure value");
  }
  *out = o->payload;
}

static double jb_from_bits(uint64_t u) {
  double d;
  memcpy(&d, &u, sizeof d);
  return d;
}

static uint64_t jb_to_bits(double d) {
  uint64_t u = 0;
  memcpy(&u, &d, sizeof u);
  return u;
}

static double jb_canon_nan(void) { return jb_from_bits(0x7ff8000000000000ULL); }

static double jb_trunc(double x) {
  uint64_t u = jb_to_bits(x);
  if (jb_nan_bits(u) || jb_inf_bits(u)) {
    return x;
  }
  int exp = (int)((u >> 52) & 0x7ff) - 1023;
  if ((u & 0x7fffffffffffffffULL) == 0) {
    return x;
  }
  if (exp < 0) {
    return jb_from_bits(u & 0x8000000000000000ULL);
  }
  if (exp >= 52) {
    return x;
  }
  int shift = 52 - exp;
  uint64_t cleared = u & ~((1ULL << shift) - 1);
  return jb_from_bits(cleared);
}

double jb_fmod_trunc(double a, double b) {
  uint64_t ab = jb_to_bits(a);
  uint64_t bb = jb_to_bits(b);
  if (jb_nan_bits(ab) || jb_nan_bits(bb) || (bb & 0x7fffffffffffffffULL) == 0 || jb_inf_bits(ab)) {
    return jb_canon_nan();
  }
  if (jb_inf_bits(bb)) {
    return a;
  }
  double q = jb_trunc(a / b);
  double r = a - b * q;
  if (jb_nan_bits(jb_to_bits(r))) {
    return jb_canon_nan();
  }
  return r;
}

#include "rt_more.c"
