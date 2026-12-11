# text_char

spec: 0.2.0

sources: grammar/lexical.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule text_char.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/any scalar except ''', '\', '{', '}', LF/]
  n4[/escape/]
  n5(( ))
  n1 --> n3
  n3 --> n2
  n1 --> n4
  n4 --> n2
  n2 --> n5

```

![text_char](text_char.svg)

```ebnf
text_char      = ? any scalar except '"', "\", "{", "}", LF ? | escape ;
```

