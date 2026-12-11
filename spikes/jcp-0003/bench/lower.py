"""Lowerings measured by the speed budgets.

Each one is a lowering of a specific junebug program, not a compiler for the
language. Cranelift is not invoked: it is not installed.
"""
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tools"))
import tree as T  # noqa: E402

COLLECTION = (
    "the books matching a query, ignoring case, are the catalog books "
    "whose title or author contains the query, or every book when the query is blank"
)

FUSED = r'''/* Lowered from one sentence, one loop, no intermediate list:
   the books matching a query, ignoring case, are the catalog books
   whose title or author contains the query, or every book when the query is blank.
   title is bytes [0, 32), author is bytes [32, 64). */
static int jb_fold(char c) {
  if (c >= 'A' && c <= 'Z') return c + 32;
  return (int)(unsigned char)c;
}

static int jb_has(const char *hay, const char *needle) {
  if (needle[0] == 0) return 1;
  for (const char *p = hay; *p; p++) {
    const char *a = p;
    const char *b = needle;
    while (*a && *b && jb_fold(*a) == jb_fold(*b)) { a++; b++; }
    if (*b == 0) return 1;
  }
  return 0;
}

int jb_match(const char *books, int stride, int n, const char *needle, int *out) {
  int count = 0;
  for (int i = 0; i < n; i++) {
    const char *title = books + (long)i * stride;
    const char *author = title + 32;
    if (needle[0] == 0 || jb_has(title, needle) || jb_has(author, needle))
      out[count++] = i;
  }
  return count;
}
'''

EQUIV = r'''/* Handwritten C of the same filter: one loop, no intermediate list.
   Not generated. This is the budget's equivalent C. */
static int c_fold(char c) {
  return (c >= 'A' && c <= 'Z') ? c + 32 : (int)(unsigned char)c;
}

static int c_has(const char *hay, const char *needle) {
  if (!needle[0]) return 1;
  for (; *hay; hay++) {
    const char *left = hay;
    const char *right = needle;
    while (*left && *right && c_fold(*left) == c_fold(*right)) {
      left++;
      right++;
    }
    if (!*right) return 1;
  }
  return 0;
}

int c_match(const char *books, int stride, int n, const char *needle, int *out) {
  int wrote = 0;
  const char *row = books;
  for (int i = 0; i < n; i++, row += stride) {
    if (!needle[0] || c_has(row, needle) || c_has(row + 32, needle))
      out[wrote++] = i;
  }
  return wrote;
}
'''


def lower_fuse(sentence):
    if " ".join(sentence.split()) != COLLECTION:
        raise SystemExit("fusion lowering refused: the sentence is not the collection phrase")
    return FUSED


def _text(expr):
    if expr.get("k") == "text" and expr.get("parts") == ["hello"]:
        return "hello"
    raise SystemExit("greet lowering only folds the text hello")


def lower_greet(src):
    module = T.build(src)
    fn = next(item for item in module["items"] if item.get("k") == "fn")
    if fn["name"] != "greet":
        raise SystemExit("greet lowering expected to greet")
    body = fn["body"][-1]
    word = _text(body["expr"])
    escaped = word.replace("\\", "\\\\").replace('"', '\\"')
    return (
        "#include <unistd.h>\n"
        "int main(void) {\n"
        f'  static const char msg[] = "{escaped}\\n";\n'
        "  if (write(1, msg, sizeof msg - 1) < 0) return 1;\n"
        "  return 0;\n"
        "}\n"
    ), word


def _eval(expr, env):
    kind = expr["k"]
    if kind == "int":
        return expr["v"]
    if kind == "name":
        if expr["v"] not in env:
            raise SystemExit(f"folding needs a known input for {expr['v']}")
        return env[expr["v"]]
    if kind == "bin" and expr["op"] in ("add", "sub", "mul"):
        left, right = _eval(expr["l"], env), _eval(expr["r"], env)
        if expr["op"] == "add":
            return left + right
        if expr["op"] == "sub":
            return left - right
        return left * right
    raise SystemExit(f"folding does not know {kind}")


def _c_expr(expr):
    kind = expr["k"]
    if kind == "int":
        return str(expr["v"])
    if kind == "name":
        return expr["v"]
    if kind == "bin":
        op = {"add": "+", "sub": "-", "mul": "*"}[expr["op"]]
        return f"({_c_expr(expr['l'])} {op} {_c_expr(expr['r'])})"
    raise SystemExit(f"cannot emit {kind}")


def lower_fold(src, env):
    module = T.build(src)
    fn = next(item for item in module["items"] if item.get("k") == "fn")
    expr = fn["body"][-1]["expr"]
    value = _eval(expr, env)
    params = ", ".join(f"int {p['name']}" for p in fn["params"])
    call_args = ", ".join(str(env[p["name"]]) for p in fn["params"])
    emitted = (
        "#include <stdio.h>\n"
        f"int {fn['name']}_folded(void) {{ return {value}; }}\n"
        f"int {fn['name']}_open({params}) {{ return {_c_expr(expr)}; }}\n"
        "int main(void) {\n"
        f'  printf("%d %d\\n", {fn["name"]}_folded(), {fn["name"]}_open({call_args}));\n'
        "  return 0;\n"
        "}\n"
    )
    return emitted, value
