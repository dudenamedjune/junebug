/* Typed State snapshots. Included from rt_more.c under JB_LINK_STATE.
 * Byte 0 of the buffer is format version 1. The rest is compact UTF-8 JSON.
 * The host must copy those bytes before jb_state returns: the next snapshot
 * reuses this scratch buffer. */

#ifdef JB_FREESTANDING
__attribute__((import_module("jb"), import_name("jb_state"))) void
jb_state(const void *p, int32_t n);
__attribute__((import_module("jb"), import_name("jb_schema"))) void
jb_schema(const void *p, int32_t n);
__attribute__((import_module("jb"), import_name("jb_effects"))) void
jb_effects(const void *p, int32_t n);
#else
__attribute__((weak)) void jb_state(const void *p, int32_t n) {
  (void)p;
  (void)n;
}
__attribute__((weak)) void jb_schema(const void *p, int32_t n) {
  (void)p;
  (void)n;
}
__attribute__((weak)) void jb_effects(const void *p, int32_t n) {
  (void)p;
  (void)n;
}
#endif

enum {
  JB_SJ_INT = 1,
  JB_SJ_FLOAT = 2,
  JB_SJ_BOOL = 3,
  JB_SJ_TEXT = 4,
  JB_SJ_NOTHING = 5,
  JB_SJ_LIST = 6,
  JB_SJ_MAP = 7,
  JB_SJ_SET = 8,
  JB_SJ_RECORD = 9,
  JB_SJ_ENUM = 10,
  JB_SJ_OR = 11
};

#define JB_SCHEMA_MAX 64
#define JB_SCHEMA_FIELDS 256
#define JB_SCHEMA_CASES 128

typedef struct {
  int32_t kind;
  int32_t a;
  int32_t b;
  int32_t n;
  int32_t at;
  const char *name;
} JbSchema;

typedef struct {
  const char *name;
  int32_t ty;
} JbSchemaField;

typedef struct {
  const char *name;
  int32_t n;
  int32_t at;
} JbSchemaCase;

static JbSchema jb_schemas[JB_SCHEMA_MAX];
static JbSchemaField jb_sfields[JB_SCHEMA_FIELDS];
static JbSchemaCase jb_scases[JB_SCHEMA_CASES];
static int32_t jb_sfield_n;
static int32_t jb_scase_n;
static const char *jb_action_names[256];
static int32_t jb_action_nfields[256];
static int32_t jb_contract_state_root = -1;
static int32_t jb_contract_action_root = -1;
static int32_t jb_contract_request_root = -1;

static int jb_json_nonfinite(const char *s) {
  if (s[0] == 'n' && s[1] == 'a' && s[2] == 'n' && s[3] == 0) {
    return 1;
  }
  if (s[0] == 'i' && s[1] == 'n' && s[2] == 'f' && s[3] == 0) {
    return 1;
  }
  if (s[0] == '-' && s[1] == 'i' && s[2] == 'n' && s[3] == 'f' && s[4] == 0) {
    return 1;
  }
  return 0;
}

void jb_schema_reset(void) {
  memset(jb_schemas, 0, sizeof jb_schemas);
  memset(jb_sfields, 0, sizeof jb_sfields);
  memset(jb_scases, 0, sizeof jb_scases);
  jb_sfield_n = 0;
  jb_scase_n = 0;
  memset(jb_action_names, 0, sizeof jb_action_names);
  memset(jb_action_nfields, 0, sizeof jb_action_nfields);
  jb_contract_state_root = -1;
  jb_contract_action_root = -1;
  jb_contract_request_root = -1;
}

void jb_schema_name(int32_t id, const char *name) {
  if (id < 0 || id >= JB_SCHEMA_MAX || !name) {
    bad("state type");
  }
  jb_schemas[id].name = name;
}

void jb_schema_prim(int32_t id, int32_t kind) {
  if (id < 0 || id >= JB_SCHEMA_MAX) {
    bad("state type");
  }
  jb_schemas[id].kind = kind;
}

void jb_schema_list(int32_t id, int32_t elem) {
  if (id < 0 || id >= JB_SCHEMA_MAX) {
    bad("state type");
  }
  jb_schemas[id].kind = JB_SJ_LIST;
  jb_schemas[id].a = elem;
}

void jb_schema_map(int32_t id, int32_t key, int32_t val) {
  if (id < 0 || id >= JB_SCHEMA_MAX) {
    bad("state type");
  }
  jb_schemas[id].kind = JB_SJ_MAP;
  jb_schemas[id].a = key;
  jb_schemas[id].b = val;
}

void jb_schema_set(int32_t id, int32_t elem) {
  if (id < 0 || id >= JB_SCHEMA_MAX) {
    bad("state type");
  }
  jb_schemas[id].kind = JB_SJ_SET;
  jb_schemas[id].a = elem;
}

void jb_schema_or(int32_t id, int32_t ok, int32_t fail) {
  if (id < 0 || id >= JB_SCHEMA_MAX) {
    bad("state type");
  }
  jb_schemas[id].kind = JB_SJ_OR;
  jb_schemas[id].a = ok;
  jb_schemas[id].b = fail;
}

void jb_schema_record(int32_t id, int32_t n) {
  if (id < 0 || id >= JB_SCHEMA_MAX || n < 0) {
    bad("state type");
  }
  if (jb_sfield_n > JB_SCHEMA_FIELDS - n) {
    bad("state type");
  }
  jb_schemas[id].kind = JB_SJ_RECORD;
  jb_schemas[id].n = n;
  jb_schemas[id].at = jb_sfield_n;
  jb_sfield_n += n;
}

void jb_schema_field(int32_t id, int32_t index, const char *name, int32_t ty) {
  JbSchema *s;
  if (id < 0 || id >= JB_SCHEMA_MAX || !name) {
    bad("state type");
  }
  s = &jb_schemas[id];
  if (s->kind != JB_SJ_RECORD || index < 0 || index >= s->n) {
    bad("state type");
  }
  jb_sfields[s->at + index].name = name;
  jb_sfields[s->at + index].ty = ty;
}

void jb_schema_enum(int32_t id, int32_t n) {
  if (id < 0 || id >= JB_SCHEMA_MAX || n < 0) {
    bad("state type");
  }
  if (jb_scase_n > JB_SCHEMA_CASES - n) {
    bad("state type");
  }
  jb_schemas[id].kind = JB_SJ_ENUM;
  jb_schemas[id].n = n;
  jb_schemas[id].at = jb_scase_n;
  jb_scase_n += n;
}

