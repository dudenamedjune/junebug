# Write a test

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../SPEC.md)

A test is a block named with test.

expect compares two values with is.

This frontend does not run jb test.

SPEC §9.9 names the output line.

The line starts with test, then the module and the name.

The formatter prints the test.

The formatter prints this text.

```junebug fmt
to add(left: Int, right: Int) gives Int
  left + right

test "adds"
  expect(add(2, 3), 5)
```

```output
to add(left: Int, right: Int) gives Int
  left + right

test "adds"
  expect(add(2, 3), 5)
```
