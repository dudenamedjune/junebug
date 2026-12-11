# field_arg

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule field_arg.

```mermaid
flowchart LR
  n1(( ))
  n2[/LNAME/]
  n3[":"]
  n4[/expr/]
  n5(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5

```

![field_arg](field_arg.svg)

```ebnf
field_arg      = LNAME ":" expr ;
```

