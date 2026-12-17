"""Generated from the junebug host boundary.

Pointers are host pointers on native targets and indexes into the exported
linear memory on wasm32. Lengths are int32.

The host implements imports. The module implements exports. Optional
functions are present only when the program supports them: jb_state,
jb_schema, jb_effects, jb_random, jb_event, and jb_restore.

Importing this module uses only the Python standard library. wasmtime is
imported inside load_wasm when a Wasm host is constructed.
"""

from __future__ import annotations

import ctypes
from typing import Protocol

JB_HOST_ABI_MAJOR = 2
JB_HOST_ABI_MINOR = 1

class JunebugAbiError(RuntimeError):
    """The module ABI is not supported by this contract."""


def jb_host_abi_check(major: int, minor: int) -> None:
    """Fail fast when major differs or minor is newer than this contract."""
    if major != JB_HOST_ABI_MAJOR or minor > JB_HOST_ABI_MINOR:
        raise JunebugAbiError(
            f"junebug host ABI {major}.{minor} is not supported "
            f"by contract {JB_HOST_ABI_MAJOR}.{JB_HOST_ABI_MINOR}"
        )


class SigningKeyHandle(str):
    """A vault handle. The secret bytes stay in the host."""


class DecapsulationKeyHandle(str):
    """A vault handle. The secret bytes stay in the host."""


class SecretBytesHandle(str):
    """A vault handle. The secret bytes stay in the host."""


class JunebugImports(Protocol):
    """Imports the module expects. Optional methods may be absent."""

    def jb_print(self, ptr: int, length: int) -> None:
        """Bytes are the printed text, including the trailing newline."""
        ...

    def jb_panic(self, ptr: int, length: int) -> None:
        """One JSON panic line, including the trailing newline."""
        ...

    def jb_state(self, ptr: int, length: int) -> None:
        """Present only for a state module. Byte 0 is format version 1. The rest is compact UTF-8 JSON of the typed State. Copy the bytes before this call returns."""
        ...

    def jb_schema(self, ptr: int, length: int) -> None:
        """Present for state modules. Byte 0 is format version 1. The rest is the compact UTF-8 JSON contract for the module types."""
        ...

    def jb_effects(self, ptr: int, length: int) -> None:
        """Present when the module defines request. Byte 0 is format version 1. The rest is a compact UTF-8 JSON array of effects."""
        ...

    def jb_random(self, ptr: int, length: int) -> int:
        """Present only when the module uses crypto. Fill len bytes at ptr. Return 0, or nonzero if the host has no bytes."""
        ...

class JunebugExports(Protocol):
    """Exports the module provides. Optional methods may be absent."""

    def jb_entry(self) -> int:
        """Returns 0, 1 for a failure from main, or does not return on panic."""
        ...

    def jb_fail_ptr(self) -> int:
        """Pointer to the failure description when jb_entry returns 1."""
        ...

    def jb_fail_len(self) -> int:
        """Length of the failure description when jb_entry returns 1."""
        ...

    def jb_halt_code_get(self) -> int:
        """70 after a panic import, 71 after an internal runtime fault."""
        ...

    def jb_event(self, ptr: int, length: int) -> None:
        """Present only when the module lowers an event. The bytes are one self-describing action. The module copies every byte or traps. It does not truncate."""
        ...

    def jb_restore(self, ptr: int, length: int) -> None:
        """Present for state modules. Input bytes are [0x01, state JSON]. Replaces retained state and emits jb_state (and jb_effects when present)."""
        ...

    def jb_event_buf_ptr(self) -> int:
        """Present only beside jb_event. Guest pointer where the host writes the event envelope."""
        ...

    def jb_event_buf_cap(self) -> int:
        """Present only beside jb_event. Exact capacity in bytes. A longer jb_event traps. The module does not truncate."""
        ...

_c_i32 = ctypes.c_int32
_c_bytes = ctypes.POINTER(ctypes.c_uint8)