void jb_schema_case(int32_t id, int32_t index, const char *name, int32_t nfields) {
  JbSchema *s;
  if (id < 0 || id >= JB_SCHEMA_MAX || !name || nfields < 0) {
    bad("state type");
  }
  s = &jb_schemas[id];
  if (s->kind != JB_SJ_ENUM || index < 0 || index >= s->n) {
    bad("state type");
  }
  if (jb_sfield_n > JB_SCHEMA_FIELDS - nfields) {
    bad("state type");
  }
  jb_scases[s->at + index].name = name;
  jb_scases[s->at + index].n = nfields;
  jb_scases[s->at + index].at = jb_sfield_n;
  jb_sfield_n += nfields;
}

void jb_schema_case_field(int32_t id, int32_t index, int32_t field, const char *name,
                          int32_t ty) {
  JbSchema *s;
  JbSchemaCase *c;
  if (id < 0 || id >= JB_SCHEMA_MAX || !name) {
    bad("state type");
  }
  s = &jb_schemas[id];
  if (s->kind != JB_SJ_ENUM || index < 0 || index >= s->n) {
    bad("state type");
  }
  c = &jb_scases[s->at + index];
  if (field < 0 || field >= c->n) {
    bad("state type");
  }
  jb_sfields[c->at + field].name = name;
  jb_sfields[c->at + field].ty = ty;
}

void jb_rt_action_name_set(int32_t tag, const char *name, int32_t nfields) {
  if (tag < 0 || tag >= 256 || !name) {
    bad("state type");
  }
  jb_action_names[tag] = name;
  jb_action_nfields[tag] = nfields;
}

static uint32_t jb_state_u32le(const uint8_t *p) {
  return (uint32_t)p[0] | ((uint32_t)p[1] << 8) | ((uint32_t)p[2] << 16) |
         ((uint32_t)p[3] << 24);
}

/* Shared schema-driven JSON reader for action payloads and state restore. */
typedef struct {
  const char *s;
  int32_t len;
  int32_t pos;
  int32_t depth;
  const char *syn;
  const char *typ;
} JbJson;

typedef struct {
  char *p;
  int64_t len;
} JbStr;

static void jp_syn(JbJson *p) { bad(p->syn); }

static void jp_typ(JbJson *p) { bad(p->typ); }

static void jp_ws(JbJson *p) {
  while (p->pos < p->len) {
    char c = p->s[p->pos];
    if (c == ' ' || c == '\t' || c == '\n' || c == '\r') {
      p->pos++;
    } else {
      break;
    }
  }
}

static int jp_lit(JbJson *p, const char *lit) {
  size_t n = strlen(lit);
  if ((size_t)(p->len - p->pos) < n || memcmp(p->s + p->pos, lit, n) != 0) {
    return 0;
  }
  p->pos += (int32_t)n;
  return 1;
}

enum {
  JP_NONE,
  JP_NULL,
  JP_TRUE,
  JP_FALSE,
  JP_NUM,
  JP_STR,
  JP_ARR,
  JP_OBJ
};

static int jp_kind(JbJson *p) {
  char c;
  jp_ws(p);
  if (p->pos >= p->len) {
    jp_syn(p);
  }
  c = p->s[p->pos];
  if (c == '{') {
    return JP_OBJ;
  }
  if (c == '[') {
    return JP_ARR;
  }
  if (c == '"') {
    return JP_STR;
  }
  if (c == '-' || (c >= '0' && c <= '9')) {
    return JP_NUM;
  }
  if (c == 'n') {
    if (jp_lit(p, "null")) {
      return JP_NULL;
    }
    jp_syn(p);
  }
  if (c == 't') {
    if (jp_lit(p, "true")) {
      return JP_TRUE;
    }
    jp_syn(p);
  }
  if (c == 'f') {
    if (jp_lit(p, "false")) {
      return JP_FALSE;
    }
    jp_syn(p);
  }
  jp_syn(p);
  return JP_NONE;
}

static uint32_t jp_hex4(JbJson *p) {
  uint32_t v = 0;
  int k;
  if (p->len - p->pos < 4) {
    jp_syn(p);
  }
  for (k = 0; k < 4; k++) {
    char c = p->s[p->pos++];
    uint32_t d;
    if (c >= '0' && c <= '9') {
      d = (uint32_t)(c - '0');
    } else if (c >= 'a' && c <= 'f') {
      d = (uint32_t)(c - 'a' + 10);
    } else if (c >= 'A' && c <= 'F') {
      d = (uint32_t)(c - 'A' + 10);
    } else {
      jp_syn(p);
      d = 0;
    }
    v = (v << 4) | d;
  }
  return v;
}

static void jp_put_utf8(JbBuf *b, uint32_t cp) {
  char t[4];
  if (cp < 0x80) {
    t[0] = (char)cp;
    jb_buf_add(b, t, 1);
  } else if (cp < 0x800) {
    t[0] = (char)(0xc0 | (cp >> 6));
    t[1] = (char)(0x80 | (cp & 0x3f));
    jb_buf_add(b, t, 2);
  } else if (cp < 0x10000) {
    t[0] = (char)(0xe0 | (cp >> 12));
    t[1] = (char)(0x80 | ((cp >> 6) & 0x3f));
    t[2] = (char)(0x80 | (cp & 0x3f));
    jb_buf_add(b, t, 3);
  } else {
    t[0] = (char)(0xf0 | (cp >> 18));
    t[1] = (char)(0x80 | ((cp >> 12) & 0x3f));
    t[2] = (char)(0x80 | ((cp >> 6) & 0x3f));
    t[3] = (char)(0x80 | (cp & 0x3f));
    jb_buf_add(b, t, 4);
  }
}

/* Current byte must be the opening quote. */
static JbStr jp_string_raw(JbJson *p) {
  JbBuf b;
  JbStr r;
  if (p->pos >= p->len || p->s[p->pos] != '"') {
    jp_syn(p);
  }
  p->pos++;
  b.p = 0;
  b.n = 0;
  b.cap = 0;
  while (p->pos < p->len) {
    unsigned char c = (unsigned char)p->s[p->pos++];
    if (c == '"') {
      r.p = b.p;
      r.len = (int64_t)b.n;
      return r;
    }
    if (c == '\\') {
      unsigned char e;
      if (p->pos >= p->len) {
        jp_syn(p);
      }
      e = (unsigned char)p->s[p->pos++];
      if (e == '"' || e == '\\' || e == '/') {
        char ch = (char)e;
        jb_buf_add(&b, &ch, 1);
      } else if (e == 'b') {
        char ch = '\b';
        jb_buf_add(&b, &ch, 1);
      } else if (e == 'f') {
        char ch = '\f';
        jb_buf_add(&b, &ch, 1);
      } else if (e == 'n') {
        char ch = '\n';
        jb_buf_add(&b, &ch, 1);
      } else if (e == 'r') {
        char ch = '\r';
        jb_buf_add(&b, &ch, 1);
      } else if (e == 't') {
        char ch = '\t';
        jb_buf_add(&b, &ch, 1);
      } else if (e == 'u') {
        uint32_t cp = jp_hex4(p);
        if (cp >= 0xd800 && cp <= 0xdbff) {
          uint32_t lo;
          if (p->len - p->pos < 6 || p->s[p->pos] != '\\' || p->s[p->pos + 1] != 'u') {
            jp_syn(p);
          }
          p->pos += 2;
          lo = jp_hex4(p);
          if (lo < 0xdc00 || lo > 0xdfff) {
            jp_syn(p);
          }
          cp = 0x10000u + ((cp - 0xd800u) << 10) + (lo - 0xdc00u);
        } else if (cp >= 0xdc00 && cp <= 0xdfff) {
          jp_syn(p);
        }
        jp_put_utf8(&b, cp);
      } else {
        jp_syn(p);
      }
    } else if (c < 0x20) {
      jp_syn(p);
    } else {
      char ch = (char)c;
      jb_buf_add(&b, &ch, 1);
    }
  }
  jp_syn(p);
  r.p = 0;
  r.len = 0;
  return r;
}

