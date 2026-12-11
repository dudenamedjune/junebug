Measured by `audit/tokens/measure.py`. Six tokenizers from §2.5.
Loaded: cl100k_base, o200k_base, qwen2.5-coder, deepseek-v3, mistral-nemo, llama-3.

Delta is symbol minus word, mean across the loaded tokenizers. Negative means the symbol is cheaper. The corpus column is that delta as a percent of the §2.5 junebug mean (2412), which is one use against the whole existing corpus, not a re-run of `experiments/tokens.py`.

### one line

| pair | word | symbol | cl100k_base | o200k_base | qwen2.5-coder | deepseek-v3 | mistral-nemo | llama-3 | mean delta | vs corpus |
|---|---|---|---|---|---|---|---|---|---|---|
| bitwise and | `flags bit and mask` | `flags & mask` | -1 | -1 | -1 | -1 | -1 | -1 | -1.00 | -0.041% |
| bitwise or | `flags bit or mask` | `flags \| mask` | -1 | -1 | -1 | -1 | -1 | -1 | -1.00 | -0.041% |
| bitwise xor | `flags bit xor mask` | `flags ^ mask` | -1 | -1 | -1 | -1 | -1 | -1 | -1.00 | -0.041% |
| bitwise not | `bit not flags` | `~flags` | -1 | -1 | -1 | -1 | -1 | -1 | -1.00 | -0.041% |
| shift left | `n shifted left by k` | `n << k` | -2 | -2 | -2 | -2 | -2 | -2 | -2.00 | -0.083% |
| shift right | `n shifted right by k` | `n >> k` | -2 | -2 | -2 | -2 | -2 | -2 | -2.00 | -0.083% |
| power | `n to the power k` | `n ** k` | -2 | -2 | -2 | -2 | -2 | -2 | -2.00 | -0.083% |
| unsigned | `count: UInt` | `count: u64` | +1 | +1 | +2 | +0 | +2 | +1 | +1.17 | +0.048% |
| unsigned words | `count: UInt` | `count: unsigned Int` | +1 | +1 | +1 | +0 | +1 | +1 | +0.83 | +0.035% |
| logical xor | `a xor b` | `a != b` | +0 | +0 | +0 | +0 | +0 | +0 | +0.00 | +0.000% |
| logical xor vs is not | `a xor b` | `a is not b` | +1 | +1 | +1 | +1 | +1 | +1 | +1.00 | +0.041% |
| implies | `a implies b` | `a => b` | +0 | +0 | +0 | +0 | +0 | +0 | +0.00 | +0.000% |
| implies arrow | `a implies b` | `a -> b` | +0 | +0 | +0 | +0 | +0 | +0 | +0.00 | +0.000% |

### one function

| pair | mean word | mean symbol | mean delta | vs corpus | chars word | chars symbol |
|---|---|---|---|---|---|---|
| bitwise and | 19.33 | 18.33 | -1.00 | -0.041% | 62 | 56 |
| bitwise or | 19.33 | 18.33 | -1.00 | -0.041% | 61 | 56 |
| bitwise xor | 19.33 | 18.33 | -1.00 | -0.041% | 64 | 58 |
| bitwise not | 14.33 | 13.33 | -1.00 | -0.041% | 48 | 41 |
| shift left | 20.00 | 18.00 | -2.00 | -0.083% | 57 | 44 |
| shift right | 20.00 | 18.00 | -2.00 | -0.083% | 59 | 45 |
| power | 20.00 | 18.00 | -2.00 | -0.083% | 55 | 45 |
| unsigned | 12.33 | 14.67 | +2.33 | +0.097% | 40 | 38 |
| logical xor | 18.00 | 18.00 | +0.00 | +0.000% | 49 | 48 |
| implies | 18.00 | 18.00 | +0.00 | +0.000% | 54 | 49 |
