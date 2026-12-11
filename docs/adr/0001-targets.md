# Targets

spec: 0.2.0

sources: SPEC.md §2.3, §2.6, §8.1, §9, §10, §11, §14.3, §14.6, §14.8, docs/gaps.md, tools/checker, changes/JCP-0003.md

- [SPEC.md](../../SPEC.md)
- [Gaps](../gaps.md)
- [Pipeline](../map/pipeline.md)

This record decides the Phase 2 targets.

It does not change SPEC.md.

It does not change the grammar.

No platform is claimed here.

A platform is claimed only after the proof gate has run on it.

## Decision

Release builds are native code through LLVM, and Wasm from the same LLVM wasm32 backend.

Cranelift is deferred.

It is not a Phase 2 backend, and it is not the dev backend.

Dev builds use the same typed IR and the same clang, at `-O0`.

React stays an optional view adapter.

It paints a `Node` tree.

It is not the host, and junebug stays a language.

SPEC §2.6 and decision d17 already lock this release path.

This record chooses the smallest compiler that can honor that lock.

One typed IR.

One runtime.

Two clang triples for Wasm, plus the host triple.

## What this path gives up

The compiler depends on a system clang.

Phase 2 does not link libLLVM.

Release compiles at `-O2` are slower than a Cranelift-shaped dev compiler would be.

That latency is unmeasured, because Cranelift did not run.

A browser program is a Wasm module plus a small loader.

It is not a raw JavaScript payload.

iOS and Android are not language targets.

A view adapter may paint there later.

The language does not grow FFI to reach them.

SPEC §2.2 lists FFI as a non-goal.

The JavaScript `Int` cost in §2.3 stays unpaid, because JavaScript is not a release target.

TypeScript would pay that same cost, then ask `tsc` to accept the emit.

Node, Bun, Deno, and the browser would still be required.

A React bundler takes a TypeScript module as source.

Wasm needs a loader next to the module.

That ease is what this path gives up.

A hand-written `.d.ts` can still name the adapter for those callers.

The program stays LLVM and Wasm.

JCP-0003 lowered a few programs to C by hand.

That C is evidence.

It is not a crate, and Phase 2 does not grow it into the compiler.

## Options

Eight options are scored below.

A score is a judgment about the toolchain.

A score is not a claim that junebug runs there.

### LLVM native and LLVM wasm32

One emitter writes LLVM IR for each triple.

The typed IR is shared.

Pointer width is chosen per triple, because wasm32 pointers are 32 bits.

JCP-0003 already ran clang 18 this way on hand-lowered C.

Native hello cold start had mean 0.461 ms, n=40, on that C binary.

The fused loop was 1.154× an equivalent C loop.

The same lowering under `clang --target=wasm32` took mean 3.240 ms, against 2.535 ms native.

Those numbers are the spike.

They are not Phase 2 results.

### Cranelift as the only backend

Cranelift emits native code for the arches Wasmtime uses.

It does not emit Wasm.

A sole Cranelift backend cannot build the release path in §2.6.

It did not run for 0.2.0.

### Cranelift for dev, LLVM for release

This keeps the reach of the LLVM path and hopes for faster dev compiles.

It adds a second lowering of `Int`, `Float`, `Map`, and `Set`.

The measured compile miss in JCP-0003 was the Python re-check, mean 261.181 ms.

It was not LLVM.

The Rust checker is already the frontend.

A second backend does not fix a checker.

### Wasm only

WASI plus the browser, with no native binary.

Server programs would start inside wasmtime.

The spike's native startup and the 1.154× loop would be given up.

§2.6 requires native and Wasm.

### Transpile to JavaScript

The browser story is the host engine, and source maps are a good fit.

§2.3 says a 64-bit checked `Int` needs BigInt or a checked double on JS.

Map insertion order happens to match JS `Map`.

The rest of the operator table does not come for free.

A JS target also pulls React back toward the host.

§14.8 forbids that.

### Transpile to TypeScript

This option emits `.ts` and a matching `.d.ts`.

Browsers, Node, Bun, and Deno run the JavaScript that `tsc` emits.

They do not run the types.

Desktop and mobile stay a web view or React Native around that engine.

Embedded has no engine here.