static int jp_streq(const JbStr *a, const char *s) {
  size_t n = strlen(s);
  if ((int64_t)n != a->len) {
    return 0;
  }
  return n == 0 || memcmp(a->p, s, n) == 0;
}

static JbStr jp_object_key(JbJson *p) {
  jp_ws(p);
  if (p->pos >= p->len || p->s[p->pos] != '"') {
    jp_syn(p);
  }
  return jp_string_raw(p);
}

static void jp_expect_colon(JbJson *p) {
  jp_ws(p);
  if (p->pos >= p->len || p->s[p->pos] != ':') {
    jp_syn(p);
  }
  p->pos++;
}

static void jp_number_span(JbJson *p, int32_t *out_start, int32_t *out_end, int *has_frac,
                           int *has_exp) {
  int32_t i = p->pos;
  int32_t len = p->len;
  *has_frac = 0;
  *has_exp = 0;
  if (i < len && p->s[i] == '-') {
    i++;
  }
  if (i >= len) {
    jp_syn(p);
  }
  if (p->s[i] == '0') {
    i++;
  } else if (p->s[i] >= '1' && p->s[i] <= '9') {
    i++;
    while (i < len && p->s[i] >= '0' && p->s[i] <= '9') {
      i++;
    }
  } else {
    jp_syn(p);
  }
  if (i < len && p->s[i] == '.') {
    *has_frac = 1;
    i++;
    if (i >= len || p->s[i] < '0' || p->s[i] > '9') {
      jp_syn(p);
    }
    while (i < len && p->s[i] >= '0' && p->s[i] <= '9') {
      i++;
    }
  }
  if (i < len && (p->s[i] == 'e' || p->s[i] == 'E')) {
    *has_exp = 1;
    i++;
    if (i < len && (p->s[i] == '+' || p->s[i] == '-')) {
      i++;
    }
    if (i >= len || p->s[i] < '0' || p->s[i] > '9') {
      jp_syn(p);
    }
    while (i < len && p->s[i] >= '0' && p->s[i] <= '9') {
      i++;
    }
  }
  *out_start = p->pos;
  *out_end = i;
  p->pos = i;
}

static int64_t jp_i64_token(JbJson *p, int32_t start, int32_t end) {
  int32_t i = start;
  int neg = 0;
  uint64_t limit;
  uint64_t acc = 0;
  if (i < end && p->s[i] == '-') {
    neg = 1;
    i++;
  }
  if (i >= end) {
    jp_typ(p);
  }
  limit = neg ? (uint64_t)INT64_MAX + 1u : (uint64_t)INT64_MAX;
  for (; i < end; i++) {
    char c = p->s[i];
    uint64_t d;
    if (c < '0' || c > '9') {
      jp_typ(p);
    }
    d = (uint64_t)(c - '0');
    if (acc > limit / 10u || (acc == limit / 10u && d > limit % 10u)) {
      jp_typ(p);
    }
    acc = acc * 10u + d;
  }
  if (neg) {
    return acc == (uint64_t)INT64_MAX + 1u ? INT64_MIN : -(int64_t)acc;
  }
  return (int64_t)acc;
}

static int jp_i64_text(const char *s, int64_t n, int64_t *out) {
  int64_t i = 0;
  int neg = 0;
  uint64_t limit;
  uint64_t acc = 0;
  if (n <= 0) {
    return 0;
  }
  if (s[0] == '-') {
    neg = 1;
    i = 1;
  }
  if (i >= n) {
    return 0;
  }
  limit = neg ? (uint64_t)INT64_MAX + 1u : (uint64_t)INT64_MAX;
  for (; i < n; i++) {
    char c = s[i];
    uint64_t d;
    if (c < '0' || c > '9') {
      return 0;
    }
    d = (uint64_t)(c - '0');
    if (acc > limit / 10u || (acc == limit / 10u && d > limit % 10u)) {
      return 0;
    }
    acc = acc * 10u + d;
  }
  if (neg) {
    *out = acc == (uint64_t)INT64_MAX + 1u ? INT64_MIN : -(int64_t)acc;
  } else {
    *out = (int64_t)acc;
  }
  return 1;
}

