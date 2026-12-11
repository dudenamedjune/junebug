# Concepts

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../SPEC.md)

Each keyword and phrase maps to one concept.

Store, views, and effects have no keyword.

The names under those groups are library names from SPEC §14.

They are not keywords.

## failures

- [fail](../reference/words/fail.md)
- [try](../reference/words/try.md)
- [or else](../reference/words/or-else.md)

## modules

- [as](../reference/words/as.md)
- [export](../reference/words/export.md)
- [test](../reference/words/test.md)
- [use](../reference/words/use.md)

## types

- [gives](../reference/words/gives.md)
- [has](../reference/words/has.md)
- [of](../reference/words/of.md)
- [protocol](../reference/words/protocol.md)
- [type](../reference/words/type.md)
- [where](../reference/words/where.md)
- [is one of](../reference/words/is-one-of.md)

## values

- [and](../reference/words/and.md)
- [be](../reference/words/be.md)
- [else](../reference/words/else.md)
- [false](../reference/words/false.md)
- [if](../reference/words/if.md)
- [in](../reference/words/in.md)
- [is](../reference/words/is.md)
- [let](../reference/words/let.md)
- [match](../reference/words/match.md)
- [mod](../reference/words/mod.md)
- [not](../reference/words/not.md)
- [nothing](../reference/words/nothing.md)
- [or](../reference/words/or.md)
- [self](../reference/words/self.md)
- [then](../reference/words/then.md)
- [to](../reference/words/to.md)
- [true](../reference/words/true.md)
- [with](../reference/words/with.md)
- [guard](../reference/words/guard.md)
- [is not](../reference/words/is-not.md)
- [for each](../reference/words/for-each.md)

## store

Store, send, rewound, and update are library names.

## views

A screen is a function, not a keyword.

## effects

get, wait, save, and load are library names.

```mermaid
flowchart LR
  failures[failures]
  fail["fail"] --> failures
  try["try"] --> failures
  or_else["or else"] --> failures
  modules[modules]
  as["as"] --> modules
  export["export"] --> modules
  test["test"] --> modules
  use["use"] --> modules
  types[types]
  gives["gives"] --> types
  has["has"] --> types
  of["of"] --> types
  protocol["protocol"] --> types
  type["type"] --> types
  where["where"] --> types
  is_one_of["is one of"] --> types
  values[values]
  and["and"] --> values
  be["be"] --> values
  else["else"] --> values
  false["false"] --> values
  if["if"] --> values
  in["in"] --> values
  is["is"] --> values
  let["let"] --> values
  match["match"] --> values
  mod["mod"] --> values
  not["not"] --> values
  nothing["nothing"] --> values
  or["or"] --> values
  self["self"] --> values
  then["then"] --> values
  to["to"] --> values
  true["true"] --> values
  with["with"] --> values
  guard["guard"] --> values
  is_not["is not"] --> values
  for_each["for each"] --> values
  store[store]
  views[views]
  effects[effects]
  Store["Store"] --> store
  send["send"] --> store
  rewound["rewound"] --> store
  update["update"] --> store
  screen["screen"] --> views
  get["get"] --> effects
  wait["wait"] --> effects
  save["save"] --> effects
  load["load"] --> effects
```

![concepts](concepts.svg)

