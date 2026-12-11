# module_path

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule module_path.

```mermaid
flowchart LR
  n1(( ))
  n2[/LNAME/]
  n3(( ))
  n4["."]
  n5[/LNAME/]
  n6(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5
  n5 -->|again| n3
  n5 --> n6

```

![module_path](module_path.svg)

```ebnf
module_path    = LNAME { "." LNAME } ;
```

