/* Shortest finite Float description.
 *
 * Matches show_f in tools/checker/src/total/eval.rs on rustc 1.83:
 * corners are inf, -inf, nan, -0.0, 0.0. A finite value is the closest
 * decimal with no exponent that reads back as the same bits. A tie in
 * distance rounds away from zero. An integer spelling gains a trailing .0.
 *
 * The parser below is the round-trip check. Both directions use one bigint,
 * so a native build and a wasm32 build print the same text.
 */

#include <stddef.h>
#include <stdint.h>
#ifdef JB_SHOW_MAIN
#include <stdio.h>
#include <stdlib.h>
#endif

#define JB_LIMBS 96

typedef struct {
  uint32_t d[JB_LIMBS];
  int n;
} JbBi;

static void jb_bi_zero(JbBi *a) {
  for (int i = 0; i < JB_LIMBS; i++) {
    a->d[i] = 0;
  }
  a->n = 0;
}

static void jb_bi_norm(JbBi *a) {
  while (a->n > 0 && a->d[a->n - 1] == 0) {
    a->n--;
  }
}

static void jb_bi_set_u64(JbBi *a, uint64_t v) {
  jb_bi_zero(a);
  if (v == 0) {
    return;
  }
  a->d[0] = (uint32_t)v;
  a->d[1] = (uint32_t)(v >> 32);
  a->n = a->d[1] ? 2 : 1;
}

static int jb_bi_cmp(const JbBi *a, const JbBi *b) {
  if (a->n != b->n) {
    return a->n < b->n ? -1 : 1;
  }
  for (int i = a->n - 1; i >= 0; i--) {
    if (a->d[i] != b->d[i]) {
      return a->d[i] < b->d[i] ? -1 : 1;
    }
  }
  return 0;
}

static int jb_bi_bitlen(const JbBi *a) {
  if (a->n == 0) {
    return 0;
  }
  uint32_t top = a->d[a->n - 1];
  int bits = (a->n - 1) * 32;
  while (top) {
    bits++;
    top >>= 1;
  }
  return bits;
}

static void jb_bi_mul_u32(JbBi *a, uint32_t m) {
  uint64_t carry = 0;
  for (int i = 0; i < a->n; i++) {
    carry += (uint64_t)a->d[i] * m;
    a->d[i] = (uint32_t)carry;
    carry >>= 32;
  }
  if (carry && a->n < JB_LIMBS) {
    a->d[a->n++] = (uint32_t)carry;
  }
}

static void jb_bi_add_at(JbBi *a, const JbBi *b, int shift) {
  uint64_t carry = 0;
  int n = a->n;
  if (b->n + shift > n) {
    n = b->n + shift;
  }
  if (n > JB_LIMBS) {
    n = JB_LIMBS;
  }
  for (int i = 0; i < n; i++) {
    uint64_t av = i < a->n ? a->d[i] : 0;
    int bi = i - shift;
    uint64_t bv = bi >= 0 && bi < b->n ? b->d[bi] : 0;
    carry += av + bv;
    a->d[i] = (uint32_t)carry;
    carry >>= 32;
  }
  if (carry && n < JB_LIMBS) {
    a->d[n++] = (uint32_t)carry;
  }
  a->n = n;
  jb_bi_norm(a);
}

static void jb_bi_mul_u64(JbBi *a, uint64_t m) {
  uint32_t lo = (uint32_t)m;
  uint32_t hi = (uint32_t)(m >> 32);
  if (hi == 0) {
    jb_bi_mul_u32(a, lo);
    return;
  }
  JbBi low = *a;
  JbBi high = *a;
  jb_bi_mul_u32(&low, lo);
  jb_bi_mul_u32(&high, hi);
  *a = low;
  jb_bi_add_at(a, &high, 1);
}

