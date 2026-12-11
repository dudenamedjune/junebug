# fn_head

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule fn_head.

```mermaid
flowchart LR
  n1(( ))
  n2["to"]
  n3[/LNAME/]
  n4(( ))
  n5["LPAREN"]
  n6(( ))
  n7[/params/]
  n8["RPAREN"]
  n9(( ))
  n10["gives"]
  n11[/type/]
  n12(( ))
  n13[/where_clause/]
  n14(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n5
  n5 --> n7
  n7 --> n6
  n5 --> n6
  n6 --> n8
  n8 --> n4
  n3 --> n4
  n4 --> n10
  n10 --> n11
  n11 --> n9
  n4 --> n9
  n9 --> n13
  n13 --> n12
  n9 --> n12
  n12 --> n14

```

![fn_head](fn_head.svg)

```ebnf
fn_head        = "to" LNAME [ "(" [ params ] ")" ] [ "gives" type ] [ where_clause ] ;
```