Startup is the engine startup.

`tsc` is build time, not process start.

The runtime bundle matches the JavaScript option.

`.d.ts` is for the compiler and the editor.

It is not bytes on the page.

Debuggability is source maps plus static types on the generated text.

The map has to land on the `.jb` file.

A map that lands on the generated `.ts` shows the wrong source.

Checked `Int` is the cost §2.3 saved for this record.

BigInt does not trap at 64 bits, so each op still checks the range and panics with JB5001.

A JavaScript `number` is wrong once the magnitude needs more than 53 bits of mantissa.

Float `is` is not JavaScript `===` until nan and `-0.0` are handled.

React interop is real, and it is the risk.

A typed function that returns the `Node` tree can be called from React.

A generator that emits JSX makes React the language.

§14.8 allows the first and rejects the second.

The hand-written `.ts` twins under `examples/` are oracles.

They were not produced by a compiler.

Keeping `tsc --strict` aligned with `jb-check` is a second type checker.

Build cost stays 0, the same cell as raw JS, and the work is larger.

### Transpile to Swift

Swift structs and ARC match §10.2 on Apple platforms.

The Swift twins in `examples/` were not run.

SPEC §1.4 records that.

A Swift target is a second semantics, and it has no browser.

### Transpile to Kotlin

Kotlin `Int` is 32-bit.

Junebug `Int` is 64-bit, so the lowering would be `Long`, with checked overflow added by hand.

Android is the reason to want Kotlin.

The view adapter can be Compose without compiling the language to Kotlin.

Browser and iOS would be still more Kotlin backends.

## Scores

Reach: 2 means the toolchain emits that platform.

1 means a host or a web view can carry it.

0 means no.

Startup: 2 is native-class.

1 is an engine, or unmeasured.

0 is a known slow shape.

Size: 2 is a small self-contained artifact.

1 is larger, or the engine dominates.

Every size cell is a judgment.

No binary size was measured.

Debug: 2 means line-level DWARF or source maps.

1 means a partial story.

Build: 2 means one backend and a light toolchain.

1 means clang, or one extra semantics.

0 means a second backend or a second semantics.

| option | desktop | server | browser | iOS | Android | embedded | startup | size | debug | build |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| LLVM native + LLVM wasm32 | 2 | 2 | 2 | 1 | 1 | 1 | 2 | 1 | 2 | 1 |
| Cranelift only | 1 | 1 | 0 | 0 | 0 | 0 | 1 | 1 | 1 | 1 |
| Cranelift dev, LLVM release | 2 | 2 | 2 | 1 | 1 | 1 | 2 | 1 | 1 | 0 |
| Wasm only | 1 | 2 | 2 | 1 | 1 | 0 | 1 | 1 | 1 | 1 |
| JavaScript | 1 | 1 | 2 | 1 | 1 | 0 | 2 | 2 | 2 | 0 |
| TypeScript `.ts` and `.d.ts` | 1 | 1 | 2 | 1 | 1 | 0 | 2 | 2 | 2 | 0 |
| Swift | 1 | 1 | 0 | 2 | 0 | 0 | 1 | 1 | 2 | 0 |
| Kotlin | 1 | 2 | 1 | 1 | 2 | 0 | 1 | 1 | 1 | 0 |

The LLVM row does not win by adding the columns.

JavaScript and TypeScript score higher on payload size, source maps, and a warm engine.

TypeScript matches the JavaScript row.

The cells match because the engine is the same and the types are erased.

`.d.ts` does not add a platform, a faster start, or a smaller page.

It also does not lift the build cell.

A second type checker is more work than untyped JS.

Both lose to the release path on checked `Int` and on the adapter rule.

Against LLVM native and Wasm, TypeScript is the easier import inside a React app.

The caller gets types, a bundler, and a source map.

This path gives that up.

`Int` stays on the CPU, and overflow is a flag, not a BigInt range check.

Native and WASI do not link a JS engine.

The browser still loads a small loader for the Wasm module.

That loader is not a TypeScript program of the user's code.

A later `.d.ts` can name `jb_paint` and `jb_event` for TypeScript callers.

Junebug does not have to emit `.ts` for that file to exist.

