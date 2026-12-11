/* Runtime linked by clang for the host triple and for wasm32-wasip1.
 *
 * Values are a tag plus an i64 payload. Pointers are stored with ptrtoint
 * and read back with inttoptr. Collections are immutable after they are
 * stored in a value: an update copies the spine and shares the elements.
 * This file does not free those copies. A program that exits leaks them.
 *
 * jb_val matches `%jb.val = type { i32, i64 }` in the emitted LLVM IR.
 * Both clangs that compile this file with that IR agree on the layout.
 */

#include <inttypes.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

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
  JB_FUNC = 10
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

typedef void (*jb_fn)(jb_val *out, jb_val *args, int32_t argc);

static void bad(const char *msg) {
  fprintf(stderr, "jb-rt: %s\n", msg);
  exit(71);
}

static void *xalloc(size_t n) {
  if (n == 0) {
    n = 1;
  }
  void *p = malloc(n);
  if (!p) {
    bad("out of memory");
  }
  return p;
}

static void *xrealloc(void *p, size_t n) {
  if (n == 0) {
    n = 1;
  }
  void *q = realloc(p, n);
  if (!q) {
    bad("out of memory");
  }
  return q;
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
    double x = bits_to_f64(a.payload);
    double y = bits_to_f64(b.payload);
    if (isnan(x) || isnan(y)) {
      return 0;
    }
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
    double x = bits_to_f64(a.payload);
    double y = bits_to_f64(b.payload);
    if (isnan(x) || isnan(y)) {
      return 0;
    }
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

static void json_escape(FILE *fp, const char *s, int64_t len) {
  for (int64_t i = 0; i < len; i++) {
    unsigned char c = (unsigned char)s[i];
    if (c == '"' || c == '\\') {
      fputc('\\', fp);
      fputc((int)c, fp);
    } else if (c == '\n') {
      fputs("\\n", fp);
    } else if (c < 0x20) {
      fprintf(fp, "\\u%04x", c);
    } else {
      fputc((int)c, fp);
    }
  }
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

static _Noreturn void write_panic(int32_t code, const char *file, int32_t line,
                                  int32_t col, const char *msg, int64_t msg_len) {
  char codebuf[16];
  snprintf(codebuf, sizeof codebuf, "JB%04d", code);
  fputs("{\"code\":\"", stderr);
  json_escape(stderr, codebuf, (int64_t)strlen(codebuf));
  fputs("\",\"severity\":\"panic\",\"file\":\"", stderr);
  json_escape(stderr, file ? file : "", file ? (int64_t)strlen(file) : 0);
  fprintf(stderr, "\",\"line\":%d,\"end_line\":%d,\"col\":%d,\"message\":\"", line, line, col);
  json_escape(stderr, msg ? msg : "", msg_len);
  fputs("\"}\n", stderr);
  fflush(stderr);
  exit(70);
}

_Noreturn void jb_rt_panic(int32_t code, const char *file, int32_t line, int32_t col) {
  const char *msg = panic_sentence(code);
  write_panic(code, file, line, col, msg, (int64_t)strlen(msg));
}

_Noreturn void jb_rt_panic_msg(const char *file, int32_t line, int32_t col, jb_val *msg) {
  jb_val mv = *msg;
  if (mv.tag == JB_TEXT) {
    jb_text *t = text_ptr(mv);
    write_panic(5000, file, line, col, t->bytes, t->len);
  }
  write_panic(5000, file, line, col, "panic", 5);
}

static void finish_finite(char *buf, size_t n) {
  if (strchr(buf, '.') || strchr(buf, 'e') || strchr(buf, 'E')) {
    return;
  }
  size_t len = strlen(buf);
  if (len + 2 < n) {
    buf[len] = '.';
    buf[len + 1] = '0';
    buf[len + 2] = 0;
  }
}

static void show_f(char *buf, size_t n, double v) {
  if (isnan(v)) {
    snprintf(buf, n, "nan");
    return;
  }
  if (isinf(v)) {
    snprintf(buf, n, "%s", signbit(v) ? "-inf" : "inf");
    return;
  }
  if (v == 0.0) {
    snprintf(buf, n, "%s", signbit(v) ? "-0.0" : "0.0");
    return;
  }
  snprintf(buf, n, "%.16g", v);
  finish_finite(buf, n);
}

static jb_text *show_text(jb_val v);

static jb_text *show_text(jb_val v) {
  char buf[128];
  switch (v.tag) {
  case JB_INT:
    snprintf(buf, sizeof buf, "%" PRId64, (int64_t)v.payload);
    return text_new(buf, (int64_t)strlen(buf));
  case JB_BOOL:
    return text_new(v.payload ? "true" : "false", v.payload ? 4 : 5);
  case JB_FLOAT:
    show_f(buf, sizeof buf, bits_to_f64(v.payload));
    return text_new(buf, (int64_t)strlen(buf));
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
    fwrite(t->bytes, 1, (size_t)t->len, stdout);
  }
  fputc('\n', stdout);
  fflush(stdout);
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

double jb_fmod_trunc(double a, double b) {
  if (isnan(a) || isnan(b) || b == 0.0 || isinf(a)) {
    return NAN;
  }
  if (isinf(b)) {
    return a;
  }
  double q = trunc(a / b);
  return a - b * q;
}
