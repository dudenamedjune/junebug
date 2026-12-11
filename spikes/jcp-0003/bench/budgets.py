"""Measure the JCP-0003 speed budgets. A miss stays a miss.

Cranelift is not on this machine, so no Cranelift number is produced. Native
code is clang, which is LLVM. Wasm is clang --target=wasm32. The view bench is
Chromium via Playwright.
"""
import json
import math
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

BENCH = Path(__file__).resolve().parent
SPIKE = BENCH.parent
ROOT = SPIKE.parents[1]
sys.path.insert(0, str(BENCH))
sys.path.insert(0, str(ROOT / "spikes" / "jcp-0001"))
sys.path.insert(0, str(ROOT / "tools"))

import lower  # noqa: E402

N = 100_000
RUNS = 20
WARM = 5
NEEDLE = "title-42"


def stats(samples):
    mean = statistics.fmean(samples)
    stdev = statistics.stdev(samples) if len(samples) > 1 else 0.0
    return {
        "n": len(samples),
        "mean": mean,
        "stdev": stdev,
        "min": min(samples),
        "max": max(samples),
        "samples": samples,
    }


def verdict_under(measured, limit, unit):
    if measured is None:
        return {"status": "unmeasured", "limit": limit, "unit": unit, "miss_by": None}
    ok = measured < limit
    return {
        "status": "pass" if ok else "miss",
        "measured": measured,
        "limit": limit,
        "unit": unit,
        "miss_by": None if ok else measured - limit,
    }


def machine():
    cpu = {}
    try:
        for line in open("/proc/cpuinfo", encoding="utf-8"):
            if ":" not in line:
                continue
            key, value = (part.strip() for part in line.split(":", 1))
            if key in ("model name", "cpu MHz") and key not in cpu:
                cpu[key] = value
    except OSError:
        pass
    clang = shutil.which("clang")
    clang_v = subprocess.check_output(["clang", "--version"], text=True).splitlines()[0] if clang else None
    node = subprocess.check_output(["node", "-v"], text=True).strip()
    return {
        "uname": subprocess.check_output(["uname", "-sr"], text=True).strip(),
        "cpu": cpu,
        "cores": os.cpu_count(),
        "clang": clang_v,
        "node": node,
        "cranelift": shutil.which("cranelift") or shutil.which("cranelift-opt"),
    }


def run(cmd, **kw):
    proc = subprocess.run(cmd, text=True, capture_output=True, **kw)
    if proc.returncode != 0:
        raise RuntimeError(f"{cmd}\n{proc.stdout}\n{proc.stderr}")
    return proc


def budget_hello(tmp):
    src = 'to greet() gives Text\n  "hello"\n'
    c, word = lower.lower_greet(src)
    if word != "hello":
        raise RuntimeError("greet did not fold to hello")
    (tmp / "greet.c").write_text(c)
    (tmp / "spawn.c").write_text(r'''
#define _POSIX_C_SOURCE 200809L
#include <fcntl.h>
#include <math.h>
#include <stdio.h>
#include <time.h>
#include <unistd.h>
#include <sys/wait.h>
int main(void) {
  const int warm = 5, n = 40;
  double samples[40];
  for (int i = 0; i < warm + n; i++) {
    struct timespec a, b;
    clock_gettime(CLOCK_MONOTONIC, &a);
    pid_t p = fork();
    if (p == 0) {
      int devnull = open("/dev/null", O_WRONLY);
      dup2(devnull, 1);
      execl("/EXE/greet", "greet", (char *)0);
      _exit(127);
    }
    int st = 0;
    while (waitpid(p, &st, 0) < 0) {}
    if (!WIFEXITED(st) || WEXITSTATUS(st) != 0) return 2;
    clock_gettime(CLOCK_MONOTONIC, &b);
    double ms = (b.tv_sec - a.tv_sec) * 1e3 + (b.tv_nsec - a.tv_nsec) / 1e6;
    if (i >= warm) samples[i - warm] = ms;
  }
  double sum = 0, min = samples[0], max = samples[0];
  for (int i = 0; i < n; i++) { sum += samples[i]; if (samples[i] < min) min = samples[i]; if (samples[i] > max) max = samples[i]; }
  double mean = sum / n, var = 0;
  for (int i = 0; i < n; i++) { double d = samples[i] - mean; var += d * d; }
  var /= (n - 1);
  printf("{\"mean\":%.9f,\"stdev\":%.9f,\"min\":%.9f,\"max\":%.9f,\"n\":%d", mean, sqrt(var), min, max, n);
  printf(",\"samples\":[");
  for (int i = 0; i < n; i++) printf("%s%.9f", i ? "," : "", samples[i]);
  printf("]}\n");
  return 0;
}
'''.replace("/EXE/greet", str(tmp / "greet")))
    run(["clang", "-O2", "-o", str(tmp / "greet"), str(tmp / "greet.c")])
    run(["clang", "-O2", "-o", str(tmp / "spawn"), str(tmp / "spawn.c"), "-lm"])
    proc = run([str(tmp / "spawn")])
    data = json.loads(proc.stdout)
    ldd = subprocess.run(["ldd", str(tmp / "greet")], text=True, capture_output=True)
    data["ldd"] = ldd.stdout.strip()
    data["method"] = (
        "clang -O2 of a one-function lowering of `to greet() gives Text` / `\"hello\"`. "
        "A C parent fork+execs the binary, stdout to /dev/null, clock_gettime around exec until exit. "
        "5 warmup runs, then 40. Page cache is warm after the first exec. Dynamic libc is included."
    )
    data["budget"] = verdict_under(data["mean"], 5.0, "ms")
    return data


