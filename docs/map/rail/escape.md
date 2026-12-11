# escape

spec: 0.2.0

sources: grammar/lexical.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule escape.

```mermaid
flowchart LR
  n1(( ))
  n2["BACKSLASH"]
  n3(( ))
  n4["n"]
  n5["t"]
  n6["BACKSLASH"]
  n7["QUOTE"]
  n8["LBRACE"]
  n9["RBRACE"]
  n10(( ))
  n1 --> n2
  n2 --> n4
  n4 --> n3
  n2 --> n5
  n5 --> n3
  n2 --> n6
  n6 --> n3
  n2 --> n7
  n7 --> n3
  n2 --> n8
  n8 --> n3
  n2 --> n9
  n9 --> n3
  n3 --> n10

```

![escape](escape.svg)

```ebnf
escape         = "\" ( "n" | "t" | "\" | '"' | "{" | "}" ) ;
```

