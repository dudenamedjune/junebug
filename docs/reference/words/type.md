# type

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `type`.

This word is one keyword.

The concept map files this word under types.

## Grammar

The grammar rule is struct_decl.

```ebnf
struct_decl    = "type" UNAME [ type_vars ] [ conformance ] "has" end_line
                 INDENT member_line { member_line } DEDENT ;
```

## Meaning

The type rule is in SPEC §8.2.

The evaluation rule is in SPEC §8.10.

> studied for 0.1.0 and dropped with projectional editing and views in 0.1.1, nothing borrowed: JetBrains MPS (Voelter et al., SLE 2014, doi:10.1007/978-3-319-11245-9_3), Racket `#lang` (Flatt, CACM 55(1), 2012, doi:10.1145/2063176.2063195) and Unison (unison-lang.org). their shared bet is that the program is a tree and text is one view of it. junebug's bet is the opposite: the text is the program, because text is what …

## Lowering

The syntax tree node is struct, enum, or protocol.

- [struct](../nodes/struct.md)

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB1005](../errors/JB1005.md) | another language's keyword (the hint says what to write) | Write the junebug word named in the message. |
| [JB2010](../errors/JB2010.md) | missing protocol requirement | Add each missing protocol requirement. |

## Foreign spellings

| written | code | answer |
| --- | --- | --- |
| struct, class, enum | [JB1005](../errors/JB1005.md) | the junebug construct, named in the hint |

## Example

The formatter prints this text.

```junebug fmt
type Point has
  x: Int
```

```output
type Point has
  x: Int
```
