# param

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule param.

```mermaid
flowchart LR
  n1(( ))
  n2[/LNAME/]
  n3[":"]
  n4[/type/]
  n5(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5

```

![param](param.svg)

```ebnf
param          = LNAME ":" type ;
```

