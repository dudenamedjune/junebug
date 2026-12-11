# token

spec: 0.2.0

sources: grammar/lexical.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule token.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/LNAME/]
  n4[/UNAME/]
  n5[/INT/]
  n6[/FLOAT/]
  n7[/TEXT/]
  n8[/TEXT_HEAD/]
  n9[/TEXT_MID/]
  n10[/TEXT_TAIL/]
  n11[/COMMENT/]
  n12[/NEWLINE/]
  n13[/INDENT/]
  n14[/DEDENT/]
  n15[/BLANK/]
  n16[/keyword/]
  n17[/phrase/]
  n18[/punct/]
  n19(( ))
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
  n2 --> n19

```

![token](token.svg)

```ebnf
token          = LNAME | UNAME | INT | FLOAT | TEXT | TEXT_HEAD | TEXT_MID | TEXT_TAIL
               | COMMENT | NEWLINE | INDENT | DEDENT | BLANK | keyword | phrase | punct ;
```