Cranelift-for-dev matches LLVM on reach and loses on build.

Two lowerings of JB5001 is the wrong saving.

Wasm-only matches the browser and loses the native path §2.6 requires.

Swift wins iOS and is still a second language.

Kotlin wins Android and starts from a 32-bit `Int`.

## Semantics on LLVM and Wasm

Both targets implement SPEC 0.2.0.

The typed IR has no unchecked integer operator.

Codegen cannot emit a raw `add`, `sdiv`, or `srem` for junebug `Int`.

### Int, JB5001, and JB5003

`+`, `-`, `*`, and unary `-` lower to `llvm.sadd.with.overflow.i64` and the sub, mul, and negation twins.

Wasm uses `i64.add`, `i64.sub`, and `i64.mul` only after an explicit overflow check.

On overflow, the runtime calls `jb_panic` with JB5001.

A panic is not an LLVM `unreachable` on a poison value.

`/` and `mod` check the divisor before any divide instruction.

LLVM `sdiv` and `srem` are undefined on a zero divisor.

They are also undefined when the dividend is the minimum `Int` and the divisor is `-1`.

Wasm `i64.div_s` traps on both of those.

A trap is not a JB code, and it does not choose JB5001 versus JB5003.

The check runs first.

| case | result |
| --- | --- |
| divisor is 0 | JB5003, then `sdiv` and `srem` are not emitted |
| minimum `Int` divided by `-1` | JB5001, and `sdiv` is not emitted |
| minimum `Int` modulo `-1` | the value 0, and `srem` is not emitted |
| every other pair | `sdiv` or `srem`, toward zero, sign of `mod` follows the dividend |

Wasm `i64.rem_s` of that minimum pair is already 0.

The emitter still skips the instruction on a zero divisor so the process exits 70 with a diagnostic.

This matches `int_div`, `int_mod`, `int_neg`, `int_add`, `int_sub`, and `int_mul` in `tools/checker/src/total/eval.rs`.

Those functions are the oracle.

The runtime must agree with them.

### Float

`+`, `-`, `*`, `/`, and unary `-` are IEEE 754 binary64.

They do not panic.

The emitter sets no `nnan`, no `ninf`, and no fast-math flags.

`1.0 / 0.0` is infinity.

`0.0 / 0.0` is nan.

Float `mod` is not LLVM `frem` and not a bare Wasm remainder.

Those are not the truncating remainder in §8.1.

One runtime helper, `jb_fmod_trunc`, implements `fmod_trunc` from the oracle.

A zero divisor, a nan operand, or an infinite dividend yields nan.

An infinite divisor with a finite dividend returns the dividend.

Every nan result is replaced with one quiet nan, bits `0x7ff8000000000000`, before the value is stored.

§9.6 allows that so a native build and a Wasm build agree.

`-0.0` is preserved.

Float `is` is ordered equal, so `nan is nan` is false and `-0.0 is 0.0` is true.

### Map and Set order

Iteration order is insertion order.

`is` ignores that order.

`set` of a key that is already present replaces the value and leaves the key where it is.

`add` of an element that is already present does not move it.

`remove`, then `set` or `add`, appends.

The runtime value is an insertion-ordered structure in `jb-rt`.

It is not host hash iteration, and it is not a tree ordered by key.

Native and Wasm link the same crate, so the order has one implementation.

### Nothing, try, and or else

There are no exceptions and no landing pads.

LLVM `invoke` is not used.

The Wasm exception proposal is not used.

`Nothing` is an empty return.

`T or nothing` and `T or E` are a tag byte plus a payload.

`try` and `or else` lower to blocks.

The right-hand block of `or else` runs only when the left is `nothing` or a failure.

`and` and `or` use the same shape, so a panic in a skipped operand does not run.

`fail` ends the block by returning the failure tag.

A dropped `or`-type is JB2006 in the type checker, not a runtime check.

`main` that returns a failure prints `.description` to stderr and exits 1.

`jb_panic` writes one §11.4 diagnostic as JSON to stderr and exits 70.

The code is JB5000, JB5001, JB5002, or JB5003.

The file and line come from the IR span.

### Adapter boundary

§2.2 bans FFI in the language.

§14.8 still needs a boundary an adapter can call.

