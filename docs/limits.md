# Implementation limits

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../SPEC.md)

These limits are in this frontend.

They are not spec gaps.

The doc runner prints text, bindings, if, and for each.

It does not run the store.

It does not run tests.

It does not lower to LLVM or Wasm.

The operator checker evaluates the fenced expressions.

That is jb-check eval, not a full program runner.

Worked programs in the tutorial match a saved file.

The conformance suite prints that file with its TypeScript twin.

SPEC §2.6 says cranelift did not run.

These samples report a different code than the spec names.

JB0003: The spec names JB0003. This frontend reports JB1001.

These codes are specified.

This frontend does not report them for the sample program.

- JB2001
- JB2002
- JB2004
- JB2006
- JB2008
- JB2009
- JB2010
- JB2013
- JB2014
- JB2015
- JB3101
- JB3102
- JB4001
- JB4002
- JB4003
- JB4004
- JB4005
- JB4006
- JB5000
- JB5002