static int jp_float_bits(JbJson *p, int32_t start, int32_t end, uint64_t *out) {
  int32_t i = start;
  int neg = 0;
  int32_t int_start;
  int32_t int_len;
  int32_t frac_start;
  int32_t frac_len = 0;
  int32_t total;
  int32_t lz;
  int32_t sig_len;
  int exp_neg = 0;
  int64_t exp = 0;
  int64_t point;
  int64_t outlen;
  int64_t k;
  int64_t pos = 0;
  char *all;
  char *digits;
  char *buf;
  if (i < end && p->s[i] == '-') {
    neg = 1;
    i++;
  }
  int_start = i;
  while (i < end && p->s[i] >= '0' && p->s[i] <= '9') {
    i++;
  }
  int_len = i - int_start;
  frac_start = i;
  if (i < end && p->s[i] == '.') {
    i++;
    frac_start = i;
    while (i < end && p->s[i] >= '0' && p->s[i] <= '9') {
      i++;
    }
    frac_len = i - frac_start;
  }
  if (i < end && (p->s[i] == 'e' || p->s[i] == 'E')) {
    i++;
    if (i < end && (p->s[i] == '+' || p->s[i] == '-')) {
      exp_neg = p->s[i] == '-';
      i++;
    }
    while (i < end && p->s[i] >= '0' && p->s[i] <= '9') {
      int d = p->s[i] - '0';
      if (exp < 100000000) {
        exp = exp * 10 + d;
      }
      i++;
    }
  }
  if (exp_neg) {
    exp = -exp;
  }
  total = int_len + frac_len;
  if (total <= 0) {
    return 0;
  }
  all = xalloc((size_t)total + 1);
  memcpy(all, p->s + int_start, (size_t)int_len);
  if (frac_len > 0) {
    memcpy(all + int_len, p->s + frac_start, (size_t)frac_len);
  }
  lz = 0;
  while (lz < total - 1 && all[lz] == '0') {
    lz++;
  }
  if (all[lz] == '0') {
    const char *z = neg ? "-0" : "0";
    return jb_parse_float_text(z, (int64_t)strlen(z), out);
  }
  point = (int64_t)int_len + exp - (int64_t)lz;
  digits = all + lz;
  sig_len = total - lz;
  while (sig_len > 1 && digits[sig_len - 1] == '0') {
    sig_len--;
  }
  if (point >= sig_len) {
    outlen = point;
  } else if (point > 0) {
    outlen = (int64_t)sig_len + 1;
  } else {
    outlen = 2 + (-point) + (int64_t)sig_len;
  }
  if (neg) {
    outlen++;
  }
  if (outlen <= 0 || outlen > 1200) {
    return 0;
  }
  buf = xalloc((size_t)outlen + 1);
  if (neg) {
    buf[pos++] = '-';
  }
  if (point >= sig_len) {
    memcpy(buf + pos, digits, (size_t)sig_len);
    pos += sig_len;
    for (k = sig_len; k < point; k++) {
      buf[pos++] = '0';
    }
  } else if (point > 0) {
    memcpy(buf + pos, digits, (size_t)point);
    pos += point;
    buf[pos++] = '.';
    memcpy(buf + pos, digits + point, (size_t)(sig_len - point));
    pos += sig_len - point;
  } else {
    buf[pos++] = '0';
    buf[pos++] = '.';
    for (k = 0; k < -point; k++) {
      buf[pos++] = '0';
    }
    memcpy(buf + pos, digits, (size_t)sig_len);
    pos += sig_len;
  }
  buf[pos] = 0;
  if (pos != outlen) {
    return 0;
  }
  return jb_parse_float_text(buf, pos, out);
}

static jb_val jp_value(JbJson *p, int32_t id);

static int jp_fields_ok(int32_t at, int32_t n) {
  return at >= 0 && n >= 0 && n <= JB_SCHEMA_FIELDS && at <= JB_SCHEMA_FIELDS - n;
}

static int jp_cases_ok(int32_t at, int32_t n) {
  return at >= 0 && n >= 0 && n <= JB_SCHEMA_CASES && at <= JB_SCHEMA_CASES - n;
}

/* Current position must be at the opening brace of an object. */
static void jp_fields(JbJson *p, const JbSchemaField *fs, int32_t n, jb_val *out) {
  unsigned char *seen = n > 0 ? xalloc((size_t)n) : 0;
  if (n > 0) {
    memset(seen, 0, (size_t)n);
  }
  p->pos++;
  jp_ws(p);
  if (p->pos < p->len && p->s[p->pos] == '}') {
    p->pos++;
  } else {
    for (;;) {
      JbStr key = jp_object_key(p);
      int32_t idx = -1;
      int32_t i;
      for (i = 0; i < n; i++) {
        if (fs[i].name && jp_streq(&key, fs[i].name)) {
          idx = i;
          break;
        }
      }
      if (idx < 0 || seen[idx]) {
        jp_typ(p);
      }
      seen[idx] = 1;
      jp_expect_colon(p);
      out[idx] = jp_value(p, fs[idx].ty);
      jp_ws(p);
      if (p->pos >= p->len) {
        jp_syn(p);
      }
      {
        char c = p->s[p->pos++];
        if (c == '}') {
          break;
        }
        if (c != ',') {
          jp_syn(p);
        }
      }
      jp_ws(p);
    }
  }
  for (int32_t i = 0; i < n; i++) {
    if (!seen[i]) {
      jp_typ(p);
    }
  }
}

static jb_val jp_map_key(JbJson *p, JbStr key, int32_t id) {
  JbSchema *s;
  if (id < 0 || id >= JB_SCHEMA_MAX) {
    jp_typ(p);
  }
  s = &jb_schemas[id];
  if (s->kind == JB_SJ_TEXT) {
    return text_val(text_new(key.p ? key.p : "", key.len));
  }
  if (s->kind == JB_SJ_INT) {
    int64_t n;
    if (!jp_i64_text(key.p ? key.p : "", key.len, &n)) {
      jp_typ(p);
    }
    return tagged(JB_INT, n);
  }
  if (s->kind == JB_SJ_BOOL) {
    if (jp_streq(&key, "true")) {
      return tagged(JB_BOOL, 1);
    }
    if (jp_streq(&key, "false")) {
      return tagged(JB_BOOL, 0);
    }
    jp_typ(p);
  }
  if (s->kind == JB_SJ_ENUM) {
    int32_t i;
    if (!jp_cases_ok(s->at, s->n)) {
      jp_typ(p);
    }
    for (i = 0; i < s->n; i++) {
      JbSchemaCase *c = &jb_scases[s->at + i];
      if (c->n == 0 && c->name && jp_streq(&key, c->name)) {
        jb_val ev;
        jb_rt_enum_new(&ev, i, 0, 0);
        return ev;
      }
    }
    jp_typ(p);
  }
  jp_typ(p);
  return tagged(JB_NOTHING, 0);
}

