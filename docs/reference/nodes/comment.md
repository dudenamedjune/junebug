# comment

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `comment`.

This is a syntax tree node kind.

This node is in the declarations group.

The fields from SPEC §6 are quoted below.

> `text` (including the comment marker's text, without the marker)

## Grammar

The grammar rule is trivia.

```ebnf
trivia         = COMMENT NEWLINE | BLANK ;
```

## Meaning

The type rule is in SPEC §4.5.

## Lowering

The syntax tree node is comment.

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

No routed code is attached to this spelling.

## Foreign spellings

No row in SPEC §7.4 names this spelling.

## Example

The formatter prints this text.

```junebug fmt
-- hello
to main
  1
```

```output
-- hello
to main
  1
```
