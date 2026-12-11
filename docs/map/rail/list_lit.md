# list_lit

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule list_lit.

```mermaid
flowchart LR
  n1(( ))
  n2["LBRACK"]
  n3(( ))
  n4[/expr/]
  n5(( ))
  n6[","]
  n7[/expr/]
  n8["RBRACK"]
  n9(( ))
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

```

![list_lit](list_lit.svg)

```ebnf
list_lit       = "[" [ expr { "," expr } ] "]" ;
```

