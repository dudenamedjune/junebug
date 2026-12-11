# fn_decl

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule fn_decl.

```mermaid
flowchart LR
  n1(( ))
  n2[/fn_head/]
  n3[/end_line/]
  n4[/block/]
  n5(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5

```

![fn_decl](fn_decl.svg)

```ebnf
fn_decl        = fn_head end_line block ;
```