def _jb_check():
    for name in ("debug", "release"):
        path = ROOT / "tools/target" / name / "jb-check"
        if path.exists():
            return str(path)
    raise RuntimeError("jb-check is not built")


def budget_recheck():
    import logiclang
    import viewlang
    proc = subprocess.run([_jb_check(), "recheck"], check=True, capture_output=True, text=True)
    fields = dict(part.split("=", 1) for part in proc.stdout.split() if "=" in part)

    def one(mean):
        return {"n": 20, "mean": mean, "stdev": None, "min": None, "max": None, "samples": []}

    full_stats = {
        "n": int(fields["n"]),
        "mean": float(fields["mean_ms"]),
        "stdev": float(fields["stdev_ms"]),
        "min": float(fields["min_ms"]),
        "max": float(fields["max_ms"]),
        "samples": [],
    }
    parts = {
        "profile": one(float(fields["profile_ms"])),
        "purity": one(float(fields["purity_ms"])),
        "shadow": one(float(fields["shadow_ms"])),
    }
    screen = (ROOT / "spikes/jcp-0001/screens/search.jb").read_text()
    screen_edit = screen.replace("no books match", "nothing on the shelf", 1)

    def relower():
        logiclang.lower_logic(viewlang.split_screen(screen_edit)[0])
        viewlang.lower_screen(screen_edit)

    def time_it(fn, runs=30, warm=5):
        for _ in range(warm):
            fn()
        samples = []
        for _ in range(runs):
            t0 = time.perf_counter()
            fn()
            samples.append((time.perf_counter() - t0) * 1000)
        return stats(samples)

    phrase = time_it(relower, runs=20)
    return {
        "method": (
            "Warm in-process re-check of examples/05-counter/main.jb after changing the string "
            "\"below zero\" to \"under zero\". Timed work is jb-check: profile rules, JB2011, and JB2012. "
            "5 warmup, 30 measured, inside one process. The 10 ms limit is unchanged. "
            "Phrase relowering is still the Python phrase tools; it is not part of the 10 ms budget."
        ),
        "file": "examples/05-counter/main.jb",
        "edit": 'below zero -> under zero',
        "full": full_stats,
        "parts": parts,
        "phrase_relower_search": phrase,
        "budget": verdict_under(full_stats["mean"], 10.0, "ms"),
    }