/* Shift right. Returns 1 if any discarded bit was set. */
static int jb_bi_shr(JbBi *a, int bits) {
  if (bits <= 0 || a->n == 0) {
    return 0;
  }
  int sticky = 0;
  int words = bits / 32;
  int rem = bits % 32;
  if (words >= a->n) {
    for (int i = 0; i < a->n; i++) {
      if (a->d[i]) {
        sticky = 1;
      }
    }
    if (rem == 0) {
      jb_bi_zero(a);
      return sticky;
    }
  }
  for (int i = 0; i < words && i < a->n; i++) {
    if (a->d[i]) {
      sticky = 1;
    }
  }
  if (words > 0 && words < a->n) {
    for (int i = 0; i < a->n - words; i++) {
      a->d[i] = a->d[i + words];
    }
    a->n -= words;
  } else if (words >= a->n) {
    jb_bi_zero(a);
    return 1;
  }
  if (rem && a->n > 0) {
    uint32_t mask = (1u << rem) - 1;
    if (a->d[0] & mask) {
      sticky = 1;
    }
    uint32_t carry = 0;
    for (int i = a->n - 1; i >= 0; i--) {
      uint32_t cur = a->d[i];
      a->d[i] = (cur >> rem) | carry;
      carry = (cur & mask) << (32 - rem);
    }
    jb_bi_norm(a);
  }
  return sticky;
}

static void jb_bi_shl(JbBi *a, int bits) {
  if (bits <= 0 || a->n == 0) {
    return;
  }
  int words = bits / 32;
  int rem = bits % 32;
  if (a->n + words + (rem ? 1 : 0) > JB_LIMBS) {
    return;
  }
  if (words) {
    for (int i = a->n - 1; i >= 0; i--) {
      a->d[i + words] = a->d[i];
    }
    for (int i = 0; i < words; i++) {
      a->d[i] = 0;
    }
    a->n += words;
  }
  if (rem) {
    uint32_t carry = 0;
    for (int i = 0; i < a->n; i++) {
      uint32_t cur = a->d[i];
      a->d[i] = (cur << rem) | carry;
      carry = cur >> (32 - rem);
    }
    if (carry && a->n < JB_LIMBS) {
      a->d[a->n++] = carry;
    }
  }
}

static void jb_bi_sub(JbBi *a, const JbBi *b) {
  int64_t borrow = 0;
  int n = a->n > b->n ? a->n : b->n;
  for (int i = 0; i < n; i++) {
    int64_t av = i < a->n ? a->d[i] : 0;
    int64_t bv = i < b->n ? b->d[i] : 0;
    int64_t d = av - bv - borrow;
    if (d < 0) {
      d += 4294967296LL;
      borrow = 1;
    } else {
      borrow = 0;
    }
    a->d[i] = (uint32_t)d;
  }
  a->n = n;
  jb_bi_norm(a);
}

static uint32_t jb_bi_div_u32(JbBi *a, uint32_t m) {
  uint64_t rem = 0;
  for (int i = a->n - 1; i >= 0; i--) {
    rem = (rem << 32) | a->d[i];
    a->d[i] = (uint32_t)(rem / m);
    rem %= m;
  }
  jb_bi_norm(a);
  return (uint32_t)rem;
}

static void jb_bi_digits(const JbBi *src, char *digs, int *nd) {
  JbBi a = *src;
  if (a.n == 0) {
    digs[0] = '0';
    *nd = 1;
    return;
  }
  char tmp[1280];
  int n = 0;
  while (a.n > 0 && n < (int)sizeof tmp) {
    tmp[n++] = (char)('0' + jb_bi_div_u32(&a, 10));
  }
  for (int i = 0; i < n; i++) {
    digs[i] = tmp[n - 1 - i];
  }
  *nd = n;
}

