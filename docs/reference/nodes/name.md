# name

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `name`.

This is a syntax tree node kind.

This node is in the expressions group.

The fields from SPEC §6 are quoted below.

> {v}

## Grammar

The grammar rule is primary.

```ebnf
primary        = INT | FLOAT | text | "true" | "false" | "nothing" | "self"
               | LNAME | UNAME | list_lit | "(" expr ")" ;
```

## Meaning

The type rule is in SPEC §4.2.

The evaluation rule is in SPEC §9.2.

> 5. **deterministic and plain.** no exceptions, no hidden control flow, no reflection, no implicit conversions, no global mutable state. calls in pure positions are pure, so any call can be cached or replayed (§9.7, §10.6). 6. **typed boundaries.** every function signature is fully typed. inference happens only inside bodies (§8.8). 7. **one release path.** native code through llvm, and wasm, are what a release build …

## Lowering

The syntax tree node is name.

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB2005](../errors/JB2005.md) | unknown name | Declare the name, or fix the spelling. |
| [JB2012](../errors/JB2012.md) | a name bound again in the same function (shadowing or same-block rebinding), with a rename fix. prototype: built | Rename the later binding. A name is bound once. |
| [JB0003](../errors/JB0003.md) | reserved word used as a name | Rename the binding. A keyword is not a name. |

## Foreign spellings

No row in SPEC §7.4 names this spelling.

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
