# Junebug host ABI 2.1

2.1 adds contract publication, payload actions, restore, and effects to 2.0. The additions are optional imports and exports, so the major stays 2. 2.0 replaced 1.1 and removed `jb_paint`; a symbol removal was a major bump. This document is the contract a host implements. The bytes below are what a 2.1 module produces.

`JB_HOST_ABI_MAJOR` is 2. `JB_HOST_ABI_MINOR` is 1. A host rejects a module whose major is not 2, and a module whose minor is greater than 1. A 2.1 host accepts 2.0 and 2.1 modules. Event-buffer exports do not raise the minor. A module that imports `jb_schema` presents 2.1. Compute modules such as hello, words, and `pq`, and state modules that do not import `jb_schema`, present 2.0.

The handshake runs before `WebAssembly.Module`, `WebAssembly.instantiate`, or the first import or export call. A mismatch throws `ABI_MISMATCH` and does not instantiate the module.

## Imports and exports

Imports come from the module `jb`. A program that is not a state module does not import `jb_state`, `jb_schema`, or `jb_effects`.

| Symbol | Signature | Role |
|---|---|---|
| `jb_print` | `(const uint8_t *bytes, int32_t len) -> void` | Required. Printed text, including the trailing newline. |
| `jb_panic` | `(const uint8_t *bytes, int32_t len) -> void` | Required. One JSON panic line. |
| `jb_state` | `(const uint8_t *bytes, int32_t len) -> void` | Optional. Present only for a state module. |
| `jb_schema` | `(const uint8_t *bytes, int32_t len) -> void` | Optional. Present when a state module publishes its contract. A module that imports it presents 2.1. |
| `jb_effects` | `(const uint8_t *bytes, int32_t len) -> void` | Optional. Present when a state module defines `to request`. |
| `jb_random` | `(uint8_t *bytes, int32_t len) -> int32_t` | Optional. Present only when the program uses crypto. |

Exports that every module provides: `memory`, `jb_entry`, `jb_fail_ptr`, `jb_fail_len`, `jb_halt_code_get`.

A state module also exports `jb_event`, `jb_event_buf_ptr`, and `jb_event_buf_cap`. `jb_event_buf_cap` is 65536. A state module may also export `jb_restore`. Compute modules such as hello, words, and `pq` export none of the event symbols and do not import `jb_state`.

There are no WASI imports on `wasm32-unknown-unknown`.

## How a `.jb` file declares a state module

A state module has no `main`. It defines `init`, which takes no arguments and gives `S`, and `update(state: S, action: A) gives S`. `S` and `A` are ordinary types. An English screen lowers to the names `State` and `Action`. A state module may also define a pure `to request(state: S) gives List of (Effect of Reply)` and an `Action` case `hearing(receipt: Receipt of Reply)` when it uses effects.

`jb_entry` calls `jb_schema` once when the module imports it, before `init` and before the first state emission. It calls `init`, retains that value, and emits it. Each `jb_event` calls `update`, retains the new value, emits it, and resets scratch. `jb_rt_shutdown` does not wipe the retained value. The guard is `jb_store_live`. An event before `jb_entry` traps with `event before entry`.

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

## `jb_schema`

A state module may import `jb_schema(ptr, len)`. The runtime calls it once during `jb_entry`, before `init` and before any `jb_state` emission. Byte 0 is format version `0x01`. Bytes `1 .. len-1` are compact UTF-8 JSON. The host must copy the bytes before `jb_schema` returns.

```json
{"version":1,"state":1,"action":2,"request":null,"types":[null,{"kind":"Record","name":"State","fields":[{"name":"count","type":3}]},{"kind":"Enum","name":"Action","cases":[{"name":"add1ToCount","fields":[]},{"name":"setCount","fields":[{"name":"value","type":3}]}]},{"kind":"Int"}]}
```

- `version` is `1`.
- `state` is the type id of `S`, the `State` type.
- `action` is the type id of `A`, the full `Action` enum, with every case name and the name and type of every field.
- `request` is the type id of the request list, the return type of `to request`, when the module defines it; otherwise `null`.
- `types` is indexed by type id from 0 through 63. An unused id is `null`. The example omits the trailing unused slots.

Each type entry is an object with a `kind`:

| `kind` | other keys |
|---|---|
| `Int`, `Float`, `Bool`, `Text`, `Nothing` | none |
| `List`, `Set` | `of`: a type id |
| `Map` | `key`: a type id, `value`: a type id |
| `Or` | `ok`: a type id, `failed`: a type id or `null` |
| `Record` | `name` optional, `fields`: array of `{name, type}` |
| `Enum` | `name` optional, `cases`: array of `{name, fields}`, where each field is `{name, type}` |

The schema lets an adapter discover the contract of the program at runtime. It is the same contract that `jb build --emit-bindings ts` writes as TypeScript.

## `jb_event`

The export is `jb_event(ptr, len)`. Byte 0 selects the envelope.

Version 1 carries a nullary action:

```text
[0x01, u32 little-endian N, N UTF-8 bytes]
```

`len` must be `5 + N`. The N bytes are the raw case name of a nullary `Action`, not a JSON string. `add1ToCount` is the eleven bytes of that name.

Version 2 carries an action with named fields:

```text
[0x02, u32 little-endian N, N UTF-8 bytes, u32 little-endian M, M bytes of JSON]
```

