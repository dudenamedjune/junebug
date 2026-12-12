#!/usr/bin/env python3
"""Measure the JCP-0009 spike and write evidence/results.json.

Numbers in the JSON are command output. A failed command is recorded and the
script continues, so one crash does not erase the other measurements.
"""

import hashlib
import json
import os
import re
import shutil
import subprocess
import time
from pathlib import Path

SPIKE = Path(__file__).resolve().parent
EV = SPIKE / "evidence"
VEC = SPIKE / "vectors"
TARGET = SPIKE / "target"
WASM_TARGET = "wasm32-wasip1"
WASMTIME = Path.home() / ".wasmtime" / "bin" / "wasmtime"
ACVP_COMMIT = "975de31eb83d87039ec88934fdc47d8c312b892d"
ACVP_BASE = (
    f"https://raw.githubusercontent.com/usnistgov/ACVP-Server/{ACVP_COMMIT}/gen-val/json-files"
)
CCTV_BASE = "https://raw.githubusercontent.com/C2SP/CCTV/main/ML-KEM"
ACVP_FILES = [
    "ML-KEM-keyGen-FIPS203/prompt.json",
    "ML-KEM-keyGen-FIPS203/expectedResults.json",
    "ML-KEM-encapDecap-FIPS203/prompt.json",
    "ML-KEM-encapDecap-FIPS203/expectedResults.json",
    "ML-DSA-keyGen-FIPS204/prompt.json",
    "ML-DSA-keyGen-FIPS204/expectedResults.json",
    "ML-DSA-sigGen-FIPS204/prompt.json",
    "ML-DSA-sigGen-FIPS204/expectedResults.json",
    "ML-DSA-sigVer-FIPS204/prompt.json",
    "ML-DSA-sigVer-FIPS204/expectedResults.json",
    "SLH-DSA-keyGen-FIPS205/prompt.json",
    "SLH-DSA-keyGen-FIPS205/expectedResults.json",
    "SLH-DSA-sigGen-FIPS205/prompt.json",
    "SLH-DSA-sigGen-FIPS205/expectedResults.json",
    "SLH-DSA-sigVer-FIPS205/prompt.json",
    "SLH-DSA-sigVer-FIPS205/expectedResults.json",
]
NATIVE_BINS = [
    "hello",
    "hello-unused",
    "kem-libcrux",
    "kem-rustcrypto",
    "dsa-libcrux",
    "dsa-rustcrypto",
    "slh-rustcrypto",
    "aead-xchacha",
    "aead-aes",
    "leak",
    "bundle-libcrux",
    "bundle-rustcrypto",
    "kats",
]
BENCH_BINS = [
    "kem-libcrux",
    "kem-rustcrypto",
    "dsa-libcrux",
    "dsa-rustcrypto",
    "slh-rustcrypto",
    "aead-xchacha",
    "aead-aes",
    "bundle-libcrux",
    "bundle-rustcrypto",
]
CRYPTO_SYM = re.compile(
    r"libcrux_ml_kem|libcrux_ml_dsa|ml_kem|ml_dsa|slh_dsa|chacha20|aes_gcm|poly1305|aes256|MlKem|MLDSA"
)
ENV = os.environ.copy()
ENV["RUSTUP_TOOLCHAIN"] = "stable"
ENV.setdefault("CARGO_TERM_COLOR", "never")

results = {}


def save():
    EV.mkdir(exist_ok=True)
    (EV / "results.json").write_text(json.dumps(results, indent=2) + "\n")


def run(cmd, timeout, cwd=None, env=None):
    started = time.time()
    try:
        proc = subprocess.run(
            cmd,
            cwd=cwd or SPIKE,
            env=env or ENV,
            text=True,
            capture_output=True,
            timeout=timeout,
        )
        return {
            "cmd": cmd,
            "exit": proc.returncode,
            "seconds": round(time.time() - started, 3),
            "stdout": proc.stdout,
            "stderr": proc.stderr,
        }
    except subprocess.TimeoutExpired as exc:
        out = exc.stdout or ""
        err = exc.stderr or ""
        if isinstance(out, bytes):
            out = out.decode("utf-8", "replace")
        if isinstance(err, bytes):
            err = err.decode("utf-8", "replace")
        return {
            "cmd": cmd,
            "exit": None,
            "seconds": round(time.time() - started, 3),
            "stdout": out,
            "stderr": err + f"\nTIMEOUT after {timeout}s",
        }


