# text

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `text`.

This is a syntax tree node kind.

This node is in the expressions group.

The fields from SPEC §6 are quoted below.

> {parts: [string or expr]}

## Grammar

The grammar rule is text.

```ebnf
text           = TEXT | TEXT_HEAD expr { TEXT_MID expr } TEXT_TAIL ;
```

## Meaning

The type rule is in SPEC §8.1.

The evaluation rule is in SPEC §4.4.

> `INT` is decimal digits. a negative literal is unary minus applied to it. no leading `+`, no `_` separators and no hex in v0.1 (§17 q11). `FLOAT` needs digits on both sides of the point (`0.5`, not `.5`). there is no exponent form in v0.1. text is `"…"` with escapes `\n \t \\ \" \{ \}`. any other escape is JB0001. interpolation is `{expr}` inside text. the lexer splits it into `TEXT_HEAD`, `TEXT_MID` and `TEXT_TAIL` …

## Lowering

The syntax tree node is text.

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

No routed code is attached to this spelling.

## Foreign spellings

No row in SPEC §7.4 names this spelling.

## Example

The doc runner executes this subset and prints the text below.

```junebug run
to main
  print("hello, world")
```

```output
hello, world
```