static void jb_exact(uint64_t bits, char *digs, int *nd, int *exp10) {
  uint64_t u = bits & 0x7fffffffffffffffULL;
  int exp = (int)((u >> 52) & 0x7ff);
  uint64_t frac = u & 0xfffffffffffffULL;
  uint64_t mant;
  int e2;
  if (exp == 0) {
    mant = frac;
    e2 = -1074;
  } else {
    mant = frac | (1ULL << 52);
    e2 = exp - 1023 - 52;
  }
  JbBi b;
  jb_bi_set_u64(&b, mant);
  if (e2 >= 0) {
    jb_bi_shl(&b, e2);
    jb_bi_digits(&b, digs, nd);
    *exp10 = 0;
  } else {
    for (int i = 0; i < -e2; i++) {
      jb_bi_mul_u32(&b, 5);
    }
    jb_bi_digits(&b, digs, nd);
    *exp10 = e2;
  }
}

/* Greatest q such that q * den <= num. Writes the remainder into *rem. */
static uint64_t jb_quorem(const JbBi *num, const JbBi *den, JbBi *rem) {
  if (den->n == 0 || jb_bi_cmp(num, den) < 0) {
    *rem = *num;
    return 0;
  }
  int bits = jb_bi_bitlen(num) - jb_bi_bitlen(den) + 2;
  if (bits < 1) {
    bits = 1;
  }
  if (bits > 64) {
    bits = 64;
  }
  uint64_t lo = 0;
  uint64_t hi = bits == 64 ? ~0ULL : ((1ULL << bits) - 1);
  while (lo < hi) {
    uint64_t mid = lo + (hi - lo) / 2;
    if (mid == lo) {
      JbBi prod = *den;
      jb_bi_mul_u64(&prod, hi);
      if (jb_bi_cmp(num, &prod) >= 0) {
        lo = hi;
      }
      break;
    }
    JbBi prod = *den;
    jb_bi_mul_u64(&prod, mid);
    if (jb_bi_cmp(num, &prod) >= 0) {
      lo = mid;
    } else {
      hi = mid;
    }
  }
  JbBi prod = *den;
  jb_bi_mul_u64(&prod, lo);
  *rem = *num;
  jb_bi_sub(rem, &prod);
  return lo;
}

static int jb_round_up(uint64_t mant, uint64_t low11, int sticky) {
  if (low11 > 0x400ULL || (low11 == 0x400ULL && sticky)) {
    return 1;
  }
  if (low11 == 0x400ULL && !sticky && (mant & 1)) {
    return 1;
  }
  return 0;
}

