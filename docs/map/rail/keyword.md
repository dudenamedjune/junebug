# keyword

spec: 0.2.0

sources: grammar/lexical.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule keyword.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3["and"]
  n4["as"]
  n5["be"]
  n6["else"]
  n7["export"]
  n8["fail"]
  n9["false"]
  n10["gives"]
  n11["has"]
  n12["if"]
  n13["in"]
  n14["is"]
  n15["let"]
  n16["match"]
  n17["mod"]
  n18["not"]
  n19["nothing"]
  n20["of"]
  n21["or"]
  n22["protocol"]
  n23["self"]
  n24["test"]
  n25["then"]
  n26["to"]
  n27["true"]
  n28["try"]
  n29["type"]
  n30["use"]
  n31["where"]
  n32["with"]
  n33["guard"]
  n34(( ))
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
  n2 --> n34

```

![keyword](keyword.svg)

```ebnf
keyword        = "and" | "as" | "be" | "else" | "export" | "fail" | "false" | "gives"
               | "has" | "if" | "in" | "is" | "let" | "match" | "mod" | "not"
               | "nothing" | "of" | "or" | "protocol" | "self" | "test" | "then"
               | "to" | "true" | "try" | "type" | "use" | "where" | "with" | "guard" ;
```

