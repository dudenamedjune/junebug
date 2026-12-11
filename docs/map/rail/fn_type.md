# fn_type

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule fn_type.

```mermaid
flowchart LR
  n1(( ))
  n2["LPAREN"]
  n3(( ))
  n4[/type/]
  n5(( ))
  n6[","]
  n7[/type/]
  n8["RPAREN"]
  n9["gives"]
  n10[/type/]
  n11(( ))
  n1 --> n2
  n2 --> n4
  n4 --> n5
  n5 --> n6
  n6 --> n7
  n7 -->|again| n5
  n7 --> n3
  n2 --> n3
  n3 --> n8
  n8 --> n9
  n9 --> n10
  n10 --> n11

```

![fn_type](fn_type.svg)

```ebnf
fn_type        = "(" [ type { "," type } ] ")" "gives" type ;
```

