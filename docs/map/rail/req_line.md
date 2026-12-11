# req_line

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule req_line.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/trivia/]
  n4[/field_decl/]
  n5[/fn_req/]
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

![req_line](req_line.svg)

```ebnf
req_line       = trivia | field_decl | fn_req | fn_decl ;
```

