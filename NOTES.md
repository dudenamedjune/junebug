# implies

`a implies b` against `a => b`: tied, mean delta 0.00, on all six tokenizers.
`a implies b` against `a -> b`: tied, mean delta 0.00, on all six tokenizers.

`=>` is already the lambda arrow, so a second meaning would share the token.
`->` is the spelling §2 rejects for `gives` (JB0002 is the foreign-word family; the sample in the spec is `->` meaning gives).

This branch does not change SPEC.md or the grammar. The sample is not valid junebug v0.1.2. It is here so the spelling can be read next to the operators the spec already has (`and`, `or`, `is not`, `gives`).

Token cost is the measurement in the audit (six §2.5 tokenizers, one use). A negative delta means the symbol is fewer tokens. The §2.5 bar is 1% of the cited corpus mean 2412, about 24 tokens. None of these one-use deltas clear it.

Whether to add the operator is not decided here.
