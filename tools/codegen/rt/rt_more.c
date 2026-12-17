/* Extra runtime: enums, prelude calls the lowerer already emits, adapter hooks.
 * Included at the bottom of rt.c so it can see the static helpers.
 */

static jb_enum *enum_ptr(jb_val v) {
  if (v.tag != JB_ENUM || v.payload == 0) {
    bad("expected enum");
  }
  return (jb_enum *)(uintptr_t)v.payload;
}

void jb_rt_enum_new(jb_val *out, int32_t tag, int32_t n, jb_val *fields) {
  jb_enum *e = xalloc(sizeof(jb_enum));
  e->tag = tag;
  e->n = n;
  e->fields = 0;
  if (n > 0) {
    e->fields = xalloc((size_t)n * sizeof(jb_val));
    memcpy(e->fields, fields, (size_t)n * sizeof(jb_val));
  }
  *out = ptr_val(JB_ENUM, e);
}

void jb_rt_enum_tag(jb_val *out, jb_val *v) {
  jb_enum *e = enum_ptr(*v);
  *out = tagged(JB_INT, e->tag);
}

void jb_rt_enum_field(jb_val *out, jb_val *v, int32_t index) {
  jb_enum *e = enum_ptr(*v);
  if (index < 0 || index >= e->n) {
    bad("enum field");
  }
  *out = e->fields[index];
}

void jb_rt_eprint(jb_val *v) {
  jb_text *t = show_text(*v);
  jb_fail_bytes = t->bytes;
  jb_fail_len_v = t->len > 0x7fffffff ? 0x7fffffff : (int32_t)t->len;
#ifndef JB_FREESTANDING
  if (t->len > 0 && t->bytes) {
    fwrite(t->bytes, 1, (size_t)t->len, stderr);
  }
  fflush(stderr);
#else
  (void)t;
#endif
}

static jb_val jb_nothing_or(void) { return or_new(0, tagged(JB_NOTHING, 0)); }

static jb_val jb_success(jb_val v) { return or_new(1, v); }

void jb_rt_text_count(jb_val *out, jb_val *text) {
  jb_text *t = text_ptr(*text);
  *out = tagged(JB_INT, t->len);
}

void jb_rt_text_empty(jb_val *out, jb_val *text) {
  jb_text *t = text_ptr(*text);
  *out = tagged(JB_BOOL, t->len == 0 ? 1 : 0);
}

void jb_rt_int_parse(jb_val *out, jb_val *text) {
  jb_text *t = text_ptr(*text);
  const char *s = t->bytes ? t->bytes : "";
  int64_t n = t->len;
  int64_t i = 0;
  int neg = 0;
  if (n > 0 && (s[0] == '-' || s[0] == '+')) {
    neg = s[0] == '-';
    i++;
  }
  if (i >= n) {
    *out = jb_nothing_or();
    return;
  }
  uint64_t acc = 0;
  int any = 0;
  for (; i < n; i++) {
    if (s[i] < '0' || s[i] > '9') {
      *out = jb_nothing_or();
      return;
    }
    any = 1;
    uint64_t d = (uint64_t)(s[i] - '0');
    if (acc > (uint64_t)INT64_MAX / 10) {
      *out = jb_nothing_or();
      return;
    }
    acc = acc * 10 + d;
  }
  if (!any) {
    *out = jb_nothing_or();
    return;
  }
  if (!neg) {
    if (acc > (uint64_t)INT64_MAX) {
      *out = jb_nothing_or();
      return;
    }
    *out = jb_success(tagged(JB_INT, (int64_t)acc));
    return;
  }
  if (acc > (uint64_t)INT64_MAX + 1) {
    *out = jb_nothing_or();
    return;
  }
  int64_t v = acc == (uint64_t)INT64_MAX + 1 ? INT64_MIN : -(int64_t)acc;
  *out = jb_success(tagged(JB_INT, v));
}

void jb_rt_float_parse(jb_val *out, jb_val *text) {
  jb_text *t = text_ptr(*text);
  uint64_t bits = 0;
  if (!t->bytes || !jb_parse_float_text(t->bytes, t->len, &bits)) {
    *out = jb_nothing_or();
    return;
  }
  *out = jb_success(tagged(JB_FLOAT, (int64_t)bits));
}

