# binder

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule binder.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/LNAME/]
  n4["_"]
  n5(( ))
  n1 --> n3
  n3 --> n2
  n1 --> n4
  n4 --> n2
  n2 --> n5

```

![binder](binder.svg)

```ebnf
binder         = LNAME | "_" ;
```

