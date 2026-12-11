# Handle a failure

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../SPEC.md)

Give the function an or type.

Use fail to return the failure.

Use or else to supply a value when the left side fails.

Use try to unwrap a success and return the failure.

This frontend does not run fail.

The formatter prints the program.

## A failure return

The formatter prints this text.

```junebug fmt
to main gives Int or Text
  fail "no"
```

```output
to main gives Int or Text
  fail "no"
```
## A default

The formatter prints this text.

```junebug fmt
to f(m: Int or nothing) gives Int
  m or else 0
```

```output
to f(m: Int or nothing) gives Int
  m or else 0
```
## A mismatched or else

The checker reports this code and this message.

```junebug diag JB2019 types
to f(n: Int) gives Int
  n or else 0
```

```output
JB2019
`or else` needs an or-type on the left. a plain value is neither nothing nor a failure
```
- [JB2019](../reference/errors/JB2019.md)

