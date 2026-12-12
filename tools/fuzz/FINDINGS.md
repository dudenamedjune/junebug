# Fuzz findings

`tools/fuzz/run-soak.sh` feeds the lexer, parser, and type checker mutated
seeds. A panic or a hang (no completed input for 30 seconds) aborts the soak
with a non-zero status and appends the reproducer below.

Inputs that overflow the host stack are clamped in the mutator. Corpus files
are run as stored.

## Recorded crashes

None.
