# unsigned

`count: UInt` against `count: u64`: the symbol-like spelling is more expensive (mean delta +1.17, +0.048% of the corpus). deepseek-v3 tied them. The other four tokenizers charged 1 or 2 for `u64`.

`count: UInt` against `count: unsigned Int`: the longer words cost more (mean delta +0.83). deepseek-v3 tied them.

No spelling here is a one-character symbol. `UInt` is the cheapest of the three.

This branch does not change SPEC.md or the grammar. The sample is not valid junebug v0.1.2. It is here so the spelling can be read next to the operators the spec already has (`and`, `or`, `is not`, `gives`).

Token cost is the measurement in the audit (six §2.5 tokenizers, one use). A negative delta means the symbol is fewer tokens. The §2.5 bar is 1% of the cited corpus mean 2412, about 24 tokens. None of these one-use deltas clear it.

Whether to add the operator is not decided here.
