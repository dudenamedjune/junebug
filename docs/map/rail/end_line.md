# end_line

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule end_line.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/COMMENT/]
  n4[/NEWLINE/]
  n5(( ))
  n1 --> n3
  n3 --> n2
  n1 --> n2
  n2 --> n4
  n4 --> n5

```

![end_line](end_line.svg)

```ebnf
end_line       = [ COMMENT ] NEWLINE ;
```

