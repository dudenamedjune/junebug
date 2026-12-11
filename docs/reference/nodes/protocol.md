# protocol

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `protocol`.

This is a syntax tree node kind.

This node is in the declarations group.

The fields from SPEC §6 are quoted below.

> `name`, `conforms?`, `members: [line]`, `note?`, `export?`

## Grammar

The grammar rule is protocol_decl.

```ebnf
protocol_decl  = "protocol" UNAME [ conformance ] end_line
                 INDENT req_line { req_line } DEDENT ;
```

## Meaning

The type rule is in SPEC §8.4.

> studied for 0.1.0 and dropped with projectional editing and views in 0.1.1, nothing borrowed: JetBrains MPS (Voelter et al., SLE 2014, doi:10.1007/978-3-319-11245-9_3), Racket `#lang` (Flatt, CACM 55(1), 2012, doi:10.1145/2063176.2063195) and Unison (unison-lang.org). their shared bet is that the program is a tree and text is one view of it. junebug's bet is the opposite: the text is the program, because text is what …

## Lowering

The syntax tree node is protocol.

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB2010](../errors/JB2010.md) | missing protocol requirement | Add each missing protocol requirement. |

## Foreign spellings

No row in SPEC §7.4 names this spelling.

## Example

The formatter prints this text.

```junebug fmt
protocol Shape
  area: Float
```

```output
protocol Shape
  area: Float
```
