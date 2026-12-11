# arm

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `arm`.

This is a syntax tree node kind.

This node is in the statements group.

The fields from SPEC §6 are quoted below.

> `pattern`, `guard?: expr`, `value: expr` or `block: [line]`, `note?`

## Grammar

The grammar rule is arm.

```ebnf
arm            = pattern [ "if" expr ] "=>" arm_body ;
```

## Meaning

The type rule is in SPEC §9.5.

## Lowering

The syntax tree node is arm.

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB2001](../errors/JB2001.md) | non-exhaustive match | Add an arm for each missing case. |
| [JB2002](../errors/JB2002.md) | unreachable arm | Delete the arm that can never match. |

## Foreign spellings

No row in SPEC §7.4 names this spelling.

## Example

The formatter prints this text.

```junebug fmt
to main
  match 1
    1 => 1
    _ => 0
```

```output
to main
  match 1
    1 => 1
    _ => 0
```
