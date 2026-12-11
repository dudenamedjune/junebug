# match

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `match`.

This is a syntax tree node kind.

This node is in the statements group.

The fields from SPEC §6 are quoted below.

> `subject`, `note?`, `arms: [line]`

## Grammar

The grammar rule is match_stmt.

```ebnf
match_stmt     = "match" expr end_line INDENT arm_line { arm_line } DEDENT ;
```

## Meaning

The type rule is in SPEC §9.5.

## Lowering

The syntax tree node is match.

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB1005](../errors/JB1005.md) | another language's keyword (the hint says what to write) | Write the junebug word named in the message. |
| [JB2001](../errors/JB2001.md) | non-exhaustive match | Add an arm for each missing case. |
| [JB2002](../errors/JB2002.md) | unreachable arm | Delete the arm that can never match. |

## Foreign spellings

| written | code | answer |
| --- | --- | --- |
| switch | [JB1005](../errors/JB1005.md) | the junebug construct, named in the hint |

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