jb_print_fn = ctypes.CFUNCTYPE(None, _c_bytes, _c_i32)
jb_panic_fn = ctypes.CFUNCTYPE(None, _c_bytes, _c_i32)
jb_state_fn = ctypes.CFUNCTYPE(None, _c_bytes, _c_i32)
jb_schema_fn = ctypes.CFUNCTYPE(None, _c_bytes, _c_i32)
jb_effects_fn = ctypes.CFUNCTYPE(None, _c_bytes, _c_i32)
jb_random_fn = ctypes.CFUNCTYPE(_c_i32, _c_bytes, _c_i32)
jb_entry_fn = ctypes.CFUNCTYPE(_c_i32)
jb_fail_ptr_fn = ctypes.CFUNCTYPE(_c_bytes)
jb_fail_len_fn = ctypes.CFUNCTYPE(_c_i32)
jb_halt_code_get_fn = ctypes.CFUNCTYPE(_c_i32)
jb_event_fn = ctypes.CFUNCTYPE(None, _c_bytes, _c_i32)
jb_restore_fn = ctypes.CFUNCTYPE(None, _c_bytes, _c_i32)
jb_event_buf_ptr_fn = ctypes.CFUNCTYPE(_c_bytes)
jb_event_buf_cap_fn = ctypes.CFUNCTYPE(_c_i32)

def read_bytes(ptr: int, length: int) -> bytes:
    """Read length bytes at a native address."""
    if ptr == 0 or length <= 0:
        return b""
    return ctypes.string_at(ptr, length)


def read_text(ptr: int, length: int) -> str:
    """Decode read_bytes as UTF-8."""
    return read_bytes(ptr, length).decode("utf-8", "replace")


def bind_native(
    path: str,
    *,
    abi_major: int = JB_HOST_ABI_MAJOR,
    abi_minor: int = JB_HOST_ABI_MINOR,
) -> ctypes.CDLL:
    """Type the exports of a native shared library. Fails fast on ABI mismatch."""
    jb_host_abi_check(abi_major, abi_minor)
    lib = ctypes.CDLL(path)
    lib.jb_entry.argtypes = []
    lib.jb_entry.restype = _c_i32
    lib.jb_fail_ptr.argtypes = []
    lib.jb_fail_ptr.restype = _c_bytes
    lib.jb_fail_len.argtypes = []
    lib.jb_fail_len.restype = _c_i32
    lib.jb_halt_code_get.argtypes = []
    lib.jb_halt_code_get.restype = _c_i32
    if hasattr(lib, "jb_event"):
        lib.jb_event.argtypes = [_c_bytes, _c_i32]
        lib.jb_event.restype = None
    if hasattr(lib, "jb_restore"):
        lib.jb_restore.argtypes = [_c_bytes, _c_i32]
        lib.jb_restore.restype = None
    if hasattr(lib, "jb_event_buf_ptr"):
        lib.jb_event_buf_ptr.argtypes = []
        lib.jb_event_buf_ptr.restype = _c_bytes
    if hasattr(lib, "jb_event_buf_cap"):
        lib.jb_event_buf_cap.argtypes = []
        lib.jb_event_buf_cap.restype = _c_i32
    return lib


class WasmModule:
    """Typed exports of one wasmtime instance."""

    def __init__(self, store: object, instance: object) -> None:
        self._store = store
        self._exports = instance.exports(store)
        self._memory = self._exports["memory"]

    def jb_entry(self) -> int:
        """Returns 0, 1 for a failure from main, or does not return on panic."""
        fn = self._exports["jb_entry"]
        result = fn(self._store)
        return int(result)

    def jb_fail_ptr(self) -> int:
        """Pointer to the failure description when jb_entry returns 1."""
        fn = self._exports["jb_fail_ptr"]
        result = fn(self._store)
        return int(result)

    def jb_fail_len(self) -> int:
        """Length of the failure description when jb_entry returns 1."""
        fn = self._exports["jb_fail_len"]
        result = fn(self._store)
        return int(result)

    def jb_halt_code_get(self) -> int:
        """70 after a panic import, 71 after an internal runtime fault."""
        fn = self._exports["jb_halt_code_get"]
        result = fn(self._store)
        return int(result)

    def jb_event(self, ptr: int, length: int) -> None:
        """Present only when the module lowers an event. The bytes are one self-describing action. The module copies every byte or traps. It does not truncate."""
        try:
            fn = self._exports["jb_event"]
        except (KeyError, AttributeError, TypeError):
            raise JunebugAbiError("jb_event is not exported") from None
        result = fn(self._store, int(ptr), int(length))
        del result

    def jb_restore(self, ptr: int, length: int) -> None:
        """Present for state modules. Input bytes are [0x01, state JSON]. Replaces retained state and emits jb_state (and jb_effects when present)."""
        try:
            fn = self._exports["jb_restore"]
        except (KeyError, AttributeError, TypeError):
            raise JunebugAbiError("jb_restore is not exported") from None
        result = fn(self._store, int(ptr), int(length))
        del result

    def jb_event_buf_ptr(self) -> int:
        """Present only beside jb_event. Guest pointer where the host writes the event envelope."""
        try:
            fn = self._exports["jb_event_buf_ptr"]
        except (KeyError, AttributeError, TypeError):
            raise JunebugAbiError("jb_event_buf_ptr is not exported") from None
        result = fn(self._store)
        return int(result)

    def jb_event_buf_cap(self) -> int:
        """Present only beside jb_event. Exact capacity in bytes. A longer jb_event traps. The module does not truncate."""
        try:
            fn = self._exports["jb_event_buf_cap"]
        except (KeyError, AttributeError, TypeError):
            raise JunebugAbiError("jb_event_buf_cap is not exported") from None
        result = fn(self._store)
        return int(result)

    def read_bytes(self, ptr: int, length: int) -> bytes:
        if length <= 0:
            return b""
        data = self._memory.read(self._store, int(ptr), int(ptr) + int(length))
        return bytes(data)

    def read_text(self, ptr: int, length: int) -> str:
        return self.read_bytes(ptr, length).decode("utf-8", "replace")

    def failure_text(self) -> str:
        return self.read_text(self.jb_fail_ptr(), self.jb_fail_len())


