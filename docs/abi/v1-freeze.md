# Junebug host ABI 2.1

2.1 adds the typed view publication (`jb_view`) to 2.0. `jb_paint` is still gone. The addition is an optional import, so the major stays 2. This document is the contract a host implements. The bytes below are what a 2.1 module produces.

`JB_HOST_ABI_MAJOR` is 2. `JB_HOST_ABI_MINOR` is 1. A host rejects a module whose major is not 2, and a module whose minor is greater than 1. A 2.1 host accepts 2.0 and 2.1 modules. Event-buffer exports do not raise the minor. A module that imports `jb_view` presents 2.1. A compute module and a state module without a view present 2.0.

The handshake runs before `WebAssembly.Module`, `WebAssembly.instantiate`, or the first import or export call. A mismatch throws `ABI_MISMATCH` and does not instantiate the module.

## Imports and exports

Imports come from the module `jb`. A program that is not a state module does not import `jb_state`.

| Symbol | Signature | Role |
|---|---|---|
| `jb_print` | `(const uint8_t *bytes, int32_t len) -> void` | Required. Printed text, including the trailing newline. |
| `jb_panic` | `(const uint8_t *bytes, int32_t len) -> void` | Required. One JSON panic line. |
| `jb_state` | `(const uint8_t *bytes, int32_t len) -> void` | Optional. Present only for a state module. |
| `jb_view` | `(const uint8_t *bytes, int32_t len) -> void` | Optional. Present only when a state module defines `view`. |
| `jb_random` | `(uint8_t *bytes, int32_t len) -> int32_t` | Optional. Present only when the program uses crypto. |

Exports that every module provides: `memory`, `jb_entry`, `jb_fail_ptr`, `jb_fail_len`, `jb_halt_code_get`.

A state module also exports `jb_event`, `jb_event_buf_ptr`, and `jb_event_buf_cap`. `jb_event_buf_cap` is 65536. Compute modules such as hello, words, and `pq` export none of those three and do not import `jb_state`.

There are no WASI imports on `wasm32-unknown-unknown`.

## How a `.jb` file declares a state module

A state module has no `main`. It defines `init`, which takes no arguments and gives `S`, and `update(state: S, action: A) gives S`. `S` and `A` are ordinary types. It may define a pure `view(state: S) gives V`. `V` is an ordinary type. An English screen lowers to the names `State`, `Action`, `ActionRef`, `ViewItem`, `View`, `init`, `update`, and `view`.

`jb_entry` calls `init`, retains that value, emits `jb_state`, and, when `view` exists, calls `view` and emits `jb_view`. Each `jb_event` calls `update`, retains the new value, emits `jb_state` and `jb_view` when present, and resets scratch. `jb_rt_shutdown` does not wipe the retained value. The guard is `jb_store_live`. An event before `jb_entry` traps with `event before entry`.

The retained value is copied into one of two arenas, one per side. Each side holds 64 KiB (65536 bytes). A copy that exceeds that side traps with halt code 71 and message `store state`.

A module that has `main` is not a state module, even when it also defines a function named `update`.

## `jb_state`

Byte 0 is format version `0x01`. Bytes `1 .. len-1` are compact UTF-8 JSON with no whitespace. The host must copy those bytes before `jb_state` returns and before any re-entrant `jb_event`. The next snapshot reuses the guest buffer.

| Value | JSON |
|---|---|
| `nothing` | `null` |
| `Bool` | `true` or `false` |
| `Int` | decimal digits |
| `Float` | the shortest decimal with a point. `nan`, `inf`, and `-inf` are `null` |
| `Text` | a JSON string. `\"`, `\\`, `\n`, and `\u00XX` for other bytes below `0x20` |
| `List`, `Set` | a JSON array, insertion order |
| `Map` | a JSON object, insertion order. Keys are `Text`, `Int`, `Bool`, or a nullary enum case, written as JSON strings |
| record | a JSON object. Keys are the field names, in declaration order |
| nullary enum | a JSON string, the case name |
| enum with fields | `{"caseName":{"field":value}}` |
| `T or nothing` | `null`, or `{"ok":value}` |
| `T or E` | `{"ok":value}` or `{"failed":value}` |

A function value, a key the table does not list, a depth past 64, a snapshot longer than an `int32` can express, or a retained value that exceeds the 64 KiB side arena traps with halt code 71. The messages are `state type`, `state key`, `state too long`, and `store state`.

A record state looks like this. The leading `0x01` is not part of the JSON.

```json
{"count":0}
```

A record with text, a list, a map, and an enum payload:

```json
{"n":2,"ok":true,"ratio":1.5,"line":"hi","nums":[1,2],"tags":{"a":1,"b":2},"mood":{"reading":{"title":"x"}}}
```

## `jb_view`

`jb_view(ptr, len)` carries the published view and the schema derived from its declared types. The host must copy those bytes before `jb_view` returns and before any re-entrant `jb_event`.

```text
[0x01, u32 little-endian S, S bytes of schema JSON, view JSON]
```

- Byte 0 is format version `0x01`.
- Bytes `1..5` are `S`, the schema byte length.
- Bytes `5..5+S` are compact UTF-8 schema JSON.
- The remaining bytes are compact UTF-8 view JSON using the value table under `jb_state`.

The schema is:

```json
{"version":1,"root":2,"types":[{"kind":"Record","fields":[{"name":"count","type":1}]},{"kind":"Int"},{"kind":"Record","fields":[{"name":"items","type":3}]},{"kind":"List","of":4},{"kind":"Enum","cases":[{"name":"title","fields":[{"name":"id","type":5},{"name":"text","type":5}]},{"name":"button","fields":[{"name":"id","type":5},{"name":"label","type":5},{"name":"action","type":6},{"name":"enabled","type":7}]}]},{"kind":"Text"},{"kind":"Enum","cases":[{"name":"unavailable","fields":[]},{"name":"available","fields":[{"name":"token","type":5}]}]},{"kind":"Bool"},null,null,...]}
```

