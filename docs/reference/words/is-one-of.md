# is one of

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `is one of`.

This phrase is one token.

The concept map files this word under types.

## Grammar

The grammar rule is enum_decl.

```ebnf
enum_decl      = "type" UNAME [ type_vars ] [ conformance ] "is one of" end_line
                 INDENT case_line { case_line } DEDENT ;
```

## Meaning

The type rule is in SPEC §8.3.

The evaluation rule is in SPEC §9.5.

The first declared case is the lowest.

A case declared later is greater.

## Lowering

The syntax tree node is enum.

- [enum](../nodes/enum.md)

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB0002](../errors/JB0002.md) | another language's operator (the hint names the junebug word, and a span edit applies it) | Write the junebug word for that operator. |

## Foreign spellings

| written | code | answer |
| --- | --- | --- |
| =, ? | [JB0002](../errors/JB0002.md) | `be` in `let x be …` or `is one of` in a type. `if … then … else …` |

## Example

The formatter prints this text.

```junebug fmt
type Color is one of
  red
  green
```

```output
type Color is one of
  red
  green
```
### enum order

The operator checker evaluates this function and gives the value below.

```junebug eval
type Color is one of
  red
  green
  blue

to probe()
  Color.red < Color.green
```

```output
true
```