def clip(text, limit=4000):
    if text is None:
        return ""
    if len(text) <= limit:
        return text
    return text[:limit] + f"\n... truncated, {len(text)} bytes total"


def cargo(args, timeout):
    return run(["cargo", *args], timeout)


def parse_size(path: Path):
    proc = run(["size", str(path)], 30)
    lines = [ln for ln in proc["stdout"].splitlines() if ln.strip()]
    row = {"cmd_exit": proc["exit"], "raw": proc["stdout"].strip(), "stderr": clip(proc["stderr"], 500)}
    if len(lines) >= 2:
        parts = lines[-1].split()
        if len(parts) >= 6:
            row.update(
                {
                    "text": int(parts[0]),
                    "data": int(parts[1]),
                    "bss": int(parts[2]),
                    "dec": int(parts[3]),
                }
            )
    if path.exists():
        row["file_bytes"] = path.stat().st_size
    return row


def json_lines(text):
    rows = []
    for line in text.splitlines():
        line = line.strip()
        if line.startswith("{") and line.endswith("}"):
            try:
                rows.append(json.loads(line))
            except json.JSONDecodeError:
                rows.append({"unparsed": line})
    return rows


def sha256_file(path: Path):
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def download(url, dest: Path):
    dest.parent.mkdir(parents=True, exist_ok=True)
    if dest.exists() and dest.stat().st_size > 0:
        return {"url": url, "path": str(dest), "bytes": dest.stat().st_size, "sha256": sha256_file(dest), "cached": True}
    proc = run(["curl", "-fsSL", "--retry", "3", "--retry-delay", "2", "-o", str(dest), url], 180)
    row = {"url": url, "path": str(dest), "exit": proc["exit"], "stderr": clip(proc["stderr"], 800)}
    if dest.exists() and dest.stat().st_size > 0 and proc["exit"] == 0:
        row["bytes"] = dest.stat().st_size
        row["sha256"] = sha256_file(dest)
    else:
        dest.unlink(missing_ok=True)
    return row


def extract_funcs(text, names):
    out = {}
    for name in names:
        # LLVM IR and GNU as both label the no_mangle symbol.
        pat = re.compile(rf"(?m)^(?:define\b[^\n]*@{name}\b|_{name}:|{name}:).*$")
        m = pat.search(text)
        if not m:
            out[name] = None
            continue
        start = m.start()
        nxt = re.search(r"(?m)^define\b", text[m.end() :])
        # asm files use blank-line separated functions; cap either way
        end = m.end() + (nxt.start() if nxt else 8000)
        end = min(end, start + 12000)
        out[name] = text[start:end]
    return out


def machine():
    cpu = Path("/proc/cpuinfo").read_text(errors="replace")
    model = ""
    flags = ""
    for line in cpu.splitlines():
        if line.startswith("model name") and not model:
            model = line.split(":", 1)[1].strip()
        if line.startswith("flags") and not flags:
            flags = line.split(":", 1)[1].strip()
    flagset = set(flags.split())
    rustc = run(["rustc", "--version"], 30)
    cargo_v = run(["cargo", "--version"], 30)
    clang = run(["clang", "--version"], 30)
    return {
        "uname": run(["uname", "-srm"], 15)["stdout"].strip(),
        "cpu_model": model,
        "flags_of_interest": {k: k in flagset for k in ("aes", "avx", "avx2", "sha_ni", "sse2", "ssse3")},
        "nproc": os.cpu_count(),
        "rustc": rustc["stdout"].strip(),
        "cargo": cargo_v["stdout"].strip(),
        "clang": clang["stdout"].splitlines()[0] if clang["stdout"] else clang["stderr"],
        "valgrind": run(["valgrind", "--version"], 15)["stdout"].strip(),
        "wasmtime": run([str(WASMTIME), "--version"], 15)["stdout"].strip(),
        "llvm_objdump": run(["llvm-objdump-18", "--version"], 15)["stdout"].splitlines()[0],
    }