static int jb_less(jb_val a, jb_val b) { return jb_cmp(a, b) < 0; }

void jb_rt_min(jb_val *out, jb_val *a, jb_val *b) {
  jb_val av = *a;
  jb_val bv = *b;
  *out = jb_less(av, bv) ? av : bv;
}

void jb_rt_max(jb_val *out, jb_val *a, jb_val *b) {
  jb_val av = *a;
  jb_val bv = *b;
  *out = jb_less(bv, av) ? av : bv;
}

static int jb_bytes_has(const char *s, int64_t n, const char *p, int64_t m) {
  if (m < 0) {
    return 0;
  }
  if (m == 0) {
    return 1;
  }
  if (m > n) {
    return 0;
  }
  for (int64_t i = 0; i + m <= n; i++) {
    if (memcmp(s + i, p, (size_t)m) == 0) {
      return 1;
    }
  }
  return 0;
}

void jb_rt_text_starts(jb_val *out, jb_val *text, jb_val *prefix) {
  jb_text *t = text_ptr(*text);
  jb_text *p = text_ptr(*prefix);
  int ok = p->len <= t->len && (p->len == 0 || memcmp(t->bytes, p->bytes, (size_t)p->len) == 0);
  *out = tagged(JB_BOOL, ok ? 1 : 0);
}

void jb_rt_text_ends(jb_val *out, jb_val *text, jb_val *suffix) {
  jb_text *t = text_ptr(*text);
  jb_text *p = text_ptr(*suffix);
  int ok = p->len <= t->len &&
           (p->len == 0 || memcmp(t->bytes + (t->len - p->len), p->bytes, (size_t)p->len) == 0);
  *out = tagged(JB_BOOL, ok ? 1 : 0);
}

void jb_rt_contains(jb_val *out, jb_val *recv, jb_val *item) {
  jb_val rv = *recv;
  if (rv.tag == JB_TEXT) {
    jb_text *t = text_ptr(rv);
    jb_text *p = text_ptr(*item);
    int ok = jb_bytes_has(t->bytes, t->len, p->bytes, p->len);
    *out = tagged(JB_BOOL, ok ? 1 : 0);
    return;
  }
  jb_seq *xs = seq_ptr(rv, JB_LIST, "list");
  jb_val iv = *item;
  int found = 0;
  for (int64_t i = 0; i < xs->len; i++) {
    if (jb_eq(xs->data[i], iv)) {
      found = 1;
      break;
    }
  }
  *out = tagged(JB_BOOL, found ? 1 : 0);
}

void jb_rt_text_split(jb_val *out, jb_val *text, jb_val *sep) {
  jb_text *t = text_ptr(*text);
  jb_text *p = text_ptr(*sep);
  jb_seq *xs = seq_new();
  if (p->len == 0) {
    for (int64_t i = 0; i < t->len; i++) {
      seq_push(xs, text_val(text_new(t->bytes + i, 1)));
    }
    if (t->len == 0) {
      seq_push(xs, text_val(text_new("", 0)));
    }
    *out = ptr_val(JB_LIST, xs);
    return;
  }
  int64_t start = 0;
  for (int64_t i = 0; i + p->len <= t->len;) {
    if (memcmp(t->bytes + i, p->bytes, (size_t)p->len) == 0) {
      seq_push(xs, text_val(text_new(t->bytes + start, i - start)));
      i += p->len;
      start = i;
    } else {
      i++;
    }
  }
  seq_push(xs, text_val(text_new(t->bytes + start, t->len - start)));
  *out = ptr_val(JB_LIST, xs);
}