static jb_val jp_value_inner(JbJson *p, int32_t id) {
  JbSchema *s = &jb_schemas[id];
  jb_val v;
  switch (s->kind) {
  case JB_SJ_NOTHING:
    if (jp_kind(p) != JP_NULL) {
      jp_typ(p);
    }
    return tagged(JB_NOTHING, 0);
  case JB_SJ_BOOL: {
    int k = jp_kind(p);
    if (k == JP_TRUE) {
      return tagged(JB_BOOL, 1);
    }
    if (k == JP_FALSE) {
      return tagged(JB_BOOL, 0);
    }
    jp_typ(p);
    return tagged(JB_NOTHING, 0);
  }
  case JB_SJ_INT: {
    int32_t start;
    int32_t end;
    int has_frac;
    int has_exp;
    if (jp_kind(p) != JP_NUM) {
      jp_typ(p);
    }
    jp_number_span(p, &start, &end, &has_frac, &has_exp);
    if (has_frac || has_exp) {
      jp_typ(p);
    }
    return tagged(JB_INT, jp_i64_token(p, start, end));
  }
  case JB_SJ_FLOAT: {
    int32_t start;
    int32_t end;
    int has_frac;
    int has_exp;
    uint64_t bits = 0;
    if (jp_kind(p) != JP_NUM) {
      jp_typ(p);
    }
    jp_number_span(p, &start, &end, &has_frac, &has_exp);
    if (!jp_float_bits(p, start, end, &bits)) {
      jp_typ(p);
    }
    return tagged(JB_FLOAT, (int64_t)bits);
  }
  case JB_SJ_TEXT: {
    JbStr t;
    if (jp_kind(p) != JP_STR) {
      jp_typ(p);
    }
    t = jp_string_raw(p);
    return text_val(text_new(t.p ? t.p : "", t.len));
  }
  case JB_SJ_LIST:
  case JB_SJ_SET: {
    jb_seq *xs;
    if (jp_kind(p) != JP_ARR) {
      jp_typ(p);
    }
    p->pos++;
    xs = seq_new();
    jp_ws(p);
    if (p->pos < p->len && p->s[p->pos] == ']') {
      p->pos++;
    } else {
      for (;;) {
        jb_val item = jp_value(p, s->a);
        if (s->kind == JB_SJ_SET) {
          int64_t j;
          int dup = 0;
          for (j = 0; j < xs->len; j++) {
            if (jb_eq(xs->data[j], item)) {
              dup = 1;
              break;
            }
          }
          if (!dup) {
            seq_push(xs, item);
          }
        } else {
          seq_push(xs, item);
        }
        jp_ws(p);
        if (p->pos >= p->len) {
          jp_syn(p);
        }
        {
          char c = p->s[p->pos++];
          if (c == ']') {
            break;
          }
          if (c != ',') {
            jp_syn(p);
          }
        }
      }
    }
    return ptr_val(s->kind == JB_SJ_SET ? JB_SET : JB_LIST, xs);
  }
  case JB_SJ_MAP: {
    jb_seq *m;
    if (jp_kind(p) != JP_OBJ) {
      jp_typ(p);
    }
    p->pos++;
    m = seq_new();
    jp_ws(p);
    if (p->pos < p->len && p->s[p->pos] == '}') {
      p->pos++;
    } else {
      for (;;) {
        JbStr key = jp_object_key(p);
        jb_val kv = jp_map_key(p, key, s->a);
        jb_val vv;
        jp_expect_colon(p);
        vv = jp_value(p, s->b);
        if (map_find(m, kv) >= 0) {
          jp_typ(p);
        }
        map_append(m, kv, vv);
        jp_ws(p);
        if (p->pos >= p->len) {
          jp_syn(p);
        }
        {
          char c = p->s[p->pos++];
          if (c == '}') {
            break;
          }
          if (c != ',') {
            jp_syn(p);
          }
        }
      }
    }
    return ptr_val(JB_MAP, m);
  }
  case JB_SJ_RECORD: {
    jb_val *fields;
    if (!jp_fields_ok(s->at, s->n)) {
      jp_typ(p);
    }
    if (jp_kind(p) != JP_OBJ) {
      jp_typ(p);
    }
    fields = s->n > 0 ? xalloc((size_t)s->n * sizeof(jb_val)) : 0;
    if (s->n > 0) {
      memset(fields, 0, (size_t)s->n * sizeof(jb_val));
    }
    jp_fields(p, &jb_sfields[s->at], s->n, fields);
    jb_rt_record_new(&v, s->n, fields);
    return v;
  }
  case JB_SJ_ENUM: {
    int k = jp_kind(p);
    int32_t i;
    int32_t tag = -1;
    JbSchemaCase *found = 0;
    if (!jp_cases_ok(s->at, s->n)) {
      jp_typ(p);
    }
    if (k == JP_STR) {
      JbStr nm = jp_string_raw(p);
      for (i = 0; i < s->n; i++) {
        JbSchemaCase *c = &jb_scases[s->at + i];
        if (c->n == 0 && c->name && jp_streq(&nm, c->name)) {
          tag = i;
          break;
        }
      }
      if (tag < 0) {
        jp_typ(p);
      }
      jb_rt_enum_new(&v, tag, 0, 0);
      return v;
    }
    if (k != JP_OBJ) {
      jp_typ(p);
    }
    p->pos++;
    jp_ws(p);
    if (p->pos < p->len && p->s[p->pos] == '}') {
      jp_typ(p);
    }
    {
      JbStr nm = jp_object_key(p);
      for (i = 0; i < s->n; i++) {
        JbSchemaCase *c = &jb_scases[s->at + i];
        if (c->name && jp_streq(&nm, c->name)) {
          if (c->n == 0) {
            jp_typ(p);
          }
          found = c;
          tag = i;
          break;
        }
      }
    }
    if (!found) {
      jp_typ(p);
    }
    if (!jp_fields_ok(found->at, found->n)) {
      jp_typ(p);
    }
    jp_expect_colon(p);
    if (jp_kind(p) != JP_OBJ) {
      jp_typ(p);
    }
    {
      jb_val *fields = xalloc((size_t)found->n * sizeof(jb_val));
      memset(fields, 0, (size_t)found->n * sizeof(jb_val));
      jp_fields(p, &jb_sfields[found->at], found->n, fields);
      jp_ws(p);
      if (p->pos >= p->len) {
        jp_syn(p);
      }
      if (p->s[p->pos] == ',') {
        jp_typ(p);
      }
      if (p->s[p->pos] != '}') {
        jp_syn(p);
      }
      p->pos++;
      jb_rt_enum_new(&v, tag, found->n, fields);
      return v;
    }
  }
  case JB_SJ_OR: {
    int k = jp_kind(p);
    if (k == JP_NULL) {
      jb_rt_or_nothing(&v);
      return v;
    }
    if (k != JP_OBJ) {
      jp_typ(p);
    }
    p->pos++;
    jp_ws(p);
    if (p->pos < p->len && p->s[p->pos] == '}') {
      jp_typ(p);
    }
    {
      JbStr nm = jp_object_key(p);
      jp_expect_colon(p);
      if (jp_streq(&nm, "ok")) {
        jb_val inner = jp_value(p, s->a);
        jb_rt_or_success(&v, &inner);
      } else if (jp_streq(&nm, "failed")) {
        jb_val inner;
        if (s->b < 0) {
          jp_typ(p);
        }
        inner = jp_value(p, s->b);
        jb_rt_or_failure(&v, &inner);
      } else {
        jp_typ(p);
        v = tagged(JB_NOTHING, 0);
      }
      jp_ws(p);
      if (p->pos >= p->len) {
        jp_syn(p);
      }
      if (p->s[p->pos] == ',') {
        jp_typ(p);
      }
      if (p->s[p->pos] != '}') {
        jp_syn(p);
      }
      p->pos++;
      return v;
    }
  }
  default:
    jp_typ(p);
    return tagged(JB_NOTHING, 0);
  }
}

