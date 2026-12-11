# fn_req

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule fn_req.

```mermaid
flowchart LR
  n1(( ))
  n2[/fn_head/]
  n3[/end_line/]
  n4(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4

```

![fn_req](fn_req.svg)

```ebnf
fn_req         = fn_head end_line ;
```

