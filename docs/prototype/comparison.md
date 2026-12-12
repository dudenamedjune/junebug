# Generator and site format

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../SPEC.md)

Two small prototypes sit next to the full set.

## Parser tree

The parser tree prototype reads one program.

It lists the node kinds in that tree.

A program that skips a word leaves that word out.

It does not read the error table.

It drifts when the parser lags the spec.

## EBNF text

The EBNF prototype reads the keyword rule.

It lists those keywords.

It does not list node kinds such as bin.

It does not list JB codes.

## Combined index

The shipped pages read a real EBNF parse.

They also read the spec tables for nodes, codes, and foreign spellings.

Each example is checked by the parser.

That is the low drift choice.

An EBNF only page misses nodes and codes.

A parser only page misses spec only codes.

## Site format

The shipped pages are markdown files in docs/.

The mdbook prototype copies three pages.

It also adds a summary file.

A second tool can fail to build.

The summary file can drift from the page list.

Plain markdown has no second tool.

## Counts

The keyword rule lists 31 keywords.

The hello tree lists 8 node kinds.

The shipped set lists 35 words, 45 nodes, and 46 codes.

The EBNF parse is one read of the grammar files.

The parser prototype is one parse of one file.

The shipped generator does both, plus the spec tables.

Plain markdown needs no extra tool.

mdbook needs a second tool.

The measured times are in docs/prototype/last-run.txt.

## Recommendation

Generate from the EBNF parse plus the spec tables.

Keep the parser as the witness for examples.

Ship plain markdown in docs/.

Do not publish a site from this branch.

- [EBNF prototype](../../site-prototype/from-ebnf/keywords.md)
- [Parser prototype](../../site-prototype/from-parser/hello-tree.md)
- [Markdown prototype](../../site-prototype/markdown/let.md)
- [mdbook prototype](../../site-prototype/mdbook/src/let.md)

