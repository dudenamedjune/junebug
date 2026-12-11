# Pipeline

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../SPEC.md)

The table names the file that owns each stage today.

A spec only stage has no crate.

The lexer in this repo is tools/checker/src/lex.rs.

tools/lexer.py is an earlier lexer.

The parser in this repo is tools/checker/src/parse.rs.

tools/parser.py is an earlier parser.

The checker covers profiles, shadowing, purity, and operator types.

The rest of the type checker is spec only.

No file defines an IR.

No file lowers a program to LLVM.

No file lowers a program to Wasm.

SPEC §2.6 names that release path.

An adapter paints a screen.

It is not a pipeline stage.

Read SPEC §14.8 for the boundary.

Spikes under spikes/ are measurements.

They are not the compiler.

| stage | owner | status |
| --- | --- | --- |
| source text | the .jb file | present |
| lexer | tools/checker/src/lex.rs | present |
| parser | tools/checker/src/parse.rs | present |
| syntax tree | tools/checker/src/node.rs | present |
| checker | tools/checker/src/check.rs and tools/checker/src/total/ | partial |
| IR | no file | spec only |
| targets | no file | spec only |

```mermaid
flowchart LR
  source[source text] --> lexer --> parser --> tree[syntax tree] --> checker --> ir[IR] --> targets
```

![pipeline](pipeline.svg)

- [tools/checker/src/lex.rs](../../tools/checker/src/lex.rs)
- [tools/checker/src/parse.rs](../../tools/checker/src/parse.rs)
- [tools/checker/src/node.rs](../../tools/checker/src/node.rs)
- [tools/checker/src/check.rs](../../tools/checker/src/check.rs)

