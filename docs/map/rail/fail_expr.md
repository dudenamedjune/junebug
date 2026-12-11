# fail_expr

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule fail_expr.

```mermaid
flowchart LR
  n1(( ))
  n2["fail"]
  n3[/expr/]
  n4(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4

```

![fail_expr](fail_expr.svg)

```ebnf
fail_expr      = "fail" expr ;
```

