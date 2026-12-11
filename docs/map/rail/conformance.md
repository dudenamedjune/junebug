# conformance

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule conformance.

```mermaid
flowchart LR
  n1(( ))
  n2[":"]
  n3[/UNAME/]
  n4(( ))
  n5[","]
  n6[/UNAME/]
  n7(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5
  n5 --> n6
  n6 -->|again| n4
  n6 --> n7

```

![conformance](conformance.svg)

```ebnf
conformance    = ":" UNAME { "," UNAME } ;
```