static jb_val jp_value(JbJson *p, int32_t id) {
  jb_val v;
  if (id < 0 || id >= JB_SCHEMA_MAX) {
    jp_typ(p);
  }
  if (jb_schemas[id].kind == 0) {
    jp_typ(p);
  }
  if (p->depth >= 64) {
    jp_typ(p);
  }
  p->depth++;
  v = jp_value_inner(p, id);
  p->depth--;
  return v;
}

static JbSchemaCase *jb_action_case(int32_t tag) {
  int32_t root = jb_contract_action_root;
  JbSchema *s;
  JbSchemaCase *c;
  if (root < 0 || root >= JB_SCHEMA_MAX) {
    return 0;
  }
  s = &jb_schemas[root];
  if (s->kind != JB_SJ_ENUM || !jp_cases_ok(s->at, s->n) || tag < 0 || tag >= s->n) {
    return 0;
  }
  c = &jb_scases[s->at + tag];
  if (!c->name || !jp_fields_ok(c->at, c->n)) {
    return 0;
  }
  return c;
}

static void jb_action_payload(jb_val *out, int32_t tag, const uint8_t *payload,
                              int32_t plen) {
  JbSchemaCase *c = jb_action_case(tag);
  int32_t nf = c ? c->n : jb_action_nfields[tag];
  JbJson p;
  p.s = (const char *)payload;
  p.len = plen;
  p.pos = 0;
  p.depth = 0;
  p.syn = "action payload";
  p.typ = "action payload";
  if (nf == 0) {
    int k;
    jp_ws(&p);
    if (p.pos >= p.len) {
      jp_typ(&p);
    }
    k = jp_kind(&p);
    if (k == JP_NULL) {
      jp_ws(&p);
      if (p.pos != p.len) {
        jp_syn(&p);
      }
      jb_rt_enum_new(out, tag, 0, 0);
      return;
    }
    if (k != JP_OBJ) {
      jp_typ(&p);
    }
    p.pos++;
    jp_ws(&p);
    if (p.pos >= p.len) {
      jp_syn(&p);
    }
    if (p.s[p.pos] != '}') {
      jp_typ(&p);
    }
    p.pos++;
    jp_ws(&p);
    if (p.pos != p.len) {
      jp_syn(&p);
    }
    jb_rt_enum_new(out, tag, 0, 0);
    return;
  }
  if (!c) {
    jp_typ(&p);
  }
  if (jp_kind(&p) != JP_OBJ) {
    jp_typ(&p);
  }
  {
    jb_val *fields = xalloc((size_t)nf * sizeof(jb_val));
    memset(fields, 0, (size_t)nf * sizeof(jb_val));
    jp_fields(&p, &jb_sfields[c->at], nf, fields);
    jp_ws(&p);
    if (p.pos != p.len) {
      jp_syn(&p);
    }
    jb_rt_enum_new(out, tag, nf, fields);
  }
}

void jb_rt_action_from_name(jb_val *out, const uint8_t *bytes, int32_t len) {
  int32_t version;
  int32_t i;
  int32_t found = -1;
  uint32_t n;
  uint32_t m = 0;
  const uint8_t *name;
  const uint8_t *payload = 0;
  int32_t plen = 0;
  if (!bytes || len < 1) {
    bad("action payload");
  }
  version = bytes[0];
  if (version == 1) {
    if (len < 5) {
      bad("action payload");
    }
    n = jb_state_u32le(bytes + 1);
    if (n != (uint32_t)(len - 5)) {
      bad("action payload");
    }
    name = bytes + 5;
    if (n > 0 && name[0] == '{') {
      bad("action payload");
    }
  } else if (version == 2) {
    int64_t off;
    if (len < 9) {
      bad("action payload");
    }
    n = jb_state_u32le(bytes + 1);
    if ((int64_t)n > (int64_t)len - 9) {
      bad("action payload");
    }
    off = 5 + (int64_t)n;
    m = jb_state_u32le(bytes + off);
    if ((int64_t)9 + (int64_t)n + (int64_t)m != (int64_t)len) {
      bad("action payload");
    }
    name = bytes + 5;
    payload = bytes + off + 4;
    plen = (int32_t)m;
  } else {
    bad("action payload");
  }
  for (i = 0; i < 256; i++) {
    const char *nm = jb_action_names[i];
    size_t nl;
    if (!nm) {
      continue;
    }
    nl = strlen(nm);
    if ((int32_t)nl == (int32_t)n && (n == 0 || memcmp(nm, name, (size_t)n) == 0)) {
      found = i;
      break;
    }
  }
  if (found < 0) {
    bad("unknown action");
  }
  if (version == 1) {
    if (jb_action_nfields[found] != 0) {
      bad("action payload");
    }
    jb_rt_enum_new(out, found, 0, 0);
    return;
  }
  jb_action_payload(out, found, payload, plen);
}

static void emit_json(JbBuf *b, jb_val v, int32_t id, int depth);

static void json_quote(JbBuf *b, const char *s, size_t n) {
  jb_add_str(b, "\"");
  if (s && n) {
    jb_add_esc(b, s, n);
  }
  jb_add_str(b, "\"");
}

static void emit_map_key(JbBuf *b, jb_val v, int32_t id, int depth) {
  JbSchema *s;
  char num[32];
  if (id < 0 || id >= JB_SCHEMA_MAX) {
    bad("state key");
  }
  s = &jb_schemas[id];
  if (s->kind == JB_SJ_TEXT) {
    jb_text *t;
    if (v.tag != JB_TEXT) {
      bad("state key");
    }
    t = v.payload ? (jb_text *)(uintptr_t)v.payload : 0;
    json_quote(b, t && t->bytes ? t->bytes : "", t && t->len > 0 ? (size_t)t->len : 0);
    return;
  }
  if (s->kind == JB_SJ_INT) {
    if (v.tag != JB_INT) {
      bad("state key");
    }
    jb_fmt_i64(num, sizeof num, v.payload);
    json_quote(b, num, strlen(num));
    return;
  }
  if (s->kind == JB_SJ_BOOL) {
    if (v.tag != JB_BOOL) {
      bad("state key");
    }
    json_quote(b, v.payload ? "true" : "false", v.payload ? 4 : 5);
    return;
  }
  if (s->kind == JB_SJ_ENUM) {
    jb_enum *e;
    JbSchemaCase *c;
    if (v.tag != JB_ENUM || !v.payload) {
      bad("state key");
    }
    e = (jb_enum *)(uintptr_t)v.payload;
    if (e->tag < 0 || e->tag >= s->n) {
      bad("state key");
    }
    c = &jb_scases[s->at + e->tag];
    if (c->n != 0 || !c->name) {
      bad("state key");
    }
    json_quote(b, c->name, strlen(c->name));
    (void)depth;
    return;
  }
  bad("state key");
}

