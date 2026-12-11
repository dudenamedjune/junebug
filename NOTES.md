# power

Word: `n to the power k`.
Symbol: `n ** k`.

Per use, the symbol is 2 tokens cheaper on all six tokenizers (mean delta -2.00, -0.083% of the corpus). Overflow would meet JB5001 if this were Int. The spec does not have the operator.

This branch does not change SPEC.md or the grammar. The sample is not valid junebug v0.1.2. It is here so the spelling can be read next to the operators the spec already has (`and`, `or`, `is not`, `gives`).

Token cost is the measurement in the audit (six §2.5 tokenizers, one use). A negative delta means the symbol is fewer tokens. The §2.5 bar is 1% of the cited corpus mean 2412, about 24 tokens. None of these one-use deltas clear it.

Whether to add the operator is not decided here.