The boundary is runtime, not a language feature.

The value that crosses it is `Node of A` from §14.6.

Twelve node kinds, in declaration order.

`jb-rt` encodes `List of (Node of A)` as one byte buffer.

There is no second node schema.

Native code calls a C ABI:

```c
void jb_paint(const uint8_t *bytes, int32_t len);
void jb_event(const uint8_t *bytes, int32_t len);
```

`jb_paint` hands the current tree to the adapter.

`jb_event` carries an action back, including `typing`, `switching`, and `hearing`.

Wasm exports those two functions and a linear memory.

That pair is the component boundary.

A WIT package may name it later.

Phase 2 does not require the component linker.

The proof is a browser that calls the exports.

React may implement the adapter.

Another painter may implement it.

The program cannot tell which one ran.

## Pipeline

The Rust workspace is the compiler.

The Python lexer and parser under `tools/` are earlier tools.

Phase 2 does not extend them.

| stage | crate | file today | phase 2 |
| --- | --- | --- | --- |
| lexer | jb-check | tools/checker/src/lex.rs | keep |
| parser | jb-check | tools/checker/src/parse.rs | keep |
| syntax tree | jb-check | tools/checker/src/node.rs | keep, untyped |
| profiles, shadow, purity | jb-check | tools/checker/src/check.rs, shadow.rs | keep |
| operator types | jb-check | tools/checker/src/total/types.rs | grows into the type checker |
| value oracle | jb-check | tools/checker/src/total/eval.rs | keep, codegen must match it |
| typed IR | jb-ir | no file | new, the only codegen input |
| LLVM text | jb-codegen | no file | new, then system clang |
| runtime | jb-rt | no file | new, C ABI, host and wasm32 |
| proof | jb-conformance | tools/conformance | gains this gate when codegen exists |

`node.rs` stays a syntax tree.

It is an untyped bag of slots behind `Rc`.

The type checker does not ask codegen to read it.

`total/eval.rs` stays the value oracle.

It is not thrown away, and it is not the runtime.

New crates are `tools/ir`, `tools/codegen`, and `tools/runtime`.

They sit in the existing workspace.

No parallel prototype compiler is added beside them.

```mermaid
flowchart LR
  source[source text] --> lexer --> parser --> tree[syntax tree]
  tree --> checker --> ir[typed IR]
  ir --> llvm[LLVM IR text]
  llvm --> clang[clang]
  clang --> native[host binary]
  clang --> wasi[wasm32-wasip1]
  clang --> browser[wasm32-unknown-unknown]
  rt[jb-rt] --> native
  rt --> wasi
  rt --> browser
```

`jb-codegen` writes LLVM IR text and stops.

clang compiles it.

`-O2` is the release build.

`-O0` is the dev build.

Both use `-g`.

rustc builds `jb-rt` as a staticlib for the host and for each wasm32 triple.

clang links that library.

The link is part of the proof.

If the link fails, the fix is the link.

The fix is not a second runtime written in C.

## Typed IR

This is the compiler's answer to gaps 1 and 2.

Gap 1 asks for a per-node LLVM form and a per-node Wasm form.

Gap 2 asks for an IR between the checker and the targets.

The IR below is that boundary.

Per-node LLVM and Wasm are the emitters, not a second spec.

SPEC.md stays semantic.

The emitters are checked by the oracle and by the proof gate.

```rust
struct Module { funcs: Vec<Func> }

struct Func {
    params: Vec<(Name, Ty)>,
    ret: Ty,
    blocks: Vec<Block>,
}

struct Block {
    insts: Vec<Inst>,
    term: Term,
}

struct Inst {
    span: Span,
    op: Op,
    dst: Option<Value>,
}

enum Ty {
    Int,
    Float,
    Bool,
    Text,
    Nothing,
    Never,
    List(Box<Ty>),
    Map(Box<Ty>, Box<Ty>),
    Set(Box<Ty>),
    Or { ok: Box<Ty>, fail: Option<Box<Ty>> },
    Named(String),
    Func { params: Vec<Ty>, ret: Box<Ty> },
}

enum Op {
    AddInt, SubInt, MulInt, NegInt,
    DivInt, ModInt,
    AddFloat, SubFloat, MulFloat, DivFloat, NegFloat,
    ModFloat,
    Eq,
    CallRt(&'static str),
}

enum Term {
    Return(Value),
    Branch { cond: Value, then_b: BlockId, else_b: BlockId },
    Panic { code: u16 },
}
```

