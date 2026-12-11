# export

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `export`.

This word is one keyword.

The concept map files this word under modules.

## Grammar

The grammar rule is item.

```ebnf
item           = [ "export" ] decl | use_decl | test_decl ;
```

## Meaning

The type rule is in SPEC §12.2.

## Lowering

export is a field on a declaration node.

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB4004](../errors/JB4004.md) | name not exported | Export the name, or use it in its own module. |

## Foreign spellings

No row in SPEC §7.4 names this spelling.

## Example

The formatter prints this text.

```junebug fmt
export let total be 1
```

```output
export let total be 1
```