DRIVER = r'''
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include "jb_match.c"
#include "c_match.c"

static unsigned long long g_mallocs, g_frees, g_bytes;
void *__real_malloc(size_t);
void __real_free(void *);
void *__wrap_malloc(size_t n) { g_mallocs++; g_bytes += n; return __real_malloc(n); }
void __wrap_free(void *p) { if (p) g_frees++; __real_free(p); }

static void put_field(char *dst, const char *text) {
  int i = 0;
  for (; text[i] && i < 31; i++) dst[i] = text[i];
  for (; i < 32; i++) dst[i] = 0;
}

static void fill(char *books, int n) {
  char buf[32];
  for (int i = 0; i < n; i++) {
    snprintf(buf, sizeof buf, "Title-%d", i);
    put_field(books + (long)i * 64, buf);
    snprintf(buf, sizeof buf, "Author-%d", i % 1000);
    put_field(books + (long)i * 64 + 32, buf);
  }
}

static int same(const int *a, const int *b, int n) {
  for (int i = 0; i < n; i++) if (a[i] != b[i]) return 0;
  return 1;
}

static double ms_since(struct timespec a) {
  struct timespec b;
  clock_gettime(CLOCK_MONOTONIC, &b);
  return (b.tv_sec - a.tv_sec) * 1e3 + (b.tv_nsec - a.tv_nsec) / 1e6;
}

int main(void) {
  const int n = N_BOOKS;
  const int runs = N_RUNS;
  char *books = malloc((size_t)n * 64);
  int *out_a = malloc((size_t)n * sizeof(int));
  int *out_b = malloc((size_t)n * sizeof(int));
  if (!books || !out_a || !out_b) return 3;
  fill(books, n);
  int empty_a = jb_match(books, 64, n, "", out_a);
  int empty_b = c_match(books, 64, n, "", out_b);
  if (empty_a != n || empty_b != n) return 4;
  int ca = jb_match(books, 64, n, "NEEDLE", out_a);
  int cb = c_match(books, 64, n, "NEEDLE", out_b);
  if (ca != cb || !same(out_a, out_b, ca)) return 5;
  for (int i = 0; i < 5; i++) { jb_match(books, 64, n, "NEEDLE", out_a); c_match(books, 64, n, "NEEDLE", out_b); }
  unsigned long long m0 = g_mallocs, f0 = g_frees, b0 = g_bytes;
  double jb[N_RUNS], cc[N_RUNS];
  struct timespec a;
  for (int i = 0; i < runs; i++) {
    clock_gettime(CLOCK_MONOTONIC, &a);
    if (jb_match(books, 64, n, "NEEDLE", out_a) != ca) return 6;
    jb[i] = ms_since(a);
    clock_gettime(CLOCK_MONOTONIC, &a);
    if (c_match(books, 64, n, "NEEDLE", out_b) != cb) return 7;
    cc[i] = ms_since(a);
  }
  unsigned long long hot_m = g_mallocs - m0, hot_f = g_frees - f0, hot_b = g_bytes - b0;
  printf("{\"count\":%d,\"setup_mallocs\":%llu,\"setup_frees\":%llu,\"setup_bytes\":%llu,", ca, m0, f0, b0);
  printf("\"hot_mallocs\":%llu,\"hot_frees\":%llu,\"hot_bytes\":%llu,", hot_m, hot_f, hot_b);
  printf("\"jb\":[");
  for (int i = 0; i < runs; i++) printf("%s%.9f", i ? "," : "", jb[i]);
  printf("],\"c\":[");
  for (int i = 0; i < runs; i++) printf("%s%.9f", i ? "," : "", cc[i]);
  printf("]}\n");
  return 0;
}
'''