void jb_rt_text_replace(jb_val *out, jb_val *text, jb_val *from, jb_val *to) {
  jb_text *t = text_ptr(*text);
  jb_text *f = text_ptr(*from);
  jb_text *r = text_ptr(*to);
  if (f->len == 0) {
    *out = text_val(text_new(t->bytes, t->len));
    return;
  }
  size_t cap = (size_t)t->len + 1;
  char *buf = xalloc(cap);
  size_t n = 0;
  for (int64_t i = 0; i < t->len;) {
    int hit = i + f->len <= t->len && memcmp(t->bytes + i, f->bytes, (size_t)f->len) == 0;
    int64_t take = hit ? r->len : 1;
    const char *src = hit ? r->bytes : t->bytes + i;
    if (n + (size_t)take + 1 > cap) {
      cap = (n + (size_t)take + 16) * 2;
      buf = xrealloc(buf, cap);
    }
    if (take > 0) {
      memcpy(buf + n, src, (size_t)take);
      n += (size_t)take;
    }
    i += hit ? f->len : 1;
  }
  buf[n] = 0;
  *out = text_val(text_new(buf, (int64_t)n));
}

void jb_rt_list_at(jb_val *out, jb_val *list, jb_val *index) {
  jb_seq *xs = seq_ptr(*list, JB_LIST, "list");
  int64_t i = (int64_t)index->payload;
  if (index->tag != JB_INT || i < 0 || i >= xs->len) {
    *out = jb_nothing_or();
    return;
  }
  *out = jb_success(xs->data[i]);
}

void jb_rt_or_map(jb_val *out, jb_val *orv, jb_val *fn) {
  jb_or *o = or_ptr(*orv);
  if (o->kind != 1) {
    *out = *orv;
    return;
  }
  jb_fn f = fn_ptr(*fn);
  jb_val arg = o->payload;
  jb_val result;
  f(&result, &arg, 1);
  *out = or_new(1, result);
}

void jb_rt_abs(jb_val *out, jb_val *v) {
  jb_val src = *v;
  if (src.tag == JB_INT) {
    if (src.payload == INT64_MIN) {
      write_panic(5001, "", 0, 0, "integer overflow", 16);
    }
    int64_t n = (int64_t)src.payload;
    if (n < 0) {
      n = -n;
    }
    *out = tagged(JB_INT, n);
    return;
  }
  uint64_t bits = (uint64_t)src.payload & 0x7fffffffffffffffULL;
  *out = tagged(JB_FLOAT, (int64_t)bits);
}

void jb_rt_as_float(jb_val *out, jb_val *v) {
  double d = (double)(int64_t)v->payload;
  *out = tagged(JB_FLOAT, (int64_t)jb_to_bits(d));
}

void jb_rt_as_text(jb_val *out, jb_val *v) { *out = text_val(show_text(*v)); }

static int64_t jb_fit_int(double x) {
  if (jb_nan_bits(jb_to_bits(x)) || jb_inf_bits(jb_to_bits(x))) {
    write_panic(5001, "", 0, 0, "integer overflow", 16);
  }
  if (x >= 9223372036854775808.0 || x < -9223372036854775808.0) {
    write_panic(5001, "", 0, 0, "integer overflow", 16);
  }
  return (int64_t)x;
}

static double jb_floor_d(double x) {
  double t = jb_trunc(x);
  if (x < 0 && t != x) {
    t -= 1.0;
  }
  return t;
}

static double jb_ceil_d(double x) {
  double t = jb_trunc(x);
  if (x > 0 && t != x) {
    t += 1.0;
  }
  return t;
}

void jb_rt_floor(jb_val *out, jb_val *v) {
  double x = bits_to_f64(v->payload);
  *out = tagged(JB_INT, jb_fit_int(jb_floor_d(x)));
}

void jb_rt_ceil(jb_val *out, jb_val *v) {
  double x = bits_to_f64(v->payload);
  *out = tagged(JB_INT, jb_fit_int(jb_ceil_d(x)));
}

void jb_rt_rounded(jb_val *out, jb_val *v) {
  double x = bits_to_f64(v->payload);
  double r;
  if (x >= 0) {
    double f = jb_floor_d(x);
    r = (x - f) >= 0.5 ? f + 1.0 : f;
  } else {
    double c = jb_ceil_d(x);
    r = (c - x) >= 0.5 ? c - 1.0 : c;
  }
  *out = tagged(JB_INT, jb_fit_int(r));
}

void jb_rt_is_nothing(jb_val *out, jb_val *v) {
  jb_val src = *v;
  int yes = 0;
  if (src.tag == JB_NOTHING) {
    yes = 1;
  } else if (src.tag == JB_OR) {
    yes = or_ptr(src)->kind == 0;
  }
  *out = tagged(JB_BOOL, yes ? 1 : 0);
}

