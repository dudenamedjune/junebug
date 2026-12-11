# bin

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `bin`.

This is a syntax tree node kind.

This node is in the expressions group.

The fields from SPEC §6 are quoted below.

> {op, l, r}

## Grammar

The grammar rule is add_expr.

```ebnf
add_expr       = mul_expr { add_op mul_expr } ;
```

## Meaning

The type rule is in SPEC §8.1.

The evaluation rule is in SPEC §9.3.

Adding two Int values gives their sum.

Subtracting two Int values gives their difference.

mod takes the sign of the dividend, so -5 mod 2 is -1.

Float division by zero gives inf.

The printer writes inf.

Negative zero is not less than zero.

The test -0.0 <= 0.0 is true.

and is true only when both operands are true.

and is false when either operand is false.

or is true when one operand is true.

not true is false.

is not is false when the two values are equal.

Enum case order is documented on the is one of page.

## Lowering

The syntax tree node is bin.

The bin node also covers or_expr, and_expr, cmp_op, mul_op, and orelse_expr.

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB2016](../errors/JB2016.md) | `and`, `or` or `not` given a non-`Bool` | Pass Bool to and, or, and not. |
| [JB2003](../errors/JB2003.md) | type mismatch, including `is` of two types, a non-`Comparable` ordered compare, and a function used as a `Map` or `Set` key | Use one type. is does not convert. |
| [JB5001](../errors/JB5001.md) | overflow | Stay inside the Int range. |
| [JB5003](../errors/JB5003.md) | division by zero | Do not divide or take mod by zero. |
| [JB2019](../errors/JB2019.md) | `or else` whose left operand is not an `or`-type | Pass an or type to the left of or else. |
| [JB2020](../errors/JB2020.md) | `or else` operands with no result type | Make the right side match the left or type. |

## Foreign spellings

No row in SPEC §7.4 names this spelling.

## Example

The operator checker evaluates this function and gives the value below.

```junebug eval
to probe()
  2 + 3
```

```output
5
```
### sub

The operator checker evaluates this function and gives the value below.

```junebug eval
to probe()
  8 - 3
```

```output
5
```
### mul

The operator checker evaluates this function and gives the value below.

```junebug eval
to probe()
  4 * 3
```

```output
12
```
### div

The operator checker evaluates this function and gives the value below.

```junebug eval
to probe()
  5 / 2
```

```output
2
```
### mod

The operator checker evaluates this function and gives the value below.

```junebug eval
to probe()
  5 mod -2
```

```output
1
```
### and

The operator checker evaluates this function and gives the value below.

```junebug eval
to probe()
  true and false
```

```output
false
```
### or

The operator checker evaluates this function and gives the value below.

```junebug eval
to probe()
  false or true
```

```output
true
```
### is

The operator checker evaluates this function and gives the value below.

```junebug eval
to probe()
  1 is 1
```

```output
true
```
### is not

The operator checker evaluates this function and gives the value below.

```junebug eval
to probe()
  1 is not 2
```

```output
true
```
### lt

The operator checker evaluates this function and gives the value below.

```junebug eval
to probe()
  1 < 2
```

```output
true
```
### float div

The operator checker evaluates this function and gives the value below.

```junebug eval
to probe()
  1.0 / 0.0
```

```output
inf
```
### neg zero

The operator checker evaluates this function and gives the value below.

```junebug eval
to probe()
  -0.0 < 0.0
```

```output
false
```
- [is one of](../words/is-one-of.md)