def budget_fuse(tmp, info):
    sentence = None
    for line in (ROOT / "spikes/jcp-0001/screens/search.jb").read_text().splitlines():
        if line.startswith("the books matching"):
            sentence = line
    if sentence is None:
        raise RuntimeError("collection sentence missing")
    (tmp / "jb_match.c").write_text(lower.lower_fuse(sentence))
    (tmp / "c_match.c").write_text(lower.EQUIV)
    loops = (tmp / "jb_match.c").read_text().count("for (")
    (tmp / "drive.c").write_text(DRIVER.replace("N_BOOKS", str(N)).replace("N_RUNS", str(RUNS)).replace("NEEDLE", NEEDLE))
    run(["clang", "-O2", "-o", str(tmp / "drive"), str(tmp / "drive.c"), "-Wl,--wrap=malloc", "-Wl,--wrap=free"])
    proc = run([str(tmp / "drive")])
    data = json.loads(proc.stdout)
    jb = stats(data["jb"])
    cc = stats(data["c"])
    ratio = jb["mean"] / cc["mean"]
    ldd = subprocess.run(["ldd", str(tmp / "drive")], text=True, capture_output=True).stdout
    gc_libs = [line.strip() for line in ldd.splitlines() if "gc" in line.lower() and "libc" not in line.lower()]
    node = run(["node", str(BENCH / "idiomatic.mjs"), str(N), str(RUNS), NEEDLE])
    ts = json.loads(node.stdout)
    if ts["count"] != data["count"]:
        raise RuntimeError(f"TS count {ts['count']} != native {data['count']}")
    ts_stats = stats(ts["samples"])
    wasm = budget_wasm(tmp, data["count"])
    alloc_ok = data["setup_mallocs"] > 0 and data["hot_mallocs"] == 0 and data["hot_frees"] == 0 and not gc_libs
    if data["setup_mallocs"] == 0:
        alloc_status = "unmeasured"
        alloc_why = "malloc was not wrapped, so the profile is not a measurement"
    elif alloc_ok:
        alloc_status = "pass"
        alloc_why = "the timed loop called malloc 0 times and free 0 times, and ldd shows no garbage collector"
    else:
        alloc_status = "miss"
        alloc_why = "the timed loop allocated, or a GC library is linked"
    return {
        "method": (
            f"clang -O2. {N} books, needle {NEEDLE!r}, {WARM} warmup calls inside the driver then {RUNS} measured. "
            "jb_match is the lowering of the collection sentence (one loop over books, contains inlined as a character scan, "
            "no title-list and no author-list). c_match is handwritten C of the same filter. "
            "TypeScript is Array.filter with toLowerCase and includes, timed with performance.now in Node. "
            "Data is built before the timer. clock_gettime in the C driver."
        ),
        "machine_clang": info["clang"],
        "loops_in_lowered_file": loops,
        "count": data["count"],
        "junebug": jb,
        "c": cc,
        "typescript": ts_stats,
        "ratio_vs_c": ratio,
        "ratio_vs_ts": jb["mean"] / ts_stats["mean"],
        "wasm": wasm,
        "budget_vs_c": {
            "status": "pass" if ratio <= 1.2 else "miss",
            "measured": ratio,
            "limit": 1.2,
            "unit": "x",
            "miss_by": None if ratio <= 1.2 else ratio - 1.2,
        },
        "alloc": {
            "setup_mallocs": data["setup_mallocs"],
            "setup_frees": data["setup_frees"],
            "setup_bytes": data["setup_bytes"],
            "hot_mallocs": data["hot_mallocs"],
            "hot_frees": data["hot_frees"],
            "hot_bytes": data["hot_bytes"],
            "ldd": ldd.strip(),
            "gc_libraries": gc_libs,
            "status": alloc_status,
            "why": alloc_why,
        },
    }