static void emit_seq(JbBuf *b, jb_val v, int32_t elem, int depth, int want_tag) {
  jb_seq *xs;
  int64_t i;
  if (v.tag != want_tag) {
    bad("state type");
  }
  jb_add_str(b, "[");
  if (v.payload) {
    xs = (jb_seq *)(uintptr_t)v.payload;
    if (xs->data) {
      for (i = 0; i < xs->len; i++) {
        if (i) {
          jb_add_str(b, ",");
        }
        emit_json(b, xs->data[i], elem, depth + 1);
      }
    }
  }
  jb_add_str(b, "]");
}

/* noinline: emit_json recurses to depth 64. A 1400-byte buffer on that frame
 * is 89600 bytes and overflows the 64 KiB wasm32 stack. */
static __attribute__((noinline)) void emit_float(JbBuf *b, uint64_t bits) {
  char num[1400];
  jb_format_float(num, sizeof num, bits);
  if (jb_json_nonfinite(num)) {
    jb_add_str(b, "null");
  } else {
    jb_add_str(b, num);
  }
}

static void emit_json(JbBuf *b, jb_val v, int32_t id, int depth) {
  JbSchema *s;
  if (depth > 64 || id < 0 || id >= JB_SCHEMA_MAX) {
    bad("state type");
  }
  s = &jb_schemas[id];
  switch (s->kind) {
  case JB_SJ_NOTHING:
    jb_add_str(b, "null");
    return;
  case JB_SJ_BOOL:
    if (v.tag != JB_BOOL) {
      bad("state type");
    }
    jb_add_str(b, v.payload ? "true" : "false");
    return;
  case JB_SJ_INT: {
    char num[32];
    if (v.tag != JB_INT) {
      bad("state type");
    }
    jb_fmt_i64(num, sizeof num, v.payload);
    jb_add_str(b, num);
    return;
  }
  case JB_SJ_FLOAT:
    if (v.tag != JB_FLOAT) {
      bad("state type");
    }
    emit_float(b, (uint64_t)v.payload);
    return;
  case JB_SJ_TEXT: {
    jb_text *t;
    if (v.tag != JB_TEXT) {
      bad("state type");
    }
    t = v.payload ? (jb_text *)(uintptr_t)v.payload : 0;
    json_quote(b, t && t->bytes ? t->bytes : "", t && t->len > 0 ? (size_t)t->len : 0);
    return;
  }
  case JB_SJ_LIST:
    emit_seq(b, v, s->a, depth, JB_LIST);
    return;
  case JB_SJ_SET:
    emit_seq(b, v, s->a, depth, JB_SET);
    return;
  case JB_SJ_MAP: {
    jb_seq *xs;
    int64_t i;
    if (v.tag != JB_MAP) {
      bad("state type");
    }
    jb_add_str(b, "{");
    if (v.payload) {
      xs = (jb_seq *)(uintptr_t)v.payload;
      if (xs->data) {
        for (i = 0; i < xs->len; i++) {
          if (i) {
            jb_add_str(b, ",");
          }
          emit_map_key(b, xs->data[i * 2], s->a, depth + 1);
          jb_add_str(b, ":");
          emit_json(b, xs->data[i * 2 + 1], s->b, depth + 1);
        }
      }
    }
    jb_add_str(b, "}");
    return;
  }
  case JB_SJ_RECORD: {
    jb_rec *r;
    int32_t i;
    if (v.tag != JB_RECORD || (s->n > 0 && !v.payload)) {
      bad("state type");
    }
    r = v.payload ? (jb_rec *)(uintptr_t)v.payload : 0;
    if (r && r->n < s->n) {
      bad("state type");
    }
    jb_add_str(b, "{");
    for (i = 0; i < s->n; i++) {
      JbSchemaField *f = &jb_sfields[s->at + i];
      jb_val field;
      if (i) {
        jb_add_str(b, ",");
      }
      if (!f->name) {
        bad("state type");
      }
      json_quote(b, f->name, strlen(f->name));
      jb_add_str(b, ":");
      field = r && r->fields ? r->fields[i] : tagged(JB_NOTHING, 0);
      emit_json(b, field, f->ty, depth + 1);
    }
    jb_add_str(b, "}");
    return;
  }
  case JB_SJ_ENUM: {
    jb_enum *e;
    JbSchemaCase *c;
    int32_t i;
    if (v.tag != JB_ENUM || !v.payload) {
      bad("state type");
    }
    e = (jb_enum *)(uintptr_t)v.payload;
    if (e->tag < 0 || e->tag >= s->n) {
      bad("state type");
    }
    c = &jb_scases[s->at + e->tag];
    if (!c->name) {
      bad("state type");
    }
    if (c->n == 0) {
      json_quote(b, c->name, strlen(c->name));
      return;
    }
    if (e->n < c->n || !e->fields) {
      bad("state type");
    }
    jb_add_str(b, "{");
    json_quote(b, c->name, strlen(c->name));
    jb_add_str(b, ":{");
    for (i = 0; i < c->n; i++) {
      JbSchemaField *f = &jb_sfields[c->at + i];
      if (i) {
        jb_add_str(b, ",");
      }
      if (!f->name) {
        bad("state type");
      }
      json_quote(b, f->name, strlen(f->name));
      jb_add_str(b, ":");
      emit_json(b, e->fields[i], f->ty, depth + 1);
    }
    jb_add_str(b, "}}");
    return;
  }
  case JB_SJ_OR: {
    jb_or *o;
    if (v.tag != JB_OR || !v.payload) {
      jb_add_str(b, "null");
      return;
    }
    o = (jb_or *)(uintptr_t)v.payload;
    if (o->kind == 0) {
      jb_add_str(b, "null");
      return;
    }
    if (o->kind == 1) {
      jb_add_str(b, "{\"ok\":");
      emit_json(b, o->payload, s->a, depth + 1);
      jb_add_str(b, "}");
      return;
    }
    if (o->kind == 2 && s->b >= 0) {
      jb_add_str(b, "{\"failed\":");
      emit_json(b, o->payload, s->b, depth + 1);
      jb_add_str(b, "}");
      return;
    }
    bad("state type");
    return;
  }
  default:
    bad("state type");
  }
}

static void schema_num(JbBuf *b, int32_t v) {
  char num[32];
  jb_fmt_i64(num, sizeof num, (int64_t)v);
  jb_add_str(b, num);
}

static void schema_fields_json(JbBuf *b, const JbSchemaField *fs, int32_t n) {
  int32_t i;
  jb_add_str(b, "[");
  for (i = 0; i < n; i++) {
    if (i) {
      jb_add_str(b, ",");
    }
    if (!fs[i].name) {
      bad("state type");
    }
    jb_add_str(b, "{\"name\":");
    json_quote(b, fs[i].name, strlen(fs[i].name));
    jb_add_str(b, ",\"type\":");
    schema_num(b, fs[i].ty);
    jb_add_str(b, "}");
  }
  jb_add_str(b, "]");
}