#ifdef JB_LINK_STATE
#include "state_emit.c"
#endif

#ifdef JB_LINK_EVENT
/* Exact capacity. A longer event traps. The module never copies a prefix. */
#define JB_EVENT_MAX 65536
static unsigned char jb_ev_buf[JB_EVENT_MAX];

#ifndef JB_HAS_STORE
static void jb_store_dispatch(const uint8_t *bytes, int32_t len) {
  (void)bytes;
  (void)len;
}
#else
void jb_store_dispatch(const uint8_t *bytes, int32_t len);
#endif

static uint32_t jb_u32le(const unsigned char *p) {
  return (uint32_t)p[0] | ((uint32_t)p[1] << 8) | ((uint32_t)p[2] << 16) |
         ((uint32_t)p[3] << 24);
}

void jb_event(const uint8_t *bytes, int32_t len) {
  uint32_t n;
  if (!jb_store_live) {
    bad("event before entry");
  }
  if (len < 0 || (uint32_t)len > JB_EVENT_MAX) {
    bad("event too long");
  }
  if (len == 0) {
    return;
  }
  if (!bytes) {
    bad("event layout");
  }
  if (bytes != (const uint8_t *)jb_ev_buf) {
    memmove(jb_ev_buf, bytes, (size_t)len);
  }
  if (jb_ev_buf[0] == 1) {
    if (len < 5) {
      bad("event layout");
    }
    n = jb_u32le(jb_ev_buf + 1);
    if (n != (uint32_t)(len - 5)) {
      bad("event layout");
    }
    if (n > 0 && jb_ev_buf[5] == '{') {
      bad("action payload");
    }
  } else if (jb_ev_buf[0] == 2) {
    uint32_t m;
    int64_t off;
    if (len < 9) {
      bad("event layout");
    }
    n = jb_u32le(jb_ev_buf + 1);
    if ((int64_t)n > (int64_t)len - 9) {
      bad("event layout");
    }
    off = 5 + (int64_t)n;
    m = jb_u32le(jb_ev_buf + off);
    if ((int64_t)9 + (int64_t)n + (int64_t)m != (int64_t)len) {
      bad("event layout");
    }
  } else {
    bad("event layout");
  }
  jb_store_dispatch(jb_ev_buf, len);
}

const uint8_t *jb_event_buf_ptr(void) { return jb_ev_buf; }

int32_t jb_event_buf_cap(void) { return JB_EVENT_MAX; }

void jb_rt_event(jb_val *text) {
  jb_text *t = text_ptr(*text);
  int64_t raw = t->len > 0 ? t->len : 0;
  if (raw > (int64_t)JB_EVENT_MAX - 5) {
    bad("event too long");
  }
  {
    int32_t n = (int32_t)raw;
    jb_ev_buf[0] = 1;
    jb_ev_buf[1] = (unsigned char)(n & 0xff);
    jb_ev_buf[2] = (unsigned char)((n >> 8) & 0xff);
    jb_ev_buf[3] = (unsigned char)((n >> 16) & 0xff);
    jb_ev_buf[4] = (unsigned char)((n >> 24) & 0xff);
    if (n > 0 && t->bytes) {
      memcpy(jb_ev_buf + 5, t->bytes, (size_t)n);
    }
    jb_event(jb_ev_buf, n + 5);
  }
}
#endif

#ifdef JB_HAS_STORE
/* Two static arenas. Each retain writes the inactive side, then flips.
 * Scratch reset does not touch them. */
#define JB_STATE_CAP 65536
static unsigned char jb_state_a[JB_STATE_CAP] __attribute__((aligned(16)));
static unsigned char jb_state_b[JB_STATE_CAP] __attribute__((aligned(16)));
static unsigned char *jb_state_dst;
static size_t jb_state_at;
static int jb_state_side;
static jb_val jb_store_state;

static void *state_alloc(size_t n) {
  size_t at;
  if (n == 0) {
    n = 1;
  }
  at = (jb_state_at + 7u) & ~(size_t)7;
  if (at > JB_STATE_CAP || n > JB_STATE_CAP - at) {
    bad("store state");
  }
  memset(jb_state_dst + at, 0, n);
  jb_state_at = at + n;
  return jb_state_dst + at;
}

