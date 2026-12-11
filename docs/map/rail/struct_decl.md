# struct_decl

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule struct_decl.

```mermaid
flowchart LR
  n1(( ))
  n2["type"]
  n3[/UNAME/]
  n4(( ))
  n5[/type_vars/]
  n6(( ))
  n7[/conformance/]
  n8["has"]
  n9[/end_line/]
  n10[/INDENT/]
  n11[/member_line/]
  n12(( ))
  n13[/member_line/]
  n14[/DEDENT/]
  n15(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n5
  n5 --> n4
  n3 --> n4
  n4 --> n7
  n7 --> n6
  n4 --> n6
  n6 --> n8
  n8 --> n9
  n9 --> n10
  n10 --> n11
  n11 --> n12
  n12 --> n13
  n13 -->|again| n12
  n13 --> n14
  n14 --> n15

```

![struct_decl](struct_decl.svg)

```ebnf
struct_decl    = "type" UNAME [ type_vars ] [ conformance ] "has" end_line
                 INDENT member_line { member_line } DEDENT ;
```

