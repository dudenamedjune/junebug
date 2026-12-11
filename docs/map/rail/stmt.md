# stmt

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule stmt.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/let_decl/]
  n4[/guard_stmt/]
  n5[/for_stmt/]
  n6[/if_stmt/]
  n7[/match_stmt/]
  n8[/expr_stmt/]
  n9(( ))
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
  n2 --> n9

```

![stmt](stmt.svg)

```ebnf
stmt           = let_decl | guard_stmt | for_stmt | if_stmt | match_stmt | expr_stmt ;
```

