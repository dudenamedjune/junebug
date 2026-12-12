# ce_atom

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule ce_atom.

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
  n11[","]
  n12["and"]
  n13["as"]
  n14["be"]
  n15["else"]
  n16["export"]
  n17["fail"]
  n18["false"]
  n19["gives"]
  n20["has"]
  n21["if"]
  n22["in"]
  n23["is"]
  n24["let"]
  n25["match"]
  n26["mod"]
  n27["not"]
  n28["nothing"]
  n29["of"]
  n30["or"]
  n31["protocol"]
  n32["self"]
  n33["test"]
  n34["then"]
  n35["to"]
  n36["true"]
  n37["try"]
  n38["type"]
  n39["use"]
  n40["where"]
  n41["with"]
  n42["guard"]
  n43["is one of"]
  n44["is not"]
  n45["for each"]
  n46["or else"]
  n47(( ))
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
  n1 --> n20
  n20 --> n2
  n1 --> n21
  n21 --> n2
  n1 --> n22
  n22 --> n2
  n1 --> n23
  n23 --> n2
  n1 --> n24
  n24 --> n2
  n1 --> n25
  n25 --> n2
  n1 --> n26
  n26 --> n2
  n1 --> n27
  n27 --> n2
  n1 --> n28
  n28 --> n2
  n1 --> n29
  n29 --> n2
  n1 --> n30
  n30 --> n2
  n1 --> n31
  n31 --> n2
  n1 --> n32
  n32 --> n2
  n1 --> n33
  n33 --> n2
  n1 --> n34
  n34 --> n2
  n1 --> n35
  n35 --> n2
  n1 --> n36
  n36 --> n2
  n1 --> n37
  n37 --> n2
  n1 --> n38
  n38 --> n2
  n1 --> n39
  n39 --> n2
  n1 --> n40
  n40 --> n2
  n1 --> n41
  n41 --> n2
  n1 --> n42
  n42 --> n2
  n1 --> n43
  n43 --> n2
  n1 --> n44
  n44 --> n2
  n1 --> n45
  n45 --> n2
  n1 --> n46
  n46 --> n2
  n2 --> n47

```

![ce_atom](ce_atom.svg)

```ebnf
ce_atom        = LNAME | UNAME | INT | FLOAT | TEXT | TEXT_HEAD | TEXT_MID | TEXT_TAIL
               | "," | "and" | "as" | "be" | "else" | "export" | "fail" | "false" | "gives"
               | "has" | "if" | "in" | "is" | "let" | "match" | "mod" | "not"
               | "nothing" | "of" | "or" | "protocol" | "self" | "test" | "then"
               | "to" | "true" | "try" | "type" | "use" | "where" | "with" | "guard"
               | "is one of" | "is not" | "for each" | "or else" ;
```

