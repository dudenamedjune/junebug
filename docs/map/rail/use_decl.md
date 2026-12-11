# use_decl

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule use_decl.

```mermaid
flowchart LR
  n1(( ))
  n2["use"]
  n3[/module_path/]
  n4(( ))
  n5["as"]
  n6[/LNAME/]
  n7[/end_line/]
  n8(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n5
  n5 --> n6
  n6 --> n4
  n3 --> n4
  n4 --> n7
  n7 --> n8

```

![use_decl](use_decl.svg)

```ebnf
use_decl       = "use" module_path [ "as" LNAME ] end_line ;
```