static jb_val state_copy(jb_val v) {
  switch (v.tag) {
  case JB_NOTHING:
  case JB_INT:
  case JB_FLOAT:
  case JB_BOOL:
  case JB_FUNC:
    return v;
  case JB_TEXT: {
    jb_text *src;
    jb_text *t;
    char *b;
    size_t n;
    if (!v.payload) {
      return v;
    }
    src = (jb_text *)(uintptr_t)v.payload;
    if (src->len < 0) {
      bad("store state");
    }
    n = (size_t)src->len;
    t = state_alloc(sizeof(jb_text));
    b = state_alloc(n + 1);
    if (n && src->bytes) {
      memcpy(b, src->bytes, n);
    }
    b[n] = 0;
    t->len = src->len;
    t->bytes = b;
    return ptr_val(JB_TEXT, t);
  }
  case JB_LIST:
  case JB_SET: {
    jb_seq *src;
    jb_seq *d;
    if (!v.payload) {
      return v;
    }
    src = (jb_seq *)(uintptr_t)v.payload;
    d = state_alloc(sizeof(jb_seq));
    d->len = src->len;
    d->cap = src->len > 0 ? src->len : 0;
    d->data = 0;
    if (src->len > 0 && src->data) {
      int64_t i;
      if ((uint64_t)src->len > JB_STATE_CAP / sizeof(jb_val)) {
        bad("store state");
      }
      d->data = state_alloc((size_t)src->len * sizeof(jb_val));
      for (i = 0; i < src->len; i++) {
        d->data[i] = state_copy(src->data[i]);
      }
    }
    return ptr_val(v.tag, d);
  }
  case JB_MAP: {
    jb_seq *src;
    jb_seq *d;
    if (!v.payload) {
      return v;
    }
    src = (jb_seq *)(uintptr_t)v.payload;
    d = state_alloc(sizeof(jb_seq));
    d->len = src->len;
    d->cap = src->len;
    d->data = 0;
    if (src->len > 0 && src->data) {
      int64_t i;
      if ((uint64_t)src->len > JB_STATE_CAP / (2 * sizeof(jb_val))) {
        bad("store state");
      }
      d->data = state_alloc((size_t)src->len * 2 * sizeof(jb_val));
      for (i = 0; i < src->len; i++) {
        d->data[2 * i] = state_copy(src->data[2 * i]);
        d->data[2 * i + 1] = state_copy(src->data[2 * i + 1]);
      }
    }
    return ptr_val(JB_MAP, d);
  }
  case JB_RECORD: {
    jb_rec *src;
    jb_rec *d;
    if (!v.payload) {
      return v;
    }
    src = (jb_rec *)(uintptr_t)v.payload;
    d = state_alloc(sizeof(jb_rec));
    d->n = src->n;
    d->fields = 0;
    if (src->n > 0 && src->fields) {
      int32_t i;
      if ((uint64_t)src->n > JB_STATE_CAP / sizeof(jb_val)) {
        bad("store state");
      }
      d->fields = state_alloc((size_t)src->n * sizeof(jb_val));
      for (i = 0; i < src->n; i++) {
        d->fields[i] = state_copy(src->fields[i]);
      }
    }
    return ptr_val(JB_RECORD, d);
  }
  case JB_OR: {
    jb_or *src;
    jb_or *d;
    if (!v.payload) {
      return v;
    }
    src = (jb_or *)(uintptr_t)v.payload;
    d = state_alloc(sizeof(jb_or));
    d->kind = src->kind;
    d->payload = state_copy(src->payload);
    return ptr_val(JB_OR, d);
  }
  case JB_ENUM: {
    jb_enum *src;
    jb_enum *d;
    if (!v.payload) {
      return v;
    }
    src = (jb_enum *)(uintptr_t)v.payload;
    d = state_alloc(sizeof(jb_enum));
    d->tag = src->tag;
    d->n = src->n;
    d->fields = 0;
    if (src->n > 0 && src->fields) {
      int32_t i;
      if ((uint64_t)src->n > JB_STATE_CAP / sizeof(jb_val)) {
        bad("store state");
      }
      d->fields = state_alloc((size_t)src->n * sizeof(jb_val));
      for (i = 0; i < src->n; i++) {
        d->fields[i] = state_copy(src->fields[i]);
      }
    }
    return ptr_val(JB_ENUM, d);
  }
  default:
    return v;
  }
}

