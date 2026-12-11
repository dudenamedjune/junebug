# let

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `let`.

This is a syntax tree node kind.

This node is in the declarations group.

The fields from SPEC §6 are quoted below.

> `name`, `type?: type`, `value: expr`, `note?`, `export?: true`

## Grammar

The grammar rule is let_decl.

```ebnf
let_decl       = "let" LNAME [ ":" type ] "be" expr end_line ;
```

## Meaning

The type rule is in SPEC §8.8.

> 7. **one release path.** native code through llvm, and wasm, are what a release build targets. a view adapter paints a screen. it does not change the language (§2.6).

The evaluation rule is in SPEC §9.2.

> 5. **deterministic and plain.** no exceptions, no hidden control flow, no reflection, no implicit conversions, no global mutable state. calls in pure positions are pure, so any call can be cached or replayed (§9.7, §10.6). 6. **typed boundaries.** every function signature is fully typed. inference happens only inside bodies (§8.8). 7. **one release path.** native code through llvm, and wasm, are what a release build …

## Lowering

The syntax tree node is let.

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB1003](../errors/JB1003.md) | `var` | Write let. There is no var. |
| [JB1005](../errors/JB1005.md) | another language's keyword (the hint says what to write) | Write the junebug word named in the message. |
| [JB2012](../errors/JB2012.md) | a name bound again in the same function (shadowing or same-block rebinding), with a rename fix. prototype: built | Rename the later binding. A name is bound once. |
| [JB2011](../errors/JB2011.md) | effect in a pure position (lambda, derived `let`, top-level `let`, property requirement, `expect` argument, a function that gives `Node` or `Node of A`) | Move the effect into a named function statement. |

## Foreign spellings

| written | code | answer |
| --- | --- | --- |
| var | [JB1003](../errors/JB1003.md) | every binding is `let` |
| const | [JB1005](../errors/JB1005.md) | the junebug construct, named in the hint |

## Example

The doc runner executes this subset and prints the text below.

```junebug run
to main
  let total be 2 + 3
  print("{total}")
```

```output
5
```
SPEC §6 shows this tree.

```json
{"k": "let", "name": "total", "value": {"k": "bin", "op": "mul", "l": {"k": "name", "v": "price"}, "r": {"k": "int", "v": 2}}}
```

