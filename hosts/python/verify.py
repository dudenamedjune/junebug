#!/usr/bin/env python3
"""Compile examples/01-hello to a shared library and call jb_entry from ctypes."""

import ctypes
import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HELLO = ROOT / "examples" / "01-hello" / "main.jb"
EXPECTED = (ROOT / "examples" / "01-hello" / "expected.txt").read_bytes()
RT = ROOT / "tools" / "codegen" / "rt" / "rt.c"


def fail(message):
    sys.stderr.write(message + "\n")
    raise SystemExit(1)


def run(cmd, **kwargs):
    result = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, **kwargs)
    if result.returncode != 0:
        sys.stderr.write(result.stdout.decode("utf-8", "replace"))
        sys.stderr.write(result.stderr.decode("utf-8", "replace"))
        fail("command failed: " + " ".join(cmd))
    return result


def codegen():
    env = os.environ.get("JB_CODEGEN")
    if env:
        return env
    binary = ROOT / "tools" / "target" / "release" / "jb-codegen"
    if binary.is_file():
        return str(binary)
    run([
        "cargo", "build", "--release", "-p", "jb-codegen",
        "--manifest-path", str(ROOT / "tools" / "Cargo.toml"),
    ])
    if not binary.is_file():
        fail("jb-codegen was not built")
    return str(binary)


def capture_entry(lib):
    lib.jb_entry.restype = ctypes.c_int32
    lib.jb_entry.argtypes = []
    saved = os.dup(1)
    read_fd, write_fd = os.pipe()
    os.dup2(write_fd, 1)
    os.close(write_fd)
    try:
        status = lib.jb_entry()
        libc = ctypes.CDLL(None)
        libc.fflush.argtypes = [ctypes.c_void_p]
        libc.fflush(None)
    finally:
        os.dup2(saved, 1)
        os.close(saved)
    chunks = []
    while True:
        block = os.read(read_fd, 65536)
        if not block:
            break
        chunks.append(block)
    os.close(read_fd)
    return status, b"".join(chunks)


def main():
    work = Path(tempfile.mkdtemp(prefix="jb-host-py-"))
    ll = work / "hello.ll"
    obj = work / "hello.o"
    rt = work / "rt.o"
    so = work / "libhello.so"
    run([
        codegen(),
        "--target", "native",
        "--opt", "2",
        "--debug",
        "--emit-ll", str(ll),
        "-o", str(work / "hello.exe"),
        str(HELLO),
    ])
    run(["cc", "-c", "-O2", "-fno-fast-math", "-fPIC", "-o", str(obj), str(ll)])
    run(["cc", "-c", "-O2", "-std=c99", "-fPIC", "-o", str(rt), str(RT)])
    run(["cc", "-shared", "-o", str(so), str(obj), str(rt), "-lm"])
    lib = ctypes.CDLL(str(so))
    status, stdout = capture_entry(lib)
    if status != 0 or stdout != EXPECTED:
        fail(
            "python hello status {0} stdout {1!r} expected {2!r}".format(
                status, stdout, EXPECTED
            )
        )
    sys.stdout.write(
        "python ctypes hello: status {0} bytes {1} match examples/01-hello/expected.txt\n".format(
            status, len(stdout)
        )
    )
    sys.stdout.write("python: ok\n")


if __name__ == "__main__":
    main()