void jb_rt_store_retain(jb_val *v) {
  int dest = jb_state_side ^ 1;
  jb_state_dst = dest ? jb_state_b : jb_state_a;
  jb_state_at = 0;
  jb_store_state = state_copy(*v);
  jb_state_side = dest;
  jb_store_live = 1;
}

void jb_rt_store_load(jb_val *out) { *out = jb_store_state; }

void jb_rt_text_from_ptr(jb_val *out, const uint8_t *bytes, int32_t len) {
  if (!bytes || len < 0) {
    len = 0;
    bytes = (const uint8_t *)"";
  }
  *out = text_val(text_new((const char *)bytes, len));
}
#endif

static int jb_is_ws(char c) {
  return c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\v' || c == '\f';
}

void jb_rt_text_trimmed(jb_val *out, jb_val *text) {
  jb_text *t = text_ptr(*text);
  const char *s = t->bytes ? t->bytes : "";
  int64_t a = 0;
  int64_t b = t->len;
  while (a < b && jb_is_ws(s[a])) {
    a++;
  }
  while (b > a && jb_is_ws(s[b - 1])) {
    b--;
  }
  *out = text_val(text_new(s + a, b - a));
}

void jb_rt_text_lines(jb_val *out, jb_val *text) {
  jb_text *t = text_ptr(*text);
  const char *s = t->bytes ? t->bytes : "";
  jb_seq *xs = seq_new();
  int64_t start = 0;
  int64_t i = 0;
  while (i < t->len) {
    if (s[i] == '\n') {
      int64_t end = i;
      if (end > start && s[end - 1] == '\r') {
        end--;
      }
      seq_push(xs, text_val(text_new(s + start, end - start)));
      i++;
      start = i;
    } else {
      i++;
    }
  }
  if (start < t->len || t->len == 0 || (t->len > 0 && s[t->len - 1] == '\n')) {
    int64_t end = t->len;
    if (end > start && s[end - 1] == '\r') {
      end--;
    }
    seq_push(xs, text_val(text_new(s + start, end - start)));
  }
  *out = ptr_val(JB_LIST, xs);
}

void jb_rt_list_indexed(jb_val *out, jb_val *list) {
  jb_seq *xs = seq_ptr(*list, JB_LIST, "list");
  jb_seq *dst = seq_new();
  for (int64_t i = 0; i < xs->len; i++) {
    jb_val fields[2];
    fields[0] = tagged(JB_INT, i);
    fields[1] = xs->data[i];
    jb_val rec;
    jb_rt_record_new(&rec, 2, fields);
    seq_push(dst, rec);
  }
  *out = ptr_val(JB_LIST, dst);
}

void jb_rt_list_trymap(jb_val *out, jb_val *list, jb_val *func) {
  jb_val lv = *list;
  jb_fn f = fn_ptr(*func);
  jb_seq *xs = seq_ptr(lv, JB_LIST, "list");
  jb_seq *dst = seq_new();
  for (int64_t i = 0; i < xs->len; i++) {
    jb_val arg = xs->data[i];
    jb_val item;
    f(&item, &arg, 1);
    jb_or *o = or_ptr(item);
    if (o->kind != 1) {
      *out = item;
      return;
    }
    seq_push(dst, o->payload);
  }
  *out = or_new(1, ptr_val(JB_LIST, dst));
}

void jb_rt_list_scan(jb_val *out, jb_val *list, jb_val *start, jb_val *func) {
  jb_val lv = *list;
  jb_fn f = fn_ptr(*func);
  jb_seq *xs = seq_ptr(lv, JB_LIST, "list");
  jb_seq *dst = seq_new();
  jb_val acc = *start;
  seq_push(dst, acc);
  for (int64_t i = 0; i < xs->len; i++) {
    jb_val args[2];
    args[0] = acc;
    args[1] = xs->data[i];
    f(&acc, args, 2);
    seq_push(dst, acc);
  }
  *out = ptr_val(JB_LIST, dst);
}

