# postfix

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule postfix.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3["."]
  n4(( ))
  n5[/LNAME/]
  n6[/UNAME/]
  n7["LPAREN"]
  n8(( ))
  n9[/args/]
  n10["RPAREN"]
  n11["LBRACK"]
  n12[/expr/]
  n13["RBRACK"]
  n14["with"]
  n15["LPAREN"]
  n16[/field_args/]
  n17["RPAREN"]
  n18(( ))
  n1 --> n3
  n3 --> n5
  n5 --> n4
  n3 --> n6
  n6 --> n4
  n4 --> n2
  n1 --> n7
  n7 --> n9
  n9 --> n8
  n7 --> n8
  n8 --> n10
  n10 --> n2
  n1 --> n11
  n11 --> n12
  n12 --> n13
  n13 --> n2
  n1 --> n14
  n14 --> n15
  n15 --> n16
  n16 --> n17
  n17 --> n2
  n2 --> n18

```

![postfix](postfix.svg)

```ebnf
postfix        = "." ( LNAME | UNAME ) | "(" [ args ] ")" | "[" expr "]" | "with" "(" field_args ")" ;
```