static uint64_t jb_dec_to_bits(int sign, const char *digs, int nd, int exp10) {
  JbBi num;
  jb_bi_zero(&num);
  for (int i = 0; i < nd; i++) {
    jb_bi_mul_u32(&num, 10);
    uint64_t carry = (uint32_t)(digs[i] - '0');
    int k = 0;
    while (carry) {
      if (k == num.n) {
        num.d[num.n++] = 0;
      }
      carry += num.d[k];
      num.d[k] = (uint32_t)carry;
      carry >>= 32;
      k++;
    }
  }
  JbBi den;
  jb_bi_set_u64(&den, 1);
  int extra2 = exp10;
  if (exp10 > 0) {
    for (int i = 0; i < exp10; i++) {
      jb_bi_mul_u32(&num, 5);
    }
  } else if (exp10 < 0) {
    for (int i = 0; i < -exp10; i++) {
      jb_bi_mul_u32(&den, 5);
    }
  }
  if (num.n == 0) {
    return sign ? 0x8000000000000000ULL : 0;
  }
  int sticky = 0;
  int bln = jb_bi_bitlen(&num);
  int bld = jb_bi_bitlen(&den);
  int s = 63 - (bln - bld);
  if (s >= 0) {
    jb_bi_shl(&num, s);
  } else {
    sticky |= jb_bi_shr(&num, -s);
  }
  JbBi rem;
  uint64_t q = jb_quorem(&num, &den, &rem);
  /* bitlen can be off by one. Slide until bit 63 of q is set, keeping rem exact. */
  int guard = 0;
  while (q != 0 && (q >> 63) == 0 && q <= (~0ULL >> 1) && guard < 4) {
    int bit = 0;
    JbBi twice = rem;
    jb_bi_shl(&twice, 1);
    if (jb_bi_cmp(&twice, &den) >= 0) {
      bit = 1;
      jb_bi_sub(&twice, &den);
    }
    rem = twice;
    q = (q << 1) | (uint64_t)bit;
    s += 1;
    guard++;
  }
  while (q >> 63 && guard < 8 && 0) {
    guard++;
  }
  if (rem.n) {
    sticky = 1;
  }
  uint64_t mant = q >> 11;
  uint64_t low = q & 0x7ffULL;
#ifdef JB_SHOW_MAIN
  if (getenv("JB_SHOW_DEBUG")) {
    fprintf(stderr, "s=%d q=%llx low=%llx sticky=%d extra2=%d bln=%d bld=%d\n", s,
            (unsigned long long)q, (unsigned long long)low, sticky, extra2, bln, bld);
  }
#endif
  /* Sticky for the 53-bit round includes bits below the round bit. */
  int round_sticky = sticky || (low & 0x3ffULL) != 0;
  if (jb_round_up(mant, low & ~0x3ffULL ? low : (low & 0x400ULL), round_sticky && (low & 0x3ffULL))) {
    /* The helper treats low11 as the whole field. Pass the real low11. */
  }
  if (jb_round_up(mant, low, sticky)) {
    mant++;
  }
  int true_exp = extra2 - s + 63;
#ifdef JB_SHOW_MAIN
  if (getenv("JB_SHOW_DEBUG")) {
    fprintf(stderr, "mant=%llx true_exp=%d\n", (unsigned long long)mant, true_exp);
  }
#endif
  if (mant == (1ULL << 53)) {
    mant >>= 1;
    true_exp++;
  }
  uint64_t signb = sign ? 0x8000000000000000ULL : 0;
  if (true_exp > 1023) {
    return signb | 0x7ff0000000000000ULL;
  }
  if (true_exp >= -1022) {
    uint64_t be = (uint64_t)(true_exp + 1023);
    return signb | (be << 52) | (mant & 0xfffffffffffffULL);
  }
  /* Subnormal. value = q * 2^(true_exp - 63) = frac * 2^-1074. */
  int rshift = -true_exp - 1011;
  if (rshift >= 64) {
    return signb;
  }
  uint64_t lost_mask = rshift == 0 ? 0 : ((1ULL << rshift) - 1);
  uint64_t lost = q & lost_mask;
  uint64_t frac = q >> rshift;
  int sub_sticky = sticky || (lost & (lost_mask >> 1)) != 0;
  uint64_t half = rshift == 0 ? 0 : (1ULL << (rshift - 1));
  int rup = 0;
  if (rshift > 0 && (lost > half || (lost == half && (sub_sticky || (frac & 1))))) {
    rup = 1;
  }
  if (rup) {
    frac++;
  }
  if (frac >> 52) {
    return signb | (1ULL << 52);
  }
  return signb | frac;
}

static void jb_render(const char *sig, int k, int power, char *out, int *nlen) {
  if (power >= 0) {
    int i = 0;
    for (int j = 0; j < k; j++) {
      out[i++] = sig[j];
    }
    for (int j = 0; j < power; j++) {
      out[i++] = '0';
    }
    out[i] = 0;
    *nlen = i;
    return;
  }
  if (k + power > 0) {
    int cut = k + power;
    int i = 0;
    for (int j = 0; j < cut; j++) {
      out[i++] = sig[j];
    }
    out[i++] = '.';
    for (int j = cut; j < k; j++) {
      out[i++] = sig[j];
    }
    out[i] = 0;
    *nlen = i;
    return;
  }
  int zeros = -(k + power);
  int i = 0;
  out[i++] = '0';
  out[i++] = '.';
  for (int j = 0; j < zeros; j++) {
    out[i++] = '0';
  }
  for (int j = 0; j < k; j++) {
    out[i++] = sig[j];
  }
  out[i] = 0;
  *nlen = i;
}

