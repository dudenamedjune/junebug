# bitwise or

Word: `flags bit or mask`.
Symbol: `flags | mask`.

Per use, the symbol is 1 token cheaper on all six tokenizers (mean delta -1.00, -0.041% of the corpus). The symbol is the same character some languages use for short-circuit `or`, which junebug already spells `or`.

This branch does not change SPEC.md or the grammar. The sample is not valid junebug v0.1.2. It is here so the spelling can be read next to the operators the spec already has (`and`, `or`, `is not`, `gives`).

Token cost is the measurement in the audit (six §2.5 tokenizers, one use). A negative delta means the symbol is fewer tokens. The §2.5 bar is 1% of the cited corpus mean 2412, about 24 tokens. None of these one-use deltas clear it.

Whether to add the operator is not decided here.
