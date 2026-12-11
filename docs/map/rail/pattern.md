# pattern

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule pattern.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3["_"]
  n4["nothing"]
  n5[/literal_pat/]
  n6[/LNAME/]
  n7(( ))
  n8["LPAREN"]
  n9[/binder/]
  n10(( ))
  n11[","]
  n12[/binder/]
  n13["RPAREN"]
  n14(( ))
  n1 --> n3
  n3 --> n2
  n1 --> n4
  n4 --> n2
  n1 --> n5
  n5 --> n2
  n1 --> n6
  n6 --> n8
  n8 --> n9
  n9 --> n10
  n10 --> n11
  n11 --> n12
  n12 -->|again| n10
  n12 --> n13
  n13 --> n7
  n6 --> n7
  n7 --> n2
  n2 --> n14

```

![pattern](pattern.svg)

```ebnf
pattern        = "_" | "nothing" | literal_pat | LNAME [ "(" binder { "," binder } ")" ] ;
```