static void jb_put_u64(char *buf, int *n, uint64_t v) {
  char tmp[24];
  int i = 0;
  if (v == 0) {
    buf[(*n)++] = '0';
    return;
  }
  while (v > 0 && i < 24) {
    tmp[i++] = (char)('0' + (v % 10));
    v /= 10;
  }
  while (i > 0) {
    buf[(*n)++] = tmp[--i];
  }
}

void jb_rt_float_fixed(jb_val *out, jb_val *v, jb_val *digits) {
  if (digits->tag != JB_INT || digits->payload < 0 || digits->payload > 12) {
    write_panic(5000, "", 0, 0, "fixed digits", 12);
  }
  int d = (int)digits->payload;
  uint64_t bits = (uint64_t)v->payload;
  if (jb_nan_bits(bits)) {
    *out = text_val(text_new("nan", 3));
    return;
  }
  if (jb_inf_bits(bits)) {
    if (bits >> 63) {
      *out = text_val(text_new("-inf", 4));
    } else {
      *out = text_val(text_new("inf", 3));
    }
    return;
  }
  double x = bits_to_f64(v->payload);
  int neg = (bits >> 63) != 0;
  double ax = x < 0 ? -x : x;
  double scale = 1.0;
  for (int i = 0; i < d; i++) {
    scale *= 10.0;
  }
  double scaled = jb_floor_d(ax * scale + 0.5);
  double ip = d == 0 ? scaled : jb_floor_d(scaled / scale);
  double frac = scaled - ip * scale;
  if (ip >= 1e18 || frac < 0 || frac >= 1e18) {
    write_panic(5000, "", 0, 0, "fixed overflow", 14);
  }
  char buf[64];
  int n = 0;
  if (neg && (ax != 0.0 || (bits >> 63))) {
    buf[n++] = '-';
  }
  jb_put_u64(buf, &n, (uint64_t)ip);
  if (d > 0) {
    buf[n++] = '.';
    uint64_t f = (uint64_t)frac;
    char fracbuf[16];
    int fn = 0;
    jb_put_u64(fracbuf, &fn, f);
    for (int i = 0; i < d - fn; i++) {
      buf[n++] = '0';
    }
    for (int i = 0; i < fn; i++) {
      buf[n++] = fracbuf[i];
    }
  }
  *out = text_val(text_new(buf, n));
}

#ifdef JB_LINK_CRYPTO
extern int32_t jb_crypto_prove(void);
void jb_rt_crypto_prove(jb_val *out) {
  *out = tagged(JB_INT, (int64_t)jb_crypto_prove());
}
#endif

#ifdef JB_FREESTANDING
/* Checked Int multiplication lowers to a 128-bit product. The freestanding
   link has no compiler runtime, so this is that product, in 64-bit pieces. */
static uint64_t jb_mul_hi64(uint64_t a, uint64_t b) {
  uint64_t a0 = (uint32_t)a;
  uint64_t a1 = a >> 32;
  uint64_t b0 = (uint32_t)b;
  uint64_t b1 = b >> 32;
  uint64_t p0 = a0 * b0;
  uint64_t p1 = a0 * b1;
  uint64_t p2 = a1 * b0;
  uint64_t p3 = a1 * b1;
  uint64_t mid = (p0 >> 32) + (uint32_t)p1 + (uint32_t)p2;
  return p3 + (p1 >> 32) + (p2 >> 32) + (mid >> 32);
}

__int128 __multi3(__int128 a, __int128 b) {
  uint64_t a0 = (uint64_t)a;
  uint64_t b0 = (uint64_t)b;
  int64_t a1 = (int64_t)(a >> 64);
  int64_t b1 = (int64_t)(b >> 64);
  uint64_t lo = a0 * b0;
  uint64_t hi = jb_mul_hi64(a0, b0) + (uint64_t)((int64_t)a1 * (int64_t)b0) +
                (uint64_t)((int64_t)a0 * (int64_t)b1);
  return ((__int128)(int64_t)hi << 64) | (__int128)lo;
}
#endif