def lock_versions():
    text = (SPIKE / "Cargo.lock").read_text()
    want = {
        "libcrux-ml-kem",
        "libcrux-ml-dsa",
        "ml-kem",
        "ml-dsa",
        "slh-dsa",
        "chacha20poly1305",
        "aes-gcm",
        "zeroize",
        "aes",
        "chacha20",
        "poly1305",
    }
    found = {}
    name = None
    for line in text.splitlines():
        if line.startswith("name = "):
            name = line.split("=", 1)[1].strip().strip('"')
        elif line.startswith("version = ") and name in want and name not in found:
            found[name] = line.split("=", 1)[1].strip().strip('"')
            name = None
        elif line.startswith("[["):
            name = None
    return found


def measure_tree(directory: Path, names, suffix):
    rows = {}
    for name in names:
        path = directory / f"{name}{suffix}"
        if not path.exists():
            rows[name] = {"missing": True}
            continue
        rows[name] = parse_size(path)
        stripped = EV / "stripped" / path.name
        stripped.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(path, stripped)
        tool = "llvm-strip-18" if suffix == ".wasm" else "strip"
        proc = run([tool, "-s", str(stripped)], 30)
        rows[name]["strip_exit"] = proc["exit"]
        rows[name]["strip_stderr"] = clip(proc["stderr"], 400)
        if stripped.exists():
            rows[name]["stripped_file_bytes"] = stripped.stat().st_size
    return rows


def nm_crypto(path: Path):
    proc = run(["nm", "-a", str(path)], 30)
    hits = []
    if proc["exit"] != 0:
        proc = run(["llvm-nm-18", str(path)], 30)
    for line in proc["stdout"].splitlines():
        if CRYPTO_SYM.search(line):
            hits.append(line)
            if len(hits) >= 30:
                break
    return {
        "exit": proc["exit"],
        "symbol_lines": proc["stdout"].count("\n"),
        "crypto_hits": len(hits),
        "sample": hits[:12],
        "stderr": clip(proc["stderr"], 500),
    }


def bench_one(bin_path: Path, timeout, runner=None):
    if runner is None:
        cmd = [str(bin_path), "bench"]
    else:
        cmd = runner + [str(bin_path), "bench"]
    proc = run(cmd, timeout)
    return {
        "cmd": proc["cmd"],
        "exit": proc["exit"],
        "seconds": proc["seconds"],
        "rows": json_lines(proc["stdout"]),
        "stdout_tail": clip(proc["stdout"], 2500),
        "stderr": clip(proc["stderr"], 1500),
    }