`root` indexes `types`. An entry is one of `{"kind":"Int"}`, `Float`, `Bool`, `Text`, `Nothing`, `List` with `of`, `Set` with `of`, `Map` with `key` and `value`, `Or` with `ok` and `failed` (or `null`), `Record` with `fields: [{name, type}]`, or `Enum` with `cases: [{name, fields: [{name, type}]}]`. Unused ids are `null`.

An enum with fields is `{"case":{...}}`. A nullary case is the case name. A host decodes the view value against the schema and maps only declared roles and fields. The reference web host maps `title` to `h1` and `button` to `button` using `id`, `label`, `text`, `action`, and `enabled`; it carries no domain field or action names.

The counter view JSON is:

```json
{"items":[{"title":{"id":"title","text":"0"}},{"button":{"id":"add1ToCount","label":"+","action":{"available":{"token":"add1ToCount"}},"enabled":true}},{"button":{"id":"subtract1FromCount","label":"-","action":{"available":{"token":"subtract1FromCount"}},"enabled":true}}]}
```

A schema or value that does not match its declared type, a schema longer than the buffer, or an id out of range traps with halt code 71 and message `state type`. A view payload longer than an `int32` can express traps with `view too long`.

## `jb_event`

The export is `jb_event(ptr, len)`. The bytes are a framed envelope:

```text
[0x01, u32 little-endian N, N UTF-8 bytes]
```

`len` must be `5 + N`. The N bytes are the raw case name of a nullary `Action`, not a JSON string. `add1ToCount` is the twelve bytes of that name.

- `len == 0` after entry is a no-op. The state does not change and no new snapshot is emitted.
- `len < 0` or `len > 65536` traps before the copy, halt 71, message `event too long`.
- A null pointer with `len > 0`, `len < 5`, a first byte other than `0x01`, or an embedded `N` that is not `len - 5` traps with `event layout`.
- The copy uses `memmove`, so the host pointer may overlap the event buffer.
- An unknown name traps with `unknown action`. A case that has fields traps with `action payload`. A payload that starts with `{` is reserved and traps the same way. This version does not parse action payloads.
- An empty name (`len == 5`) is an unknown action.

Each accepted event runs `update`, retains the new `State`, emits `jb_state`, and resets scratch so linear memory stays bounded.

## Capability bag

The web host's bag slot for a snapshot is `store.snapshot`, backed by `jb_state`. The slot for a published view and schema is `view.snapshot`, backed by `jb_view`. The old slot was `ui.paint` / `jb_paint`.

The stress harness envelope (`JBCB`) keeps its own major, 1. That number is not `JB_HOST_ABI_MAJOR`. Its wasm import is `jb_state`.

## Verified platforms

Run on this machine (Linux, rustc 1.100.1, wasmtime 48.0.11, Node 22). A row that was not run stays open.

| Runner | Result |
|---|---|
| Linux native | `cargo test --locked` in `tools/` passed. `sh hosts/c/verify.sh` and `python3 hosts/python/verify.py` passed. |
| C99, Linux | `hosts/c/verify.sh`: hello writes 13 bytes, pq writes `pq ok\n`. |
| Python 3, Linux | `hosts/python/verify.py`: ctypes hello status 0, 13 bytes. |
| Node | `node hosts/web/verify.mjs`: view title `0 → 1 → 2 → 1`, with the schema-declared `title` and `button` roles and action tokens. 10,000 `add1ToCount` events then 100 more leave memory at 327680 bytes (327680 → 327680 → 327680). The note record's `Text` survived 10,100 `append` events at the same 327680 bytes. Oversize, truncated, and pre-entry events trap. |
| Chromium | Playwright Chromium: clicks `0 → 1 → 2 → 1`, soak title `10001`, memory 327680 → 327680 → 327680. |
| WebKit | Playwright WebKit: the same clicks, title, and memory. |
| Swift on Linux | The host source checks contract 2.1, accepts 2.0 and 2.1, and rejects major 1, major 3, and minor 2. Not executed here (no Swift toolchain). |
| Kotlin/JVM on Linux | The host source checks contract 2.1, accepts 2.0 and 2.1, and rejects major 1, major 3, and minor 2. Not executed here (no JDK used for this proof). |
| WASI (`wasmtime`) | `wasm_hello_and_words` and the other WASI cases in `tools/codegen/tests/execute.rs` passed under wasmtime 48.0.11. |
| macOS, Windows, iOS, Android | Not run on target hardware. |

## Known gaps

These defects stay. This version does not change them.

1. Emitted Swift always references `jb_event` from `JunebugModule.send`. Linking a module that does not export `jb_event` fails with `undefined reference to 'jb_event'`. `hosts/swift/event_stub.c` supplies a weak definition. Detail: `hosts/swift/BUGS.md`.
2. Emitted Kotlin `jb_random` fills a copy and returns only the status code, so entropy does not land in the caller's buffer when `copy` allocates. Hello and words do not call it. Detail: `hosts/kotlin/BUGS.md`.
3. The native runtime in `tools/codegen/rt/rt.c` defines `jb_fail_ptr` as `int32_t` and truncates the address. The contract type is `const uint8_t *`. On the failure path, `jb_entry` writes the text to stderr, frees the arena in `jb_rt_shutdown`, and then returns 1, so the saved pointer does not address live bytes after the return. Hosts that need the failure text on today's native runtime read that stderr line.
