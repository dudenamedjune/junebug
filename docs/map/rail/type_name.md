# type_name

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule type_name.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/LNAME/]
  n4["."]
  n5[/UNAME/]
  n6(( ))
  n1 --> n3
  n3 --> n4
  n4 --> n2
  n1 --> n2
  n2 --> n5
  n5 --> n6

```

![type_name](type_name.svg)

```ebnf
type_name      = [ LNAME "." ] UNAME ;
```

