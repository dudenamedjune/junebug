# try

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `try`.

This is a syntax tree node kind.

This node is in the expressions group.

The fields from SPEC §6 are quoted below.

> {x}

## Grammar

The grammar rule is unary_expr.

```ebnf
unary_expr     = "-" unary_expr | "try" unary_expr | postfix_expr ;
```

## Meaning

The type rule is in SPEC §9.4.

## Lowering

The syntax tree node is try.

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB2018](../errors/JB2018.md) | `try` of a value that is not an `or`-type | Pass an or type to try. |
| [JB2007](../errors/JB2007.md) | `try` whose enclosing `gives` is not the matching `or`-type | Give the function the same or type as the try. |

## Foreign spellings

No row in SPEC §7.4 names this spelling.

## Example

The checker reports this code and this message.

```junebug diag JB2018 types
to f(n: Int) gives Int
  try n
```

```output
JB2018
`try` needs an or-type. JB2007 is the enclosing `gives`, not this operand
```
