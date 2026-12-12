# Junebug docs

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../SPEC.md)

These pages are generated.

Do not edit them by hand.

Edit the generator and run the command.

This set has 257 markdown pages.

This set has 106 svg diagrams.

Word pages: 35.

Node pages: 45.

Error pages: 46.

GitHub Actions is not the gate for these docs.

Run the three commands on a local machine.

This branch does not publish a site.

Regenerate the docs with this command.

```sh
cargo run --manifest-path tools/Cargo.toml -p jb-docs -- generate
cargo run --manifest-path tools/Cargo.toml -p jb-docs -- check
cargo run --manifest-path tools/Cargo.toml -p jb-conformance -- doctest
```

- [Words](reference/words.md)
- [Nodes](reference/nodes.md)
- [Errors](reference/errors.md)
- [Tutorial](tutorial/hello-to-store.md)
- [Handle a failure](how-to/handle-a-failure.md)
- [Add a view](how-to/add-a-view.md)
- [Write a test](how-to/write-a-test.md)
- [Read a diagnostic](how-to/read-a-diagnostic.md)
- [Why words](explanation/why-words-not-symbols.md)
- [Why no reassignment](explanation/why-no-reassignment.md)
- [Why no null](explanation/why-no-null.md)
- [Pipeline](map/pipeline.md)
- [Concepts](map/concepts.md)
- [Grammar](map/grammar.md)
- [Gaps](gaps.md)
- [Limits](limits.md)
- [Prototype comparison](prototype/comparison.md)