def budget_wasm(tmp, expect):
    wasm_ld = shutil.which("wasm-ld-18") or shutil.which("wasm-ld")
    if not wasm_ld:
        return {"ran": False, "reason": "wasm-ld is not installed"}
    try:
        run([
            "clang", "--target=wasm32", "-O2", "-nostdlib", "-Wl,--no-entry", "-Wl,--export-all",
            f"-Wl,--allow-undefined", f"-Wl,--initial-memory=33554432",
            "-o", str(tmp / "fuse.wasm"), str(tmp / "jb_match.c"),
        ])
    except RuntimeError as exc:
        return {"ran": False, "reason": str(exc).splitlines()[-1]}
    script = r'''
import { readFileSync } from "fs";
const n = Number(process.argv[1]);
const runs = Number(process.argv[2]);
const needle = process.argv[3];
const expect = Number(process.argv[4]);
const buf = readFileSync(process.argv[5]);
const { instance } = await WebAssembly.instantiate(buf);
const mem = new Uint8Array(instance.exports.memory.buffer);
const stride = 64;
function put(off, text) {
  for (let i = 0; i < 32; i++) mem[off + i] = 0;
  for (let i = 0; i < text.length && i < 31; i++) mem[off + i] = text.charCodeAt(i);
}
for (let i = 0; i < n; i++) {
  put(i * stride, "Title-" + i);
  put(i * stride + 32, "Author-" + (i % 1000));
}
const needlePtr = n * stride;
put(needlePtr, needle);
const outPtr = needlePtr + 32;
const match = instance.exports.jb_match;
const count = match(0, stride, n, needlePtr, outPtr);
if (count !== expect) { console.error("wasm count", count, expect); process.exit(1); }
for (let i = 0; i < 3; i++) match(0, stride, n, needlePtr, outPtr);
const samples = [];
for (let i = 0; i < runs; i++) {
  const t0 = performance.now();
  const c = match(0, stride, n, needlePtr, outPtr);
  samples.push(performance.now() - t0);
  if (c !== expect) process.exit(2);
}
process.stdout.write(JSON.stringify({ count, samples }));
'''
    proc = run(["node", "--input-type=module", "-e", script, str(N), str(RUNS), NEEDLE, str(expect), str(tmp / "fuse.wasm")])
    body = json.loads(proc.stdout)
    return {"ran": True, "method": "clang --target=wasm32 -O2 -nostdlib, called from Node, performance.now around jb_match", **stats(body["samples"]), "count": body["count"]}


def budget_fold(tmp):
    src = "to shipping(count: Int, each: Int) gives Int\n  count * each + 8\n"
    env = {"count": 21, "each": 2}
    emitted, value = lower.lower_fold(src, env)
    if f"return {value};" not in emitted:
        raise RuntimeError("folded constant missing from emitted C")
    (tmp / "fold.c").write_text(emitted)
    run(["clang", "-O2", "-o", str(tmp / "fold"), str(tmp / "fold.c")])
    proc = run([str(tmp / "fold")])
    got = proc.stdout.strip().split()
    ok = got == [str(value), str(value)]
    return {
        "method": "Parsed to shipping with tools/tree.py. Inputs count=21 and each=2. Emitted C has shipping_folded returning the constant and shipping_open keeping the expression. Both were compiled with clang -O2 and executed.",
        "source": src,
        "inputs": env,
        "value": value,
        "emitted": emitted,
        "ran": got,
        "status": "pass" if ok else "miss",
        "why": "the emitted function returns the folded constant and the open function returns the same value" if ok else f"ran {got}, wanted {value} {value}",
    }


def budget_perceus(tmp):
    (tmp / "rc.c").write_text(r'''
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
typedef struct { int rc; char query[64]; } Search;
static unsigned long long mallocs;
void *__real_malloc(size_t);
void __real_free(void *);
void *__wrap_malloc(size_t n) { mallocs++; return __real_malloc(n); }
void __wrap_free(void *p) { __real_free(p); }
static void setq(Search *s, const char *q) {
  int i = 0;
  for (; q[i] && i < 63; i++) s->query[i] = q[i];
  s->query[i] = 0;
}
static Search *copy_update(Search *s, const char *q) {
  Search *n = malloc(sizeof *n);
  n->rc = 1;
  memcpy(n->query, s->query, 64);
  setq(n, q);
  return n;
}
static Search *reuse_update(Search *s, const char *q) {
  if (s->rc == 1) { setq(s, q); return s; }
  return copy_update(s, q);
}
static volatile unsigned sink;
static double ms(void (*fn)(Search *), Search *s) {
  struct timespec a, b;
  clock_gettime(CLOCK_MONOTONIC, &a);
  fn(s);
  clock_gettime(CLOCK_MONOTONIC, &b);
  return (b.tv_sec - a.tv_sec) * 1e3 + (b.tv_nsec - a.tv_nsec) / 1e6;
}
static void many_copy(Search *s) {
  for (int i = 0; i < 1000000; i++) {
    Search *n = copy_update(s, i & 1 ? "lamp" : "river");
    sink += (unsigned)n->query[0];
    free(n);
  }
}
static void many_reuse(Search *s) {
  for (int i = 0; i < 1000000; i++) {
    Search *n = reuse_update(s, i & 1 ? "lamp" : "river");
    sink += (unsigned)n->query[0];
  }
}
int main(void) {
  Search *s = malloc(sizeof *s);
  s->rc = 1;
  setq(s, "");
  unsigned long long base = mallocs;
  double copy_ms = ms(many_copy, s);
  unsigned long long copy_n = mallocs - base;
  base = mallocs;
  double reuse_ms = ms(many_reuse, s);
  unsigned long long reuse_n = mallocs - base;
  printf("{\"copy_ms\":%.6f,\"copy_mallocs\":%llu,\"reuse_ms\":%.6f,\"reuse_mallocs\":%llu,\"query\":\"%s\",\"sink\":%u}\n",
         copy_ms, copy_n, reuse_ms, reuse_n, s->query, sink);
  return 0;
}
''')
    run(["clang", "-O2", "-o", str(tmp / "rc"), str(tmp / "rc.c"), "-Wl,--wrap=malloc", "-Wl,--wrap=free"])
    data = json.loads(run([str(tmp / "rc")]).stdout)
    data["model"] = True
    data["language_compiler"] = False
    data["method"] = (
        "A C model of Perceus reuse for `typing sets the query` when the rc is 1. "
        "1,000,000 updates. copy_update mallocs a new Search. reuse_update writes the query in place. "
        "This is not a pass over junebug source."
    )
    return data


