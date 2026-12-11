# Read a diagnostic

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../SPEC.md)

code is the stable name.

message is one sentence.

fix is an edit when the tool can make one.

severity tells you whether the build fails.

This frontend prints the code and the message.

SPEC §11.4 also names file, line, and severity.

> **few retries.** mistakes that would be silent wrong output elsewhere are build errors here: no reassignment, exhaustive `match`, no dropped results, pure lambdas (§9). a tool reports every finding it can in one run, not just the first.

The checker reports this code and this message.

```junebug diag JB0002 parse
to f(a: Int) gives Bool
  a == 1
```

```output
JB0002
`==` is another language's spelling
```
- [JB0002](../reference/errors/JB0002.md)