static void schema_type_json(JbBuf *b, int32_t id) {
  JbSchema *s = &jb_schemas[id];
  switch (s->kind) {
  case JB_SJ_INT:
    jb_add_str(b, "{\"kind\":\"Int\"}");
    return;
  case JB_SJ_FLOAT:
    jb_add_str(b, "{\"kind\":\"Float\"}");
    return;
  case JB_SJ_BOOL:
    jb_add_str(b, "{\"kind\":\"Bool\"}");
    return;
  case JB_SJ_TEXT:
    jb_add_str(b, "{\"kind\":\"Text\"}");
    return;
  case JB_SJ_NOTHING:
    jb_add_str(b, "{\"kind\":\"Nothing\"}");
    return;
  case JB_SJ_LIST:
    jb_add_str(b, "{\"kind\":\"List\",\"of\":");
    schema_num(b, s->a);
    jb_add_str(b, "}");
    return;
  case JB_SJ_SET:
    jb_add_str(b, "{\"kind\":\"Set\",\"of\":");
    schema_num(b, s->a);
    jb_add_str(b, "}");
    return;
  case JB_SJ_MAP:
    jb_add_str(b, "{\"kind\":\"Map\",\"key\":");
    schema_num(b, s->a);
    jb_add_str(b, ",\"value\":");
    schema_num(b, s->b);
    jb_add_str(b, "}");
    return;
  case JB_SJ_OR:
    jb_add_str(b, "{\"kind\":\"Or\",\"ok\":");
    schema_num(b, s->a);
    jb_add_str(b, ",\"failed\":");
    if (s->b >= 0) {
      schema_num(b, s->b);
    } else {
      jb_add_str(b, "null");
    }
    jb_add_str(b, "}");
    return;
  case JB_SJ_RECORD: {
    if (!jp_fields_ok(s->at, s->n)) {
      bad("state type");
    }
    jb_add_str(b, "{\"kind\":\"Record\"");
    if (s->name) {
      jb_add_str(b, ",\"name\":");
      json_quote(b, s->name, strlen(s->name));
    }
    jb_add_str(b, ",\"fields\":");
    schema_fields_json(b, &jb_sfields[s->at], s->n);
    jb_add_str(b, "}");
    return;
  }
  case JB_SJ_ENUM: {
    int32_t i;
    if (!jp_cases_ok(s->at, s->n)) {
      bad("state type");
    }
    jb_add_str(b, "{\"kind\":\"Enum\"");
    if (s->name) {
      jb_add_str(b, ",\"name\":");
      json_quote(b, s->name, strlen(s->name));
    }
    jb_add_str(b, ",\"cases\":[");
    for (i = 0; i < s->n; i++) {
      JbSchemaCase *c = &jb_scases[s->at + i];
      if (i) {
        jb_add_str(b, ",");
      }
      if (!c->name || !jp_fields_ok(c->at, c->n)) {
        bad("state type");
      }
      jb_add_str(b, "{\"name\":");
      json_quote(b, c->name, strlen(c->name));
      jb_add_str(b, ",\"fields\":");
      schema_fields_json(b, &jb_sfields[c->at], c->n);
      jb_add_str(b, "}");
    }
    jb_add_str(b, "]}");
    return;
  }
  default:
    bad("state type");
  }
}

void jb_rt_contract(int32_t state_root, int32_t action_root, int32_t request_root) {
  JbBuf b;
  unsigned char *buf;
  int32_t i;
  jb_contract_state_root = state_root;
  jb_contract_action_root = action_root;
  jb_contract_request_root = request_root;
  b.p = 0;
  b.n = 0;
  b.cap = 0;
  jb_add_str(&b, "{\"version\":1,\"state\":");
  schema_num(&b, state_root);
  jb_add_str(&b, ",\"action\":");
  schema_num(&b, action_root);
  jb_add_str(&b, ",\"request\":");
  if (request_root < 0) {
    jb_add_str(&b, "null");
  } else {
    schema_num(&b, request_root);
  }
  jb_add_str(&b, ",\"types\":[");
  for (i = 0; i < JB_SCHEMA_MAX; i++) {
    if (i) {
      jb_add_str(&b, ",");
    }
    if (jb_schemas[i].kind == 0) {
      jb_add_str(&b, "null");
    } else {
      schema_type_json(&b, i);
    }
  }
  jb_add_str(&b, "]}");
  if (b.n > 0x7ffffffe) {
    bad("state too long");
  }
  buf = xalloc(b.n + 1);
  buf[0] = 1;
  if (b.n && b.p) {
    memcpy(buf + 1, b.p, b.n);
  }
  jb_schema(buf, (int32_t)(b.n + 1));
}

#ifdef JB_HAS_STORE
void jb_rt_store_retain(jb_val *v);
__attribute__((weak)) void jb_store_emit(void);

void jb_restore(const uint8_t *bytes, int32_t len) {
  JbJson p;
  jb_val v;
  if (!jb_store_live) {
    bad("restore before entry");
  }
  if (len < 0 || len > 65536) {
    bad("restore too long");
  }
  if (len < 2 || !bytes || bytes[0] != 1) {
    bad("restore layout");
  }
  p.s = (const char *)bytes + 1;
  p.len = len - 1;
  p.pos = 0;
  p.depth = 0;
  p.syn = "restore layout";
  p.typ = "state type";
  v = jp_value(&p, jb_contract_state_root);
  jp_ws(&p);
  if (p.pos != p.len) {
    bad("restore layout");
  }
  jb_rt_store_retain(&v);
  if (jb_store_emit) {
    jb_store_emit();
  }
  jb_rt_scratch_reset();
}
#endif

void jb_rt_emit_effects(jb_val *v, int32_t root) {
  JbBuf b;
  unsigned char *buf;
  b.p = 0;
  b.n = 0;
  b.cap = 0;
  emit_json(&b, *v, root, 0);
  if (b.n > 0x7ffffffe) {
    bad("state too long");
  }
  buf = xalloc(b.n + 1);
  buf[0] = 1;
  if (b.n && b.p) {
    memcpy(buf + 1, b.p, b.n);
  }
  jb_effects(buf, (int32_t)(b.n + 1));
}

void jb_rt_emit_state(jb_val *v, int32_t root) {
  JbBuf b;
  unsigned char *buf;
  b.p = 0;
  b.n = 0;
  b.cap = 0;
  emit_json(&b, *v, root, 0);
  if (b.n > 0x7ffffffe) {
    bad("state too long");
  }
  buf = xalloc(b.n + 1);
  buf[0] = 1;
  if (b.n && b.p) {
    memcpy(buf + 1, b.p, b.n);
  }
  jb_state(buf, (int32_t)(b.n + 1));
}