`Or.fail` is absent when the other arm is `nothing`.

`DivInt` and `ModInt` are the checked forms.

There is no unchecked twin.

`ModFloat` means `jb_fmod_trunc`.

`CallRt` is `jb_print`, `jb_panic`, `jb_map_set`, `jb_map_remove`, `jb_map_keys`, `jb_set_add`, `jb_set_remove`, and `jb_set_items`.

`try`, `or else`, `and`, and `or` are `Branch` terms.

They are not operators that evaluate both sides.

`Panic.code` is 5000, 5001, 5002, or 5003.

`Span` keeps the source file, line, and column for the diagnostic and for DWARF.

A later Cranelift backend, if June asks for one, must read this IR.

It must not grow its own tree.

## Proof gate

No platform is claimed until both programs have run on it.

The two programs are `examples/01-hello/main.jb` and `examples/06-words/main.jb`.

Hello is the smallest program.

Words is a real program: a `Map`, `or else`, `reduce`, and `print`.

Words sorts before it prints, so its output does not show insertion order.

The witness below must also run on that platform, or the claim is refused.

A pass on one clang triple does not claim another triple.

iOS, Android, embedded, Cranelift, JavaScript, TypeScript, Swift, and Kotlin stay unclaimed until both programs have run there too.

This record does not run the gate.

The compiler does not exist yet.

### Commands

Record the host triple with `clang -dumpmachine`.

The native claim uses that string.

`-O2` and `-g` are required for the claim.

```sh
jb-codegen --target native --opt 2 --debug examples/01-hello/main.jb -o /tmp/jb-hello
/tmp/jb-hello > /tmp/jb-hello.out
diff -u examples/01-hello/expected.txt /tmp/jb-hello.out

jb-codegen --target native --opt 2 --debug examples/06-words/main.jb -o /tmp/jb-words
/tmp/jb-words > /tmp/jb-words.out
diff -u examples/06-words/expected.txt /tmp/jb-words.out
```

Pass: each compiler exit is 0, each program exit is 0, each `diff` exit is 0.

`examples/01-hello/expected.txt` is the 13 bytes `hello, world\n`.

`examples/06-words/expected.txt` is the 32 bytes `5 distinct words\nthe x3, and x2\n`.

WASI uses `wasm32-wasip1`.

A clang that only accepts `wasm32-wasi` is the same target.

If the triple is rejected, WASI is not claimed.

```sh
jb-codegen --target wasm32-wasip1 --opt 2 --debug examples/01-hello/main.jb -o /tmp/jb-hello.wasm
wasmtime /tmp/jb-hello.wasm > /tmp/jb-hello.wasi.out
diff -u examples/01-hello/expected.txt /tmp/jb-hello.wasi.out

jb-codegen --target wasm32-wasip1 --opt 2 --debug examples/06-words/main.jb -o /tmp/jb-words.wasm
wasmtime /tmp/jb-words.wasm > /tmp/jb-words.wasi.out
diff -u examples/06-words/expected.txt /tmp/jb-words.wasi.out
```

Pass: wasmtime exits 0 and both diffs exit 0.

The browser target is `wasm32-unknown-unknown`.

`jb_print` is an import from the page.

Node's `WebAssembly.instantiate` does not count.

JCP-0003 called Wasm from Node.

That run does not satisfy this gate.

```sh
jb-codegen --target wasm32-unknown-unknown --opt 2 --debug examples/01-hello/main.jb -o /tmp/jb-hello.browser.wasm
jb-codegen --target wasm32-unknown-unknown --opt 2 --debug examples/06-words/main.jb -o /tmp/jb-words.browser.wasm
node tools/codegen/proof/browser.mjs /tmp/jb-hello.browser.wasm examples/01-hello/expected.txt
node tools/codegen/proof/browser.mjs /tmp/jb-words.browser.wasm examples/06-words/expected.txt
```

