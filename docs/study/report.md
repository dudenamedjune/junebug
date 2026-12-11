# Docs-only cold read

spec: 0.2.0

sources: READABILITY-STUDY.md, docs/reference/nodes/bin.md, docs/reference/words/mod.md, docs/reference/words/is-one-of.md

This is a docs-only adaptation of the scoring rule in READABILITY-STUDY.md.

It is not the human study.

That human study has not been run.

One reader predicted the output of 10 programs.

The reader was given the ten programs and a reading list.

The reading list was reference pages under docs/.

The reader was not given the outputs.

The reader opened only files under docs/reference.

The reader did not open the spec, the grammar, or the examples.

A correct answer is an exact match after trimming trailing whitespace.

The score is 10 of 10.

Each prediction matched the checker.

The fences below are the checker outputs.

The doctest runs them again.

| item | reader | checker |
| --- | --- | --- |
| 1 | 42 | 42 |
| 2 | -1 | -1 |
| 3 | false | false |
| 4 | true | true |
| 5 | false | false |
| 6 | inf | inf |
| 7 | true | true |
| 8 | false | false |
| 9 | false | false |
| 10 | 5 | 5 |

```junebug eval
to probe()
  2 + 40
```

```output
42
```

```junebug eval
to probe()
  -5 mod 2
```

```output
-1
```

```junebug eval
to probe()
  not true
```

```output
false
```

```junebug eval
to probe()
  true or false
```

```output
true
```

```junebug eval
to probe()
  1 is not 1
```

```output
false
```

```junebug eval
to probe()
  2.0 / 0.0
```

```output
inf
```

```junebug eval
to probe()
  -0.0 <= 0.0
```

```output
true
```

```junebug eval
to probe()
  false and true
```

```output
false
```

```junebug eval
type Ink is one of
  red
  green
  blue

to probe()
  Ink.blue < Ink.red
```

```output
false
```

```junebug eval
to probe()
  9 - 4
```

```output
5
```

- [scoring rule](../../READABILITY-STUDY.md)
- [bin](../reference/nodes/bin.md)
- [mod](../reference/words/mod.md)
- [is one of](../reference/words/is-one-of.md)
