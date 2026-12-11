# guard

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `guard`.

This is a syntax tree node kind.

This node is in the statements group.

The fields from SPEC §6 are quoted below.

> `cond`, `else: expr`, `note?`

## Grammar

The grammar rule is guard_stmt.

```ebnf
guard_stmt     = "guard" expr "else" expr end_line ;
```

## Meaning

The type rule is in SPEC §9.4.

## Lowering

The syntax tree node is guard.

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB1004](../errors/JB1004.md) | `return` | End the function with the value. There is no return. |

## Foreign spellings

| written | code | answer |
| --- | --- | --- |
| return | [JB1004](../errors/JB1004.md) | the last line is the value. exit early with `guard` |

## Example

The formatter prints this text.

```junebug fmt
to main gives Int
  guard true else 0
  1
```

```output
to main gives Int
  guard true else 0
  1
```
