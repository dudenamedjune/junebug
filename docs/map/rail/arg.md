# arg

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule arg.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/LNAME/]
  n4[":"]
  n5(( ))
  n6[/expr/]
  n7[/lambda/]
  n8(( ))
  n1 --> n3
  n3 --> n4
  n4 --> n2
  n1 --> n2
  n2 --> n6
  n6 --> n5
  n2 --> n7
  n7 --> n5
  n5 --> n8

```

![arg](arg.svg)

```ebnf
arg            = [ LNAME ":" ] ( expr | lambda ) ;
```

