/* Typed State snapshots. Included from rt_more.c under JB_LINK_STATE.
 * Byte 0 of the buffer is format version 1. The rest is compact UTF-8 JSON.
 * The host must copy those bytes before jb_state returns: the next snapshot
 * reuses this scratch buffer. */

#ifdef JB_FREESTANDING
__attribute__((import_module("jb"), import_name("jb_state"))) void
jb_state(const void *p, int32_t n);
#else
__attribute__((weak)) void jb_state(const void *p, int32_t n) {
  (void)p;
  (void)n;
}
#endif

#ifdef JB_FREESTANDING
__attribute__((import_module("jb"), import_name("jb_view"))) void
jb_view(const void *p, int32_t n);
#else
__attribute__((weak)) void jb_view(const void *p, int32_t n) {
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

void jb_rt_action_from_name(jb_val *out, const uint8_t *bytes, int32_t len) {
  int32_t i;
  if (len < 0) {
    bad("event layout");
  }
  if (len > 0 && bytes && bytes[0] == '{') {
    bad("action payload");
  }
  for (i = 0; i < 256; i++) {
    const char *name = jb_action_names[i];
    size_t n;
    if (!name) {
      continue;
    }
    n = strlen(name);
    if ((int32_t)n == len && (n == 0 || (bytes && memcmp(name, bytes, n) == 0))) {
      if (jb_action_nfields[i] != 0) {
        bad("action payload");
      }
      jb_rt_enum_new(out, i, 0, 0);
      return;
    }
  }
  bad("unknown action");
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


static void jb_view_i32(JbBuf *b, int32_t n) {
  char num[32];
  jb_fmt_i64(num, sizeof num, (int64_t)n);
  jb_add_str(b, num);
}

static void jb_emit_schema_ty(JbBuf *b, int32_t id) {
  JbSchema *s;
  if (id < 0 || id >= JB_SCHEMA_MAX) {
    bad("state type");
  }
  s = &jb_schemas[id];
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
  case JB_SJ_SET:
    jb_add_str(b, s->kind == JB_SJ_LIST ? "{\"kind\":\"List\",\"of\":" : "{\"kind\":\"Set\",\"of\":");
    jb_view_i32(b, s->a);
    jb_add_str(b, "}");
    return;
  case JB_SJ_MAP:
    jb_add_str(b, "{\"kind\":\"Map\",\"key\":");
    jb_view_i32(b, s->a);
    jb_add_str(b, ",\"value\":");
    jb_view_i32(b, s->b);
    jb_add_str(b, "}");
    return;
  case JB_SJ_OR:
    jb_add_str(b, "{\"kind\":\"Or\",\"ok\":");
    jb_view_i32(b, s->a);
    jb_add_str(b, ",\"failed\":");
    if (s->b < 0) {
      jb_add_str(b, "null");
    } else {
      jb_view_i32(b, s->b);
    }
    jb_add_str(b, "}");
    return;
  case JB_SJ_RECORD: {
    int32_t i;
    jb_add_str(b, "{\"kind\":\"Record\",\"fields\":[");
    for (i = 0; i < s->n; i++) {
      JbSchemaField *f = &jb_sfields[s->at + i];
      if (i) {
        jb_add_str(b, ",");
      }
      if (!f->name) {
        bad("state type");
      }
      jb_add_str(b, "{\"name\":");
      json_quote(b, f->name, strlen(f->name));
      jb_add_str(b, ",\"type\":");
      jb_view_i32(b, f->ty);
      jb_add_str(b, "}");
    }
    jb_add_str(b, "]}");
    return;
  }
  case JB_SJ_ENUM: {
    int32_t i;
    jb_add_str(b, "{\"kind\":\"Enum\",\"cases\":[");
    for (i = 0; i < s->n; i++) {
      JbSchemaCase *c = &jb_scases[s->at + i];
      int32_t j;
      if (i) {
        jb_add_str(b, ",");
      }
      if (!c->name) {
        bad("state type");
      }
      jb_add_str(b, "{\"name\":");
      json_quote(b, c->name, strlen(c->name));
      jb_add_str(b, ",\"fields\":[");
      for (j = 0; j < c->n; j++) {
        JbSchemaField *f = &jb_sfields[c->at + j];
        if (j) {
          jb_add_str(b, ",");
        }
        if (!f->name) {
          bad("state type");
        }
        jb_add_str(b, "{\"name\":");
        json_quote(b, f->name, strlen(f->name));
        jb_add_str(b, ",\"type\":");
        jb_view_i32(b, f->ty);
        jb_add_str(b, "}");
      }
      jb_add_str(b, "]}");
    }
    jb_add_str(b, "]}");
    return;
  }
  default:
    bad("state type");
  }
}

/* Byte 0 is format version 1. Bytes 1..5 are the little-endian schema length.
 * The schema JSON and the typed view JSON follow. The host copies the bytes
 * before this call returns. */
void jb_rt_emit_view(jb_val *v, int32_t root) {
  JbBuf s;
  JbBuf vb;
  unsigned char *buf;
  int32_t slen;
  int32_t n;
  int i;
  if (root < 0 || root >= JB_SCHEMA_MAX) {
    bad("state type");
  }
  s.p = 0;
  s.n = 0;
  s.cap = 0;
  jb_add_str(&s, "{\"version\":1,\"root\":");
  jb_view_i32(&s, root);
  jb_add_str(&s, ",\"types\":[");
  for (i = 0; i < JB_SCHEMA_MAX; i++) {
    if (i) {
      jb_add_str(&s, ",");
    }
    if (jb_schemas[i].kind == 0) {
      jb_add_str(&s, "null");
    } else {
      jb_emit_schema_ty(&s, i);
    }
  }
  jb_add_str(&s, "]}");
  vb.p = 0;
  vb.n = 0;
  vb.cap = 0;
  emit_json(&vb, *v, root, 0);
  if (s.n > 0x7fffffff - 5 || vb.n > 0x7fffffff - 5 - s.n) {
    bad("view too long");
  }
  slen = (int32_t)s.n;
  n = (int32_t)(5 + s.n + vb.n);
  buf = xalloc((size_t)n);
  buf[0] = 1;
  buf[1] = (unsigned char)(slen & 0xff);
  buf[2] = (unsigned char)((slen >> 8) & 0xff);
  buf[3] = (unsigned char)((slen >> 16) & 0xff);
  buf[4] = (unsigned char)((slen >> 24) & 0xff);
  if (s.n && s.p) {
    memcpy(buf + 5, s.p, s.n);
  }
  if (vb.n && vb.p) {
    memcpy(buf + 5 + s.n, vb.p, vb.n);
  }
  jb_view(buf, n);
}
