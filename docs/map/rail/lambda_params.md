# lambda_params

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule lambda_params.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/LNAME/]
  n4["LPAREN"]
  n5[/LNAME/]
  n6(( ))
  n7[","]
  n8[/LNAME/]
  n9["RPAREN"]
  n10(( ))
  n1 --> n3
  n3 --> n2
  n1 --> n4
  n4 --> n5
  n5 --> n6
  n6 --> n7
  n7 --> n8
  n8 -->|again| n6
  n8 --> n9
  n9 --> n2
  n2 --> n10

```

![lambda_params](lambda_params.svg)

```ebnf
lambda_params  = LNAME | "(" LNAME { "," LNAME } ")" ;
```

