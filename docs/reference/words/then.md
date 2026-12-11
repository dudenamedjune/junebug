# then

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `then`.

This word is one keyword.

The concept map files this word under values.

## Grammar

The grammar rule is inline_if.

```ebnf
inline_if      = "if" expr "then" expr "else" expr ;
```

## Meaning

The type rule is in SPEC §9.4.

## Lowering

The syntax tree node is if.

- [if](../nodes/if.md)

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
to main gives Int
  if true then 1 else 0
```

```output
to main gives Int
  if true
    1
  else
    0
```
