# shifts

Words: `n shifted left by k`, `n shifted right by k`.
Symbols: `n << k`, `n >> k`.

Per use, each symbol is 2 tokens cheaper on all six tokenizers (mean delta -2.00, -0.083% of the corpus). The arithmetic shift versus the logical shift is not chosen here. Int is signed, so a right shift has to say which.

This branch does not change SPEC.md or the grammar. The sample is not valid junebug v0.1.2. It is here so the spelling can be read next to the operators the spec already has (`and`, `or`, `is not`, `gives`).

Token cost is the measurement in the audit (six §2.5 tokenizers, one use). A negative delta means the symbol is fewer tokens. The §2.5 bar is 1% of the cited corpus mean 2412, about 24 tokens. None of these one-use deltas clear it.

Whether to add the operator is not decided here.