def main():
    EV.mkdir(exist_ok=True)
    results["machine"] = machine()
    results["crates"] = lock_versions()
    save()

    print("cargo search libcrux-slh", flush=True)
    search = cargo(["search", "libcrux-slh", "--limit", "5"], 60)
    results["libcrux_slh_search"] = {
        "cmd": search["cmd"],
        "exit": search["exit"],
        "stdout": search["stdout"],
        "stderr": clip(search["stderr"], 800),
    }
    save()

    print("native release build", flush=True)
    build = cargo(["build", "--release"], 1800)
    (EV / "native-build.log").write_text(build["stdout"] + "\n" + build["stderr"])
    warnings = build["stderr"].count("\nwarning:")
    results["native_build"] = {
        "exit": build["exit"],
        "seconds": build["seconds"],
        "warning_count": warnings,
        "stderr_tail": clip(build["stderr"], 3000),
    }
    save()
    if build["exit"] != 0:
        print("native build failed", build["exit"])
        return

    rel = TARGET / "release"
    print("native sizes", flush=True)
    results["native_sizes"] = measure_tree(rel, NATIVE_BINS + ["libkem_touch.a"], "")
    staticlib = rel / "libkem_touch.a"
    hello = results["native_sizes"].get("hello", {})
    unused = results["native_sizes"].get("hello-unused", {})
    if "text" in hello and "text" in unused:
        results["dead_strip_rust"] = {
            "hello_text": hello["text"],
            "hello_unused_text": unused["text"],
            "text_delta": unused["text"] - hello["text"],
            "hello_file_bytes": hello.get("file_bytes"),
            "hello_unused_file_bytes": unused.get("file_bytes"),
            "file_delta": unused.get("file_bytes", 0) - hello.get("file_bytes", 0),
            "note": "hello-unused lists libcrux-ml-kem, ml-kem, ml-dsa, slh-dsa, chacha20poly1305, and aes-gcm and never names them. Profile is opt-level 3, lto false, codegen-units 1, panic abort, strip symbols.",
        }
    save()

    print("unstripped nm of hello", flush=True)
    nm_env = ENV.copy()
    nm_env["CARGO_PROFILE_RELEASE_STRIP"] = "none"
    nm_build = run(
        ["cargo", "build", "--release", "-p", "hello", "-p", "hello-unused"],
        600,
        env=nm_env,
    )
    results["unstripped_hello_build"] = {"exit": nm_build["exit"], "seconds": nm_build["seconds"], "stderr_tail": clip(nm_build["stderr"], 1500)}
    if nm_build["exit"] == 0:
        results["nm_hello"] = nm_crypto(rel / "hello")
        results["nm_hello_unused"] = nm_crypto(rel / "hello-unused")
        results["unstripped_sizes"] = {
            "hello": parse_size(rel / "hello"),
            "hello-unused": parse_size(rel / "hello-unused"),
        }
    save()

    print("clang gc-sections", flush=True)
    clang_rows = {}
    if staticlib.exists():
        out_plain = EV / "hello-c"
        out_arch = EV / "hello-c-archive"
        out_touch = EV / "hello-touch"
        clang_rows["plain"] = run(
            ["clang", "-O2", "-ffunction-sections", "-fdata-sections", "-Wl,--gc-sections", str(SPIKE / "hello.c"), "-o", str(out_plain)],
            60,
        )
        clang_rows["archive_unreferenced"] = run(
            ["clang", "-O2", "-ffunction-sections", "-fdata-sections", "-Wl,--gc-sections", str(SPIKE / "hello.c"), str(staticlib), "-o", str(out_arch)],
            60,
        )
        native_libs = ["-lgcc_s", "-lutil", "-lrt", "-lpthread", "-lm", "-ldl", "-lc"]
        clang_rows["native_static_libs"] = native_libs
        clang_rows["touch"] = run(
            ["clang", "-O2", "-ffunction-sections", "-fdata-sections", "-Wl,--gc-sections", str(SPIKE / "hello_touch.c"), str(staticlib), *native_libs, "-o", str(out_touch)],
            60,
        )
        for key, path in (("plain", out_plain), ("archive_unreferenced", out_arch), ("touch", out_touch)):
            clang_rows[key] = {
                "exit": clang_rows[key]["exit"],
                "stderr": clip(clang_rows[key]["stderr"], 1500),
                "size": parse_size(path) if path.exists() else {"missing": True},
            }
        if out_plain.exists() and out_arch.exists():
            clang_rows["text_delta_unreferenced_archive"] = clang_rows["archive_unreferenced"]["size"].get("text", None)
            if "text" in clang_rows["plain"]["size"] and "text" in clang_rows["archive_unreferenced"]["size"]:
                clang_rows["text_delta_unreferenced_archive"] = (
                    clang_rows["archive_unreferenced"]["size"]["text"] - clang_rows["plain"]["size"]["text"]
                )
        if out_touch.exists():
            ran = run([str(out_touch)], 30)
            clang_rows["touch_run"] = {"exit": ran["exit"], "stdout": clip(ran["stdout"], 200), "stderr": clip(ran["stderr"], 800)}
            clang_rows["nm_touch"] = nm_crypto(out_touch)
        if out_arch.exists():
            clang_rows["nm_archive_unreferenced"] = nm_crypto(out_arch)
    else:
        clang_rows["staticlib"] = "missing"
    # drop bulky stdout from the stored command dicts (already replaced)
    results["clang_link"] = clang_rows
    save()

    print("native benches", flush=True)
    # The strip=none rebuild replaced hello only. Crypto bins are still the stripped portable build.
    benches = {}
    timeouts = {"slh-rustcrypto": 300, "bundle-libcrux": 300, "bundle-rustcrypto": 300}
    for name in BENCH_BINS:
        path = rel / name
        print("  bench", name, flush=True)
        benches[name] = bench_one(path, timeouts.get(name, 180))
        save()
    results["native_bench"] = benches
    save()

    print("simd native rebuild", flush=True)
    simd = {}
    for pkg in ("kem-libcrux", "dsa-libcrux"):
        proc = cargo(["build", "--release", "-p", pkg, "--features", "simd"], 900)
        simd[pkg] = {"build_exit": proc["exit"], "seconds": proc["seconds"], "stderr_tail": clip(proc["stderr"], 1500)}
        if proc["exit"] == 0:
            simd[pkg]["size"] = parse_size(rel / pkg)
            simd[pkg]["check"] = run([str(rel / pkg)], 120)
            simd[pkg]["check"] = {
                "exit": simd[pkg]["check"]["exit"],
                "stdout": clip(simd[pkg]["check"]["stdout"], 500),
                "stderr": clip(simd[pkg]["check"]["stderr"], 800),
            }
            simd[pkg]["bench"] = bench_one(rel / pkg, 180)
        save()
    results["simd"] = simd
    save()

    print("zeroize IR", flush=True)
    ir = cargo(
        ["rustc", "-p", "leak", "--release", "--", "--emit=llvm-ir", "--emit=asm", "-C", "opt-level=2"],
        600,
    )
    results["zeroize_native_build"] = {"exit": ir["exit"], "seconds": ir["seconds"], "stderr_tail": clip(ir["stderr"], 1000)}
    names = ["jb_drop_secret", "jb_drop_plain", "jb_wipe_zeroize", "jb_wipe_plain"]
    if ir["exit"] == 0:
        deps = TARGET / "release" / "deps"
        ll = sorted(deps.glob("leak-*.ll"), key=lambda p: p.stat().st_mtime)
        ss = sorted(deps.glob("leak-*.s"), key=lambda p: p.stat().st_mtime)
        if ll:
            text = ll[-1].read_text(errors="replace")
            funcs = extract_funcs(text, names)
            (EV / "zeroize-native.ll").write_text("".join(f"\n; ===== {k} =====\n{v or 'MISSING'}\n" for k, v in funcs.items()))
            results["zeroize_native_ir"] = {
                "file": ll[-1].name,
                "bytes": ll[-1].stat().st_size,
                "present": {k: v is not None for k, v in funcs.items()},
            }
        if ss:
            text = ss[-1].read_text(errors="replace")
            funcs = extract_funcs(text, names)
            (EV / "zeroize-native.s").write_text("".join(f"\n# ===== {k} =====\n{v or 'MISSING'}\n" for k, v in funcs.items()))
        objs = sorted(deps.glob("leak-*.o"), key=lambda p: p.stat().st_mtime)
        if objs:
            dump = run(
                ["llvm-objdump-18", "-d", f"--disassemble-symbols={','.join(names)}", str(objs[-1])],
                60,
            )
            (EV / "zeroize-native.objdump").write_text(dump["stdout"])
            results["zeroize_native_objdump_bytes"] = len(dump["stdout"])
    save()

    print("valgrind and dudect", flush=True)
    # Rebuild leak at opt-level 3 (the rustc emit above overrode the linked binary to -O2).
    leak_rebuild = cargo(["build", "--release", "-p", "leak"], 600)
    results["leak_rebuild_after_ir"] = {"exit": leak_rebuild["exit"], "seconds": leak_rebuild["seconds"]}
    leak_bin = rel / "leak"
    vg = {}
    for mode in ("ct-eq", "ct-bad", "ct-libcrux", "ct-rustcrypto"):
        print("  valgrind", mode, flush=True)
        proc = run(
            [
                "valgrind",
                "--error-exitcode=99",
                "--undef-value-errors=yes",
                "--leak-check=no",
                "--quiet",
                str(leak_bin),
                mode,
            ],
            300,
        )
        vg[mode] = {
            "exit": proc["exit"],
            "seconds": proc["seconds"],
            "stderr": clip(proc["stderr"], 2500),
            "stdout": clip(proc["stdout"], 500),
        }
        save()
    print("  dudect", flush=True)
    dude = run([str(leak_bin), "dudect"], 600)
    vg["dudect"] = {
        "exit": dude["exit"],
        "seconds": dude["seconds"],
        "rows": json_lines(dude["stdout"]),
        "stderr": clip(dude["stderr"], 800),
    }
    results["valgrind"] = vg
    save()

    # If a decaps check is noisy, repeat on a scalar binary and say so.
    noisy = any(vg.get(m, {}).get("exit") not in (0, 99) or (m != "ct-bad" and vg.get(m, {}).get("exit") == 99) for m in ("ct-libcrux", "ct-rustcrypto"))
    if noisy:
        print("scalar valgrind rebuild", flush=True)
        sc_env = ENV.copy()
        sc_env["RUSTFLAGS"] = "-C target-cpu=x86-64 -C target-feature=-avx2,-aes"
        sc_env["CARGO_TARGET_DIR"] = str(SPIKE / "target-ct")
        proc = run(["cargo", "build", "--release", "-p", "leak"], 900, env=sc_env)
        results["scalar_valgrind_build"] = {"exit": proc["exit"], "seconds": proc["seconds"], "rustflags": sc_env["RUSTFLAGS"], "stderr_tail": clip(proc["stderr"], 800)}
        sc_bin = SPIKE / "target-ct" / "release" / "leak"
        if proc["exit"] == 0 and sc_bin.exists():
            sc = {}
            for mode in ("ct-eq", "ct-bad", "ct-libcrux", "ct-rustcrypto"):
                one = run(
                    ["valgrind", "--error-exitcode=99", "--undef-value-errors=yes", "--leak-check=no", "--quiet", str(sc_bin), mode],
                    300,
                )
                sc[mode] = {"exit": one["exit"], "seconds": one["seconds"], "stderr": clip(one["stderr"], 2000)}
            results["scalar_valgrind"] = sc
        save()

    print("wasm build", flush=True)
    wasm_pkgs = [
        "hello",
        "kem-libcrux",
        "kem-rustcrypto",
        "dsa-libcrux",
        "dsa-rustcrypto",
        "slh-rustcrypto",
        "aead-xchacha",
        "aead-aes",
        "leak",
        "bundle-libcrux",
        "bundle-rustcrypto",
        "hello-unused",
        "kem-touch",
    ]
    wasm_build = {}
    # One batch first, then the two that are allowed to fail on their own.
    batch = [p for p in wasm_pkgs if p not in ("hello-unused", "kem-touch")]
    proc = cargo(["build", "--release", "--target", WASM_TARGET, *[x for p in batch for x in ("-p", p)]], 1800)
    wasm_build["batch"] = {"exit": proc["exit"], "seconds": proc["seconds"], "stderr_tail": clip(proc["stderr"], 2500)}
    (EV / "wasm-build.log").write_text(proc["stdout"] + "\n" + proc["stderr"])
    if proc["exit"] != 0:
        for pkg in batch:
            one = cargo(["build", "--release", "--target", WASM_TARGET, "-p", pkg], 900)
            wasm_build[pkg] = {"exit": one["exit"], "seconds": one["seconds"], "stderr_tail": clip(one["stderr"], 1200)}
            save()
    for pkg in ("hello-unused", "kem-touch"):
        one = cargo(["build", "--release", "--target", WASM_TARGET, "-p", pkg], 900)
        wasm_build[pkg] = {"exit": one["exit"], "seconds": one["seconds"], "stderr_tail": clip(one["stderr"], 1500)}
        save()
    results["wasm_build"] = wasm_build
    wasm_dir = TARGET / WASM_TARGET / "release"
    wasm_sizes = {}
    for pkg in wasm_pkgs:
        suffix = ".a" if pkg == "kem-touch" else ".wasm"
        prefix = "libkem_touch" if pkg == "kem-touch" else pkg
        path = wasm_dir / f"{prefix}{suffix}"
        wasm_sizes[pkg] = parse_size(path) if path.exists() else {"missing": True, "path": str(path)}
        if path.exists() and suffix == ".wasm":
            stripped = EV / "stripped" / path.name
            stripped.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(path, stripped)
            st = run(["llvm-strip-18", "-s", str(stripped)], 30)
            wasm_sizes[pkg]["strip_exit"] = st["exit"]
            if stripped.exists():
                wasm_sizes[pkg]["stripped_file_bytes"] = stripped.stat().st_size
    results["wasm_sizes"] = wasm_sizes
    wh = wasm_sizes.get("hello", {})
    wu = wasm_sizes.get("hello-unused", {})
    if "file_bytes" in wh and "file_bytes" in wu:
        results["dead_strip_wasm"] = {
            "hello_file_bytes": wh["file_bytes"],
            "hello_unused_file_bytes": wu["file_bytes"],
            "file_delta": wu["file_bytes"] - wh["file_bytes"],
            "hello_text": wh.get("text"),
            "hello_unused_text": wu.get("text"),
        }
    save()

    print("wasm benches", flush=True)
    wasm_bench = {}
    wtimeouts = {"slh-rustcrypto": 900, "bundle-libcrux": 900, "bundle-rustcrypto": 900}
    for name in BENCH_BINS:
        path = wasm_dir / f"{name}.wasm"
        print("  wasm bench", name, flush=True)
        if not path.exists():
            wasm_bench[name] = {"missing": True}
            continue
        wasm_bench[name] = bench_one(
            path,
            wtimeouts.get(name, 300),
            runner=[str(WASMTIME), "run", "-W", "max-wasm-stack=16777216"],
        )
        save()
    results["wasm_bench"] = wasm_bench
    save()

    print("wasm zeroize IR", flush=True)
    wir = cargo(
        ["rustc", "-p", "leak", "--release", "--target", WASM_TARGET, "--", "--emit=llvm-ir", "--emit=asm", "-C", "opt-level=2"],
        600,
    )
    results["zeroize_wasm_build"] = {"exit": wir["exit"], "seconds": wir["seconds"], "stderr_tail": clip(wir["stderr"], 800)}
    if wir["exit"] == 0:
        deps = TARGET / WASM_TARGET / "release" / "deps"
        ll = sorted(deps.glob("leak-*.ll"), key=lambda p: p.stat().st_mtime)
        if ll:
            text = ll[-1].read_text(errors="replace")
            funcs = extract_funcs(text, names)
            (EV / "zeroize-wasm.ll").write_text("".join(f"\n; ===== {k} =====\n{v or 'MISSING'}\n" for k, v in funcs.items()))
            results["zeroize_wasm_ir"] = {"file": ll[-1].name, "bytes": ll[-1].stat().st_size, "present": {k: v is not None for k, v in funcs.items()}}
        wasm_obj = wasm_dir / "leak.wasm"
        if wasm_obj.exists():
            dump = run(["llvm-objdump-18", "-d", f"--disassemble-symbols={','.join(names)}", str(wasm_obj)], 60)
            (EV / "zeroize-wasm.objdump").write_text(dump["stdout"] if dump["stdout"] else dump["stderr"])
            results["zeroize_wasm_objdump_bytes"] = len(dump["stdout"])
    save()

    print("vectors", flush=True)
    downloads = []
    for rel_path in ACVP_FILES:
        downloads.append(download(f"{ACVP_BASE}/{rel_path}", VEC / rel_path))
        save()
    downloads.append(download(f"{CCTV_BASE}/modulus/ML-KEM-768.txt.gz", VEC / "ML-KEM-768-modulus.txt.gz"))
    downloads.append(download(f"{CCTV_BASE}/strcmp/ML-KEM-768.txt", VEC / "ML-KEM-768-strcmp.txt"))
    downloads.append(download(f"{CCTV_BASE}/unluckysample/ML-KEM-768.txt", VEC / "ML-KEM-768-unlucky.txt"))
    gz = VEC / "ML-KEM-768-modulus.txt.gz"
    if gz.exists():
        import gzip

        (VEC / "ML-KEM-768-modulus.txt").write_bytes(gzip.decompress(gz.read_bytes()))
    results["downloads"] = [
        {k: v for k, v in row.items() if k != "path"} | {"name": Path(row["path"]).name, "bytes": row.get("bytes")}
        for row in downloads
    ]
    save()

    print("kats", flush=True)
    kats = rel / "kats"
    if kats.exists():
        proc = run([str(kats), str(VEC)], 2400)
        (EV / "kats-stdout.json").write_text(proc["stdout"])
        (EV / "kats-stderr.txt").write_text(proc["stderr"])
        parsed = None
        try:
            parsed = json.loads(proc["stdout"]) if proc["stdout"].strip().startswith("{") else None
        except json.JSONDecodeError:
            parsed = None
        results["kats"] = {
            "cmd": proc["cmd"],
            "exit": proc["exit"],
            "seconds": proc["seconds"],
            "stderr": clip(proc["stderr"], 2000),
            "parsed": parsed,
        }
        save()
        print("modulus encaps separate process", flush=True)
        proc = run([str(kats), str(VEC), "modulus-encaps"], 120)
        results["modulus_encaps"] = {
            "cmd": proc["cmd"],
            "exit": proc["exit"],
            "seconds": proc["seconds"],
            "stdout": clip(proc["stdout"], 1500),
            "stderr": clip(proc["stderr"], 1500),
        }
    else:
        results["kats"] = {"missing": True}
    save()
    print("gate done", flush=True)


if __name__ == "__main__":
    main()