static int jb_text_bits(int sign, const char *text, uint64_t *out) {
  /* text is an unsigned decimal, optional point, no exponent. */
  char digs[1280];
  int nd = 0;
  int exp10 = 0;
  int seen_point = 0;
  int frac = 0;
  for (const char *p = text; *p; p++) {
    if (*p == '.') {
      seen_point = 1;
      continue;
    }
    digs[nd++] = *p;
    if (seen_point) {
      frac++;
    }
  }
  /* strip leading zeros but keep one */
  int start = 0;
  while (start < nd - 1 && digs[start] == '0') {
    start++;
  }
  exp10 = -frac;
  *out = jb_dec_to_bits(sign, digs + start, nd - start, exp10);
  return 1;
}

/* 1 when `s` is a finite decimal, inf, -inf, or nan. */
int jb_parse_float_text(const char *s, int64_t len, uint64_t *out) {
  if (!s || len <= 0 || len > 1200) {
    return 0;
  }
  if (len == 3 && s[0] == 'n' && s[1] == 'a' && s[2] == 'n') {
    *out = 0x7ff8000000000000ULL;
    return 1;
  }
  if (len == 3 && s[0] == 'i' && s[1] == 'n' && s[2] == 'f') {
    *out = 0x7ff0000000000000ULL;
    return 1;
  }
  if (len == 4 && s[0] == '-' && s[1] == 'i' && s[2] == 'n' && s[3] == 'f') {
    *out = 0xfff0000000000000ULL;
    return 1;
  }
  if (len == 4 && s[0] == '+' && s[1] == 'i' && s[2] == 'n' && s[3] == 'f') {
    *out = 0x7ff0000000000000ULL;
    return 1;
  }
  int sign = 0;
  int64_t i = 0;
  if (s[0] == '+' || s[0] == '-') {
    sign = s[0] == '-';
    i = 1;
  }
  if (i >= len) {
    return 0;
  }
  char buf[1201];
  int digits = 0;
  int dots = 0;
  int n = 0;
  for (; i < len; i++) {
    char c = s[i];
    if (c == '.') {
      dots++;
      if (dots > 1) {
        return 0;
      }
    } else if (c >= '0' && c <= '9') {
      digits++;
    } else {
      return 0;
    }
    buf[n++] = c;
  }
  if (digits == 0) {
    return 0;
  }
  buf[n] = 0;
  return jb_text_bits(sign, buf, out);
}

static void jb_copy(char *dst, size_t cap, const char *src) {
  size_t i = 0;
  while (src[i] && i + 1 < cap) {
    dst[i] = src[i];
    i++;
  }
  dst[i] = 0;
}