`len` must be `9 + N + M`. The N bytes are the raw case name. The M bytes are compact UTF-8 JSON for an object of the action's named fields, using the value table under `jb_state`. A nullary action in version 2 uses an empty object `{}`.

- `len == 0` after entry is a no-op. The state does not change and no new snapshot is emitted.
- `len < 0` or `len > 65536` traps before the copy, halt 71, message `event too long`.
- A null pointer with `len > 0`, a truncated frame, a first byte other than `0x01` or `0x02`, or an embedded length that does not match `len` traps with `event layout`.
- The copy uses `memmove`, so the host pointer may overlap the event buffer.
- An unknown name traps with `unknown action`.
- In version 1, a name that has fields traps with `action payload`. A name that starts with `{` is reserved and traps the same way. A name that is empty (`len == 5`) is an unknown action.
- In version 2, a body that is not a JSON object, has trailing bytes, is missing a field, has an extra field, or gives a field the wrong type traps with `action payload`.

Each accepted event runs `update`, retains the new `State`, emits `jb_state`, calls `jb_effects` when the module imports it, and resets scratch so linear memory stays bounded.

## `jb_restore`

A state module may export `jb_restore(ptr, len)`. The input is the same bytes as a `jb_state` snapshot: `[0x01, compact JSON of State]`. The host calls it only after `jb_entry`.

On success it replaces the retained state from the snapshot and emits a fresh `jb_state`, and `jb_effects` when the module imports it, before returning. The host copies those bytes as usual.

| Condition | Message |
|---|---|
| called before `jb_entry` | `restore before entry` |
| `len < 0` or `len > 65536` | `restore too long` |
| bad version, bad length, bad JSON syntax, or trailing bytes | `restore layout` |
| valid JSON that does not match the `State` schema | `state type` |

## `jb_effects`

A state module may define a pure `to request(state: S) gives List of (Effect of Reply)`. After each `jb_state`, the runtime calls the optional import `jb_effects(ptr, len)`. Byte 0 is format version `0x01`. Bytes `1 .. len-1` are compact UTF-8 JSON for the request list, using the `jb_state` value table.

`Effect` is an enum with cases `get(url, reply)`, `wait(millis, reply)`, `save(key, value, reply)`, and `load(key, reply)`. `Receipt` is an enum with cases `ok(reply, value)` and `failed(reply, detail)`. Both are generic over `Reply`. An effect with fields is written as `{"get":{"url":"...","reply":...}}`, and a receipt is `{"ok":{"reply":...,"value":"..."}}` or `{"failed":{"reply":...,"detail":"..."}}`.

The host must copy the bytes before `jb_effects` returns. It compares the new list with the previous list by structural equality and performs effects that are not in the previous list through its capability bag or adapter world.

| Operation | Arguments | Success receipt | Failure receipt |
|---|---|---|---|
| `get` | `url` | `ok(reply, value)` | `failed(reply, detail)` |
| `wait` | `millis` | `ok(reply, value)` | `failed(reply, detail)` |
| `save` | `key`, `value` | `ok(reply, value)` | `failed(reply, detail)` |
| `load` | `key` | `ok(reply, value)` | `failed(reply, detail)` |

When an effect finishes, the host sends one action, `hearing(receipt)`, through a version 2 `jb_event`, if that effect is still in the latest request list. If the effect has left the list, the receipt is discarded. The `reply` field of the effect is echoed in the receipt. The guest's `Action` enum must contain `hearing(receipt: Receipt of Reply)`.

No network capability is added to 0.3.0. The host or adapter supplies the handlers for `get`, `wait`, `save`, and `load`.

## Capability bag

The web host's bag slot for a snapshot is `store.snapshot`, backed by `jb_state`. The old slot was `ui.paint` / `jb_paint`. World operations for `get`, `wait`, `save`, and `load` come from the host or adapter, not from a new 0.3.0 capability.

The stress harness envelope (`JBCB`) keeps its own major, 1. That number is not `JB_HOST_ABI_MAJOR`. Its wasm import is `jb_state`.

## Per-program TypeScript bindings

`jb build ... --emit-bindings ts [--bindings-out <path>]` writes a TypeScript file for this module. It contains the `State` type, the `Action` discriminated union keyed by `kind`, the request and effects types, and `encodeAction(action)` returning `{name, fields}`. By default the file sits beside the artifact with `.bindings.ts` in its name. This is per program, unlike the five generic host contracts written by `--emit-host`.

## Verified platforms

Run on this machine at the 2.0 freeze (Linux, rustc 1.100.1, wasmtime 48.0.11, Node 22). These rows cover 2.0 behavior unless a row says otherwise. A row that was not run stays open. The 2.1 additions are not covered by these rows.

| Runner | Result |
|---|---|
| Linux native | `cargo test --locked` in `tools/` passed. `sh hosts/c/verify.sh` and `python3 hosts/python/verify.py` passed. |
| C99, Linux | `hosts/c/verify.sh`: hello writes 13 bytes, pq writes `pq ok\n`. |
| Python 3, Linux | `hosts/python/verify.py`: ctypes hello status 0, 13 bytes. |
| Node | `node hosts/web/verify.mjs`: counts `0 → 1 → 2 → 1`. 10,000 `add1ToCount` events then 100 more leave memory at 327680 bytes (327680 → 327680 → 327680). The note record's `Text` survived 10,100 `append` events at the same 327680 bytes. Oversize, truncated, and pre-entry events trap. |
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