def load_wasm(
    path: str,
    imports: JunebugImports,
    *,
    abi_major: int = JB_HOST_ABI_MAJOR,
    abi_minor: int = JB_HOST_ABI_MINOR,
) -> WasmModule:
    """Instantiate a module. wasmtime is imported here, not at module import."""
    jb_host_abi_check(abi_major, abi_minor)
    import wasmtime

    engine = wasmtime.Engine()
    store = wasmtime.Store(engine)
    linker = wasmtime.Linker(engine)
    def _jb_print(_caller: object, ptr: int, length: int) -> None:
        imports.jb_print(int(ptr), int(length))
    linker.define(
        store,
        "jb",
        "jb_print",
        wasmtime.Func(
            store,
            wasmtime.FuncType([wasmtime.ValType.i32(), wasmtime.ValType.i32()], []),
            _jb_print,
        ),
    )
    def _jb_panic(_caller: object, ptr: int, length: int) -> None:
        imports.jb_panic(int(ptr), int(length))
    linker.define(
        store,
        "jb",
        "jb_panic",
        wasmtime.Func(
            store,
            wasmtime.FuncType([wasmtime.ValType.i32(), wasmtime.ValType.i32()], []),
            _jb_panic,
        ),
    )
    if callable(getattr(imports, "jb_state", None)):
        def _jb_state(_caller: object, ptr: int, length: int) -> None:
            imports.jb_state(int(ptr), int(length))
        linker.define(
            store,
            "jb",
            "jb_state",
            wasmtime.Func(
                store,
                wasmtime.FuncType([wasmtime.ValType.i32(), wasmtime.ValType.i32()], []),
                _jb_state,
            ),
        )
    if callable(getattr(imports, "jb_schema", None)):
        def _jb_schema(_caller: object, ptr: int, length: int) -> None:
            imports.jb_schema(int(ptr), int(length))
        linker.define(
            store,
            "jb",
            "jb_schema",
            wasmtime.Func(
                store,
                wasmtime.FuncType([wasmtime.ValType.i32(), wasmtime.ValType.i32()], []),
                _jb_schema,
            ),
        )
    if callable(getattr(imports, "jb_effects", None)):
        def _jb_effects(_caller: object, ptr: int, length: int) -> None:
            imports.jb_effects(int(ptr), int(length))
        linker.define(
            store,
            "jb",
            "jb_effects",
            wasmtime.Func(
                store,
                wasmtime.FuncType([wasmtime.ValType.i32(), wasmtime.ValType.i32()], []),
                _jb_effects,
            ),
        )
    if callable(getattr(imports, "jb_random", None)):
        def _jb_random(_caller: object, ptr: int, length: int) -> int:
            return int(imports.jb_random(int(ptr), int(length)))
        linker.define(
            store,
            "jb",
            "jb_random",
            wasmtime.Func(
                store,
                wasmtime.FuncType([wasmtime.ValType.i32(), wasmtime.ValType.i32()], [wasmtime.ValType.i32()]),
                _jb_random,
            ),
        )
    module = wasmtime.Module.from_file(engine, path)
    instance = linker.instantiate(store, module)
    return WasmModule(store, instance)
