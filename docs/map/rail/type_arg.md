# type_arg

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule type_arg.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/type_name/]
  n4["LPAREN"]
  n5[/type/]
  n6["RPAREN"]
  n7(( ))
  n1 --> n3
  n3 --> n2
  n1 --> n4
  n4 --> n5
  n5 --> n6
  n6 --> n2
  n2 --> n7

```

![type_arg](type_arg.svg)

```ebnf
type_arg       = type_name | "(" type ")" ;
```

