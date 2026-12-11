# member_line

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule member_line.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/trivia/]
  n4[/field_decl/]
  n5[/let_decl/]
  n6[/fn_decl/]
  n7(( ))
  n1 --> n3
  n3 --> n2
  n1 --> n4
  n4 --> n2
  n1 --> n5
  n5 --> n2
  n1 --> n6
  n6 --> n2
  n2 --> n7

```

![member_line](member_line.svg)

```ebnf
member_line    = trivia | field_decl | let_decl | fn_decl ;
```