`browser.mjs` launches headless Chromium, loads the module, and compares the page text to the file.

Pass: the process exits 0 for both modules.

The harness is part of the codegen work.

It is not in this change.

### Witness

Save this as `conformance/targets/semantics.jb` when the compiler lands.

`jb-check parse` accepts this program and the two panic programs below.

`jb-check core` and `jb-check shadow` accept it too.

The type checker is not finished, so the `Map.empty` context is not proved yet.

```junebug
to main
  let m: Map of Text and Int be Map.empty.set("b", 1).set("a", 2).set("c", 3)
  print(m.keys.join(", "))
  let replaced be m.set("a", 9)
  print(replaced.keys.join(", "))
  let moved be replaced.remove("a").set("a", 4)
  print(moved.keys.join(", "))
  let s: Set of Text be Set.empty.add("b").add("a").add("b")
  print(s.items.join(", "))
  let s2 be s.remove("b").add("b")
  print(s2.items.join(", "))
  let missing: Int be Map.empty.get("missing") or else 0
  print("{missing}")
  print("{-5 mod 2}")
  print("{5 mod -2}")
  print("{-5.0 mod 2.0}")
  print("{1.0 / 0.0}")
  print("{0.0 / 0.0}")
  print("{-0.0 is 0.0}")
  print("{0.0 / 0.0 is 0.0 / 0.0}")
```

Stdout must be these bytes, including the final newline:

```text
b, a, c
b, a, c
b, c, a
b, a
a, b
0
-1
1
-1.0
inf
nan
true
false
```

Float spelling follows `show_f` in `tools/checker/src/total/eval.rs`.

The spec does not lock those spellings yet.

See the candidate buggies.

Two panic programs run as their own processes.

Stdout is empty.

Stderr is one JSON object.

`severity` is `panic`.

The process exits 70.

```junebug
to main
  print("{9223372036854775807 + 1}")
```

`code` is JB5001.

```junebug
to main
  print("{1 / 0}")
```

`code` is JB5003.

The same shape with `1 mod 0` is also JB5003.

The minimum `Int` divided by `-1` cannot be spelled in a `.jb` file today.

The runtime test still covers it.

It calls `int_div` and `int_mod` from the oracle with the bits `i64::MIN` and `-1`.

`int_div` must be JB5001.

`int_mod` must be 0.

The emitted LLVM must match, without `sdiv` or `srem` on that pair.

That test lives in `jb-rt` when the runtime is built.

This change does not add it.

## Candidate buggies

These are notes for June.

They are not filed changes.

SPEC.md was not edited.

### Already in docs/gaps.md

Gap 1. No per-node LLVM or Wasm form.

This record puts that form in the emitters.

It does not add it to the spec.

Gap 2. No IR between the checker and the targets.

The typed IR above is the compiler's IR.

It is not a spec section.

Gap 4. No adapter function signature.

`jb_paint` and `jb_event` are the sketch.

§14.8 still has no signature.

### New

No spelling for the minimum `Int`.

A negative literal is unary minus of a decimal token.

The token `9223372036854775808` does not fit in a 64-bit `Int`.

Unary minus of the minimum panics with JB5001.

`Int.parse` does not say whether it accepts that text.

A program cannot name the value that makes `/` panic and `mod` return 0.

Corner descriptions are not specified.

`show_f` writes `inf`, `-inf`, `nan`, `-0.0`, and a decimal with `.0`.

Bool `.description` is not given a spelling either.

The witness uses `true` and `false`.

Panic bytes are split across two sections.

§9.8 puts a §11.4 diagnostic on stderr and exits 70.

§11.4 describes JSON lines on stdout for tools.

This record chooses one JSON object on stderr.

That choice is not yet spec text.

## Open questions

Cranelift stays deferred until a later record, after this gate has passed on LLVM.

Confirm that deferral, or ask for a follow-up that stages it on this same IR.

Which of the candidate buggies should be filed before codegen starts?

The adapter signature is the one codegen will otherwise freeze.

WIT packaging of `jb_paint` and `jb_event` waits until the browser proof has run.

Say if that file should land first.

A hand-written `.d.ts` for those two functions would type a React or TypeScript caller.

Say if that file belongs in Phase 2, or after the browser proof.
