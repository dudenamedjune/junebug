# literal_pat

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule literal_pat.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3(( ))
  n4["-"]
  n5[/INT/]
  n6[/TEXT/]
  n7["true"]
  n8["false"]
  n9(( ))
  n1 --> n4
  n4 --> n3
  n1 --> n3
  n3 --> n5
  n5 --> n2
  n1 --> n6
  n6 --> n2
  n1 --> n7
  n7 --> n2
  n1 --> n8
  n8 --> n2
  n2 --> n9

```

![literal_pat](literal_pat.svg)

```ebnf
literal_pat    = [ "-" ] INT | TEXT | "true" | "false" ;
```

