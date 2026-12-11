# punct

spec: 0.2.0

sources: grammar/lexical.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule punct.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3["LPAREN"]
  n4["RPAREN"]
  n5["LBRACK"]
  n6["RBRACK"]
  n7[","]
  n8["."]
  n9[":"]
  n10["=>"]
  n11["+"]
  n12["-"]
  n13["*"]
  n14["/"]
  n15["<"]
  n16["<="]
  n17[">"]
  n18[">="]
  n19["_"]
  n20(( ))
  n1 --> n3
  n3 --> n2
  n1 --> n4
  n4 --> n2
  n1 --> n5
  n5 --> n2
  n1 --> n6
  n6 --> n2
  n1 --> n7
  n7 --> n2
  n1 --> n8
  n8 --> n2
  n1 --> n9
  n9 --> n2
  n1 --> n10
  n10 --> n2
  n1 --> n11
  n11 --> n2
  n1 --> n12
  n12 --> n2
  n1 --> n13
  n13 --> n2
  n1 --> n14
  n14 --> n2
  n1 --> n15
  n15 --> n2
  n1 --> n16
  n16 --> n2
  n1 --> n17
  n17 --> n2
  n1 --> n18
  n18 --> n2
  n1 --> n19
  n19 --> n2
  n2 --> n20

```

![punct](punct.svg)

```ebnf
punct          = "(" | ")" | "[" | "]" | "," | "." | ":" | "=>" | "+" | "-" | "*"
               | "/" | "<" | "<=" | ">" | ">=" | "_" ;
```

