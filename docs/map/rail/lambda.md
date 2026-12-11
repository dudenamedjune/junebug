# lambda

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule lambda.

```mermaid
flowchart LR
  n1(( ))
  n2[/lambda_params/]
  n3["=>"]
  n4[/expr/]
  n5(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5

```

![lambda](lambda.svg)

```ebnf
lambda         = lambda_params "=>" expr ;
```