def budget_view():
    proc = subprocess.run(["node", str(BENCH / "view_bench.mjs")], text=True, capture_output=True)
    if proc.returncode != 0:
        return {"ran": False, "reason": (proc.stderr or proc.stdout)[-800:], "budget": {"status": "unmeasured", "miss_by": None}}
    body = json.loads(proc.stdout)
    def pack(samples):
        row = {}
        for framework, ops in samples.items():
            row[framework] = {op: stats(values) for op, values in ops.items()}
        return row
    sizes = {size: pack(samples) for size, samples in body["samples"].items()}
    fine = sizes["10000"]["junebug-fine"]["update"]["mean"]
    solid = sizes["10000"]["solid"]["update"]["mean"]
    react = sizes["10000"]["react"]["update"]["mean"]
    ok = fine < solid
    return {
        "ran": True,
        "browser": body["browser"],
        "method": (
            "Playwright Chromium, headless. performance.now around the synchronous operation, no requestAnimationFrame. "
            "junebug-fine writes textContent on the text node recorded for that row. "
            "Solid uses solid-js createStore and updates every 10th label in place. "
            "React 19 uses flushSync and a new array. 1 warmup then 8 measured runs, for 1,000 and 10,000 rows. "
            "Operations: create, update every 10th, swap index 1 with index 998, clear. "
            "A check after update counts cells ending in ' *'."
        ),
        "sizes": sizes,
        "budget": {
            "status": "pass" if ok else "miss",
            "measured": fine,
            "solid": solid,
            "react": react,
            "limit": "faster than Solid",
            "unit": "ms",
            "miss_by": None if ok else fine - solid,
        },
    }


def run_all():
    info = machine()
    with tempfile.TemporaryDirectory(prefix="jcp0003-") as raw:
        tmp = Path(raw)
        hello = budget_hello(tmp)
        fuse = budget_fuse(tmp, info)
        fold = budget_fold(tmp)
        perceus = budget_perceus(tmp)
    recheck = budget_recheck()
    view = budget_view()
    report = {
        "machine": info,
        "hello": hello,
        "recheck": recheck,
        "fuse": fuse,
        "fold": fold,
        "perceus": perceus,
        "view": view,
        "budgets": {
            "hello_cold_start": hello["budget"],
            "incremental_recheck": recheck["budget"],
            "fused_vs_c": fuse["budget_vs_c"],
            "update_10k_vs_solid": view.get("budget", {"status": "unmeasured"}),
            "build_time_fold": {"status": fold["status"], "why": fold["why"]},
            "no_gc_pauses": {"status": fuse["alloc"]["status"], "why": fuse["alloc"]["why"]},
        },
    }
    ev = SPIKE / "evidence"
    ev.mkdir(exist_ok=True)
    (ev / "speed.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report["budgets"], indent=2))
    return report


if __name__ == "__main__":
    run_all()