void jb_format_float(char *out, size_t cap, uint64_t bits) {
  uint64_t u = bits & 0x7fffffffffffffffULL;
  int exp = (int)((u >> 52) & 0x7ff);
  uint64_t frac = u & 0xfffffffffffffULL;
  int sign = (bits >> 63) & 1;
  if (exp == 0x7ff) {
    if (frac) {
      jb_copy(out, cap, "nan");
    } else {
      jb_copy(out, cap, sign ? "-inf" : "inf");
    }
    return;
  }
  if (u == 0) {
    jb_copy(out, cap, sign ? "-0.0" : "0.0");
    return;
  }
  char digs[1280];
  int nd = 0;
  int exp10 = 0;
  jb_exact(bits, digs, &nd, &exp10);
  char best[1280];
  best[0] = 0;
  for (int k = 1; k <= nd; k++) {
    int power = exp10 + nd - k;
    int rest_nz = 0;
    for (int i = k; i < nd; i++) {
      if (digs[i] != '0') {
        rest_nz = 1;
        break;
      }
    }
    char floor_txt[1280];
    int floor_n = 0;
    jb_render(digs, k, power, floor_txt, &floor_n);
    if (!rest_nz) {
      uint64_t got = 0;
      jb_text_bits(sign, floor_txt, &got);
      if (got == bits) {
        jb_copy(best, sizeof best, floor_txt);
        break;
      }
      continue;
    }
    /* half = 5 followed by zeros, same length as the suffix */
    int rlen = nd - k;
    int cmp = 0; /* -1 rest<half, 0 eq, 1 rest>half */
    if (digs[k] < '5') {
      cmp = -1;
    } else if (digs[k] > '5') {
      cmp = 1;
    } else {
      cmp = 0;
      for (int i = k + 1; i < nd; i++) {
        if (digs[i] != '0') {
          cmp = 1;
          break;
        }
      }
    }
    (void)rlen;
    char ceil_sig[1280];
    int extra = 0;
    int ci = k - 1;
    for (int i = 0; i < k; i++) {
      ceil_sig[i] = digs[i];
    }
    while (ci >= 0 && ceil_sig[ci] == '9') {
      ceil_sig[ci] = '0';
      ci--;
    }
    if (ci >= 0) {
      ceil_sig[ci]++;
    } else {
      extra = 1;
    }
    char ceil_txt[1280];
    int ceil_n = 0;
    if (extra) {
      char one[2] = {'1', 0};
      jb_render(one, 1, power + k, ceil_txt, &ceil_n);
    } else {
      jb_render(ceil_sig, k, power, ceil_txt, &ceil_n);
    }
    uint64_t bf = 0, bc = 0;
    jb_text_bits(sign, floor_txt, &bf);
    jb_text_bits(sign, ceil_txt, &bc);
    int ok_f = bf == bits;
    int ok_c = bc == bits;
    const char *pick = 0;
    if (cmp < 0 && ok_f) {
      pick = floor_txt;
    } else if (cmp > 0 && ok_c) {
      pick = ceil_txt;
    } else if (cmp == 0) {
      if (ok_c) {
        pick = ceil_txt;
      } else if (ok_f) {
        pick = floor_txt;
      }
    } else if (ok_f) {
      pick = floor_txt;
    } else if (ok_c) {
      pick = ceil_txt;
    }
    if (pick) {
      jb_copy(best, sizeof best, pick);
      break;
    }
  }
  if (best[0] == 0) {
    int n = 0;
    jb_render(digs, nd, exp10, best, &n);
  }
  char final[1400];
  int fi = 0;
  if (sign) {
    final[fi++] = '-';
  }
  for (int i = 0; best[i]; i++) {
    final[fi++] = best[i];
  }
  int has_dot = 0;
  for (int i = 0; i < fi; i++) {
    if (final[i] == '.') {
      has_dot = 1;
    }
  }
  if (!has_dot) {
    final[fi++] = '.';
    final[fi++] = '0';
  }
  final[fi] = 0;
  jb_copy(out, cap, final);
}

#ifdef JB_SHOW_MAIN
#include <stdio.h>
#include <stdlib.h>
int main(void) {
  char line[1600];
  while (fgets(line, sizeof line, stdin)) {
    size_t n = 0;
    while (line[n] && line[n] != '\n' && line[n] != '\r') {
      n++;
    }
    line[n] = 0;
    if (line[0] == 'f') {
      unsigned long long bits = 0;
      sscanf(line + 1, "%llx", &bits);
      char buf[1400];
      jb_format_float(buf, sizeof buf, (uint64_t)bits);
      puts(buf);
      fflush(stdout);
    } else if (line[0] == 'p') {
      char *s = line + 1;
      while (*s == ' ') {
        s++;
      }
      int sign = 0;
      if (*s == '-') {
        sign = 1;
        s++;
      }
      uint64_t bits = 0;
      jb_text_bits(sign, s, &bits);
      /* strip newline already consumed by fgets into s? s points into line which includes newline. */
      printf("%016llx\n", (unsigned long long)bits);
      fflush(stdout);
    }
  }
  return 0;
}
#endif
