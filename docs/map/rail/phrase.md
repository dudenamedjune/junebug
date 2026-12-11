# phrase

spec: 0.2.0

sources: grammar/lexical.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule phrase.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3["is one of"]
  n4["is not"]
  n5["for each"]
  n6["or else"]
  n7(( ))
  n1 --> n3
  n3 --> n2
  n1 --> n4
  n4 --> n2
  n1 --> n5
  n5 --> n2
  n1 --> n6
  n6 --> n2
  n2 --> n7

```

![phrase](phrase.svg)

```ebnf
phrase         = "is one of" | "is not" | "for each" | "or else" ;
```

