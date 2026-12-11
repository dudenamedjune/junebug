# protocol_decl

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule protocol_decl.

```mermaid
flowchart LR
  n1(( ))
  n2["protocol"]
  n3[/UNAME/]
  n4(( ))
  n5[/conformance/]
  n6[/end_line/]
  n7[/INDENT/]
  n8[/req_line/]
  n9(( ))
  n10[/req_line/]
  n11[/DEDENT/]
  n12(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n5
  n5 --> n4
  n3 --> n4
  n4 --> n6
  n6 --> n7
  n7 --> n8
  n8 --> n9
  n9 --> n10
  n10 -->|again| n9
  n10 --> n11
  n11 --> n12

```

![protocol_decl](protocol_decl.svg)

```ebnf
protocol_decl  = "protocol" UNAME [ conformance ] end_line
                 INDENT req_line { req_line } DEDENT ;
```

