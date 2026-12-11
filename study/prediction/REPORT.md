# Next-token prediction cost

Junebug's closed dictionary does not lower next-token cost on the two coder models that already predict JSX well. It does lower the total bits on DeepSeek-Coder 6.7B, because that tokenizer spends several bits on JSX as well and the junebug sources are shorter.

The gap is in the bits, not the token count. On Qwen2.5-Coder 7B and Llama 3 8B a junebug screen is fewer tokens than its JSX twin and about 2 bits more expensive per token, so the screen costs more in total. On DeepSeek-Coder 6.7B the junebug screen is both shorter and only a little more expensive per token, so the total is lower than JSX.

No spec file and no grammar source was edited. Nothing here is a buggy. The candidates at the end are for June to accept or drop.

## Machine and models

No GPU. `nvidia-smi` is absent. Scores and samples ran on CPU.

| | |
|---|---|
| CPU | 4 vCPU, KVM, `Intel(R) Xeon(R) Processor`, AVX-512 |
| RAM | 15 GiB, no swap |
| llama.cpp | local build, `n_gpu_layers=0`, `GGML_NATIVE=ON` |
| Quant | Q6_K for every study model |

Q6_K is the largest quant that leaves room for a draft model and a KV cache beside the target in 15 GiB. Q8 of these 7B–8B models is about 8 GB on disk and was not scored. One model was loaded at a time.

| model | params | file bytes | vocab | role |
|---|---:|---:|---:|---|
| Qwen2.5-Coder 7B Instruct | 7,615,616,512 | 6,248,245,248 | 152,064 | study |
| Llama 3 8B Instruct | 8,030,261,248 | 6,588,170,240 | (in the GGUF) | study |
| DeepSeek-Coder 6.7B Instruct | 6,740,512,768 | 5,530,173,440 | (in the GGUF) | study |
| Qwen2.5-Coder 0.5B Instruct Q8_0 | 630,167,424 | 669,763,072 | 151,936 | draft, and the rename pilot |
| Llama 3.2 1B Instruct Q6_K | (draft only) | 1,021,800,576 | | draft |
| DeepSeek-Coder 1.3B Instruct Q6_K | (draft only) | 1,171,664,928 | | draft |

DeepSeek-Coder-V2-Lite was not used. Its Q4 file is about 10 GB and was not downloaded. The 6.7B instruct model is the classic DeepSeek-Coder, not V2.

Reading and teacher-forced writing use 1 thread. A 4-thread score of the same Qwen search file is not repeatable: three 4-thread runs sat at 3.6148, 3.6149, and 3.6150 bits/token, and the largest per-token gap against a 1-thread run was 0.45 bits (mean gap about 0.05). Two 1-thread scores of that same file, from different process lifetimes, still differ by a mean of 0.04 bits/token (max 0.37). A short control, `the cat sat on the mat.`, scored 5.06847 bits/token twice at 1 thread on the 0.5B. The tables below are one 1-thread run each. A difference under about 0.05 bits/token is inside that spread. The junebug-versus-JSX gap is about 2 bits/token.

Generation, the agent benchmark, and the decoding timings use 4 threads. Those sections say so again.

## What was scored

Three screens, three forms, the same behavior:

| form | files |
|---|---|
| junebug | `spikes/jcp-0001/screens/{search,join,detail}.jb` |
| JSX useState | `spikes/jcp-0001/tokens/{search,join,detail}.jsx` |
| JSX same behavior | `spikes/jcp-0001/tokens/fair/{search,join,detail}.jsx` |

Comment lines (`--` in junebug, `//` in JSX) and blank lines were stripped before the model saw the text, matching `experiments/tokens.py`. The comment-stripped sources are 1082 / 1175 / 1331 bytes (junebug), 1291 / 1382 / 1329 bytes (JSX useState), and 2082 / 2468 / 2922 bytes (JSX same behavior).

A junebug file was scored only after both the raw file and the comment-stripped file parsed in the logic grammar and the view grammar. A JSX file was scored only after tree-sitter TSX parsed it with no errors. All nine did. Strict `tsc` is a separate check, run with the file placed inside `spikes/jcp-0001/web` so `react` resolves. Five of the six pass as `.tsx`. `tokens/detail.jsx` fails `TS7031` (`bookId` has an implicit `any`). It was still scored, because the gate for the reading matrix is the tree-sitter parse.

Bits are `-log2(p)` from llama.cpp logits. Perplexity is `2^(bits per token)`. The sum of bits is `n_scored × bits per token`. The first token of a raw read has no previous logit. Qwen and DeepSeek do not put a BOS on these strings, so one token is unscored and the token column counts it. Llama does put a BOS, the token column drops it, and every remaining token is scored. Teacher-forced writing puts the program after a shared English brief ending in `Program:\n`. On every row the brief's tokens were a prefix of the full tokenization (`boundary = aligned`), so the writing bits are only the program. In `summary-*.json`, `write.content_tokens` is the brief plus the program. The writing table uses `write.n_scored`, which is the program. Because the brief supplies the previous logit, writing scores the first program token that a raw read leaves unscored.

The brief names the data and the behavior. It does not use junebug keywords. The same English is used for all three forms. See `study/prediction/py/briefs.py`.

## (a) tokens and (b) bits per token, reading

Tokens are the model's own tokenizer, not a shared tokenizer and not the language's lexer.

### Qwen2.5-Coder 7B Instruct, Q6_K

| form | screen | tokens | bits/token | perplexity | sum of bits |
|---|---|---:|---:|---:|---:|
| junebug | search | 292 | 3.617 | 12.27 | 1052.5 |
| junebug | join | 309 | 3.002 | 8.01 | 924.6 |
| junebug | detail | 344 | 3.462 | 11.02 | 1187.5 |
| junebug | three screens | 945 | 3.359 | | 3164.6 |
| JSX useState | search | 349 | 1.287 | 2.44 | 447.8 |
| JSX useState | join | 368 | 1.031 | 2.04 | 378.2 |
| JSX useState | detail | 360 | 1.219 | 2.33 | 437.6 |
| JSX useState | three screens | 1077 | 1.177 | | 1263.6 |
| JSX same behavior | search | 542 | 1.150 | 2.22 | 621.9 |
| JSX same behavior | join | 646 | 0.847 | 1.80 | 546.4 |
| JSX same behavior | detail | 804 | 1.084 | 2.12 | 870.4 |
| JSX same behavior | three screens | 1992 | 1.025 | | 2038.7 |

### Llama 3 8B Instruct, Q6_K

| form | screen | tokens | bits/token | perplexity | sum of bits |
|---|---|---:|---:|---:|---:|
| junebug | search | 292 | 3.545 | 11.67 | 1035.2 |
| junebug | join | 309 | 3.079 | 8.45 | 951.4 |
| junebug | detail | 344 | 3.628 | 12.37 | 1248.1 |
| junebug | three screens | 945 | 3.423 | | 3234.7 |
| JSX useState | search | 349 | 1.450 | 2.73 | 506.0 |
| JSX useState | join | 368 | 1.273 | 2.42 | 468.6 |
| JSX useState | detail | 360 | 1.446 | 2.73 | 520.7 |
| JSX useState | three screens | 1077 | 1.388 | | 1495.3 |
| JSX same behavior | search | 542 | 1.359 | 2.57 | 736.8 |
| JSX same behavior | join | 646 | 1.062 | 2.09 | 685.7 |
| JSX same behavior | detail | 804 | 1.291 | 2.45 | 1038.0 |
| JSX same behavior | three screens | 1992 | 1.235 | | 2460.5 |

### DeepSeek-Coder 6.7B Instruct, Q6_K

| form | screen | tokens | bits/token | perplexity | sum of bits |
|---|---|---:|---:|---:|---:|
| junebug | search | 324 | 4.198 | 18.36 | 1356.1 |
| junebug | join | 345 | 3.800 | 13.93 | 1307.3 |
| junebug | detail | 377 | 3.794 | 13.87 | 1426.5 |
| junebug | three screens | 1046 | 3.921 | | 4089.9 |
| JSX useState | search | 514 | 3.563 | 11.82 | 1827.7 |
| JSX useState | join | 531 | 3.260 | 9.58 | 1728.0 |
| JSX useState | detail | 522 | 3.252 | 9.53 | 1694.3 |
| JSX useState | three screens | 1567 | 3.357 | | 5250.0 |
| JSX same behavior | search | 786 | 3.459 | 11.00 | 2715.4 |
| JSX same behavior | join | 927 | 3.138 | 8.80 | 2905.9 |
| JSX same behavior | detail | 1167 | 2.960 | 7.78 | 3451.9 |
| JSX same behavior | three screens | 2880 | 3.154 | | 9073.2 |

The three-screen bits/token is the sum of bits divided by the number of scored tokens, not the mean of the three rates.

Total reading bits, junebug divided by JSX useState: Qwen 2.50, Llama 2.16, DeepSeek 0.78.

## Teacher-forced writing

Same programs, after the shared brief. Bits per token are for the program only.

| model | form | tokens (sum) | bits/token | sum of bits |
|---|---|---:|---:|---:|
| Qwen 7B | junebug | 945 | 1.384 | 1307.6 |
| Qwen 7B | JSX useState | 1077 | 0.655 | 705.4 |
| Qwen 7B | JSX same behavior | 1992 | 0.583 | 1161.4 |
| Llama 3 8B | junebug | 945 | 1.474 | 1393.0 |
| Llama 3 8B | JSX useState | 1077 | 0.806 | 867.5 |
| Llama 3 8B | JSX same behavior | 1992 | 0.734 | 1461.4 |
| DeepSeek 6.7B | junebug | 1046 | 2.044 | 2138.4 |
| DeepSeek 6.7B | JSX useState | 1567 | 2.911 | 4562.3 |
| DeepSeek 6.7B | JSX same behavior | 2880 | 2.693 | 7757.3 |

Per screen, the writing rates are in `summary-*.json` under `write`. The brief cuts the rate on every row. It does not change the ranking: JSX stays cheaper to write on Qwen and Llama, and junebug stays cheaper to write on DeepSeek.

## Free generation

Same brief, no gold tokens forced. Greedy, one sample, 4 threads. The cap is the gold token count plus 16, and at most 384. A sample counts only if the junebug parses or the TSX type-checks under `tsc --strict`. None of the 27 samples counted.

`eog` means the model stopped. `eog` false means the cap cut it off.

| model | form | screen | sampled | eog | accepted | first token (s) | total (s) |
|---|---|---|---:|---|---|---:|---:|
| Qwen 7B | junebug | search | 259 | yes | no | 6.1 | 70.2 |
| Qwen 7B | junebug | join | 258 | yes | no | 5.7 | 69.3 |
| Qwen 7B | junebug | detail | 273 | yes | no | 6.2 | 75.1 |
| Qwen 7B | JSX useState | search | 365 | no | no | 5.7 | 98.6 |
| Qwen 7B | JSX useState | join | 384 | no | no | 6.1 | 98.2 |
| Qwen 7B | JSX useState | detail | 376 | no | no | 7.2 | 101.4 |
| Qwen 7B | JSX same behavior | search | 384 | no | no | 6.0 | 99.5 |
| Qwen 7B | JSX same behavior | join | 384 | no | no | 5.7 | 98.6 |
| Qwen 7B | JSX same behavior | detail | 384 | no | no | 5.8 | 101.9 |
| Llama 3 8B | junebug | search | 93 | yes | no | 7.6 | 34.9 |
| Llama 3 8B | junebug | join | 180 | yes | no | 7.8 | 58.0 |
| Llama 3 8B | junebug | detail | 360 | no | no | 7.0 | 105.6 |
| Llama 3 8B | JSX useState | search | 365 | no | no | 6.7 | 102.2 |
| Llama 3 8B | JSX useState | join | 384 | no | no | 6.6 | 108.8 |
| Llama 3 8B | JSX useState | detail | 376 | no | no | 6.3 | 104.1 |
| Llama 3 8B | JSX same behavior | search | 384 | no | no | 6.6 | 109.0 |
| Llama 3 8B | JSX same behavior | join | 384 | no | no | 6.3 | 105.6 |
| Llama 3 8B | JSX same behavior | detail | 384 | no | no | 6.3 | 106.9 |
| DeepSeek 6.7B | junebug | search | 44 | yes | no | 7.7 | 18.5 |
| DeepSeek 6.7B | junebug | join | 361 | no | no | 7.2 | 98.2 |
| DeepSeek 6.7B | junebug | detail | 362 | yes | no | 9.2 | 99.4 |
| DeepSeek 6.7B | JSX useState | search | 384 | no | no | 7.0 | 101.4 |
| DeepSeek 6.7B | JSX useState | join | 384 | no | no | 7.1 | 103.8 |
| DeepSeek 6.7B | JSX useState | detail | 384 | no | no | 8.2 | 103.2 |
| DeepSeek 6.7B | JSX same behavior | search | 384 | no | no | 7.0 | 101.1 |
| DeepSeek 6.7B | JSX same behavior | join | 384 | no | no | 7.0 | 101.7 |
| DeepSeek 6.7B | JSX same behavior | detail | 384 | no | no | 8.2 | 103.7 |

Qwen's three junebug samples stopped on their own. They are not junebug: the parser reports that the file has no `the <name> screen shows` line. Llama's search sample also stopped on its own, after 93 tokens of an invented brace notation. The JSX samples and the rest of the junebug samples hit the cap while the program was still open, and `tsc` reports unclosed tags. The cap is the reason those rows fail, not a finished program that failed the checker.

The brief does not contain an example of either language. The agent benchmark does: the junebug prompt includes the task's starting program. That run is below.

DeepSeek's GGUF has no chat template. llama.cpp's default is ChatML, which this model was not trained with. The rows above use the instruct card's wrapper (`### Instruction:` / `### Response:`, including the card's system sentence). An earlier ChatML generation is in `out/chatml-deepseek/` and is not the table. Qwen's GGUF carries a ChatML template and Llama 3's carries its header template, and those are what their rows used.

## (c) forced-token fraction

This number does not come from a model. At each lexer token, after Earley closure and before the scan, the set of terminals at the dot is collected, plus EOF when a completed start item has origin 0. The token is forced when that set has size 1 and is exactly the token in the file. EOF in the set means the token is not forced. The fraction is forced tokens over lexer tokens. A screen is two grammars, split at `the <name> screen shows`. Final dedents count.

The primary number is Earley on the exported token GBNF (`study/prediction/crates/forced`). Lark's LALR `InteractiveParser.choices()` is the cross-check. Lark is a bit lower because LALR lookahead is wider. Both parses accept every screen.

| screen | grammar | lexer tokens | Earley forced | Earley | Lark |
|---|---|---:|---:|---:|---:|
| search | logic | 194 | 116 | 0.598 | 0.593 |
| search | view | 64 | 37 | 0.578 | 0.531 |
| search | both | 258 | 153 | 0.593 | 0.578 |
| join | logic | 139 | 58 | 0.417 | 0.410 |
| join | view | 118 | 53 | 0.449 | 0.432 |
| join | both | 257 | 111 | 0.432 | 0.420 |
| detail | logic | 213 | 120 | 0.563 | 0.521 |
| detail | view | 96 | 34 | 0.354 | 0.323 |
| detail | both | 309 | 154 | 0.498 | 0.460 |

Forced tokens sit inside phrases. A program can already be a finished statement list, so the first token of the next statement is usually not forced: EOF is also allowed.

JSX, tree-sitter 0.24 TSX. The raw lookahead almost always includes `comment` and `html_comment`, so the raw forced fraction is 0 on all six files. Junebug's lexer drops `--` comments before the parser, so the comparable JSX number drops `comment` and `html_comment`. That syntax fraction is one token in each file, and that token is `from`.

| form | screen | tree-sitter leaves | raw forced | syntax forced |
|---|---|---:|---:|---:|
| JSX useState | search | 387 | 0 | 1 (0.0026) |
| JSX useState | join | 358 | 0 | 1 (0.0028) |
| JSX useState | detail | 373 | 0 | 1 (0.0027) |
| JSX same behavior | search | 611 | 0 | 1 (0.0016) |
| JSX same behavior | join | 692 | 0 | 1 (0.0014) |
| JSX same behavior | detail | 897 | 0 | 1 (0.0011) |

These leaf counts are the parser's tokens, not the model tokens in the tables above.

## What drives the bits

The expensive junebug positions are rare content words, most of them one token. Whitespace and the second piece of a split word are cheap. Bits below are from the 1-thread reading run. Punctuation-only pieces are left out of the DeepSeek list; on that model a `"` often costs 19–27 bits, which is why its JSX totals are high (JSX has many quotes, junebug has few).

### Highest bits, Qwen 7B

| screen | token | bits | token | bits | token | bits | token | bits |
|---|---|---:|---|---:|---|---:|---|---:|
| search | ` river` | 25.46 | ` stacks` | 21.53 | ` scrolling` | 17.66 | ` found` | 15.87 |
| join | `ada` | 26.72 | ` shelf` | 24.88 | ` gap` | 20.09 | ` submitted` | 19.06 |
| detail | `river` | 24.43 | ` book` | 20.80 | ` piece` | 18.57 | ` hearing` | 17.87 |

Next on search: ` ada` 15.46, ` hint` 15.44, ` every` 15.21, ` ignoring` 14.75.

### Highest bits, Llama 3 8B

| screen | token | bits | token | bits | token | bits | token | bits |
|---|---|---:|---|---:|---|---:|---|---:|
| search | ` river` | 26.62 | `the` | 16.56 | ` line` | 16.03 | ` ignoring` | 15.93 |
| join | ` shelf` | 25.72 | `ada` | 24.04 | ` typing` | 19.43 | ` gap` | 18.70 |
| detail | `river` | 25.73 | ` loading` | 21.52 | ` book` | 20.74 | ` hearing` | 19.14 |

### Highest letter-bearing bits, DeepSeek 6.7B

| screen | token | bits | token | bits | token | bits | token | bits |
|---|---|---:|---|---:|---|---:|---|---:|
| search | ` river` | 27.55 | `une` | 18.37 | ` st` | 17.64 | ` ign` | 17.33 |
| join | `ada` | 21.32 | ` shelf` | 19.83 | ` gap` | 19.54 | ` join` | 16.61 |
| detail | `river` | 22.11 | ` piece` | 19.01 | ` keeps` | 17.44 | ` hearing` | 16.76 |

`une` is the tail of `june`. ` ign` and ` st` are the starts of `ignoring` and a split word. The quote pieces, omitted here, outrank all of these on search and detail.

## Dictionary words that take more than one token

Counted with each model's tokenizer, the bare word, no leading space, no special token. 85 dictionary words.

Qwen 7B and Llama 3 8B split the same 14 words into two pieces: arrives, beside, described, goes, hinting, ignoring, keeps, pressing, retries, scrolling, selects, submits, switching, tapping.

DeepSeek 6.7B splits 22. Two of them are three pieces (`arrives` = ar/riv/es, `hinting` = h/int/ing). The extra words beyond the 14 are accepted, fails, fills, otherwise, shows, starts, typing, waiting.

Inside the programs a leading space often glues the word back into one piece. On Qwen and Llama, every dictionary word in these three screens is one token except `hinting`, which is always ` hint` + `ing`. The second piece costs 0.80 and 1.04 bits on Qwen (search and the first join occurrence) and 1.73 and 2.37 on Llama. The first piece is the expensive one (` hint` is 15.44 bits on Qwen search). `scrolling` is one token at 17.66 bits (Qwen) and 13.64 (Llama), not a split.

On DeepSeek, inside the programs, these stay split: `hinting` (` hint` + `ing`, second piece 2.95–5.24 bits), `ignoring`, `scrolling`, `selects`, `tapping`, `submits`, `retries`. The second piece of those, other than `hinting`, is under 0.2 bits.

So a word that costs more than one token is real, and it is not where the bits go. The bits go to a rare single token: a proper noun (`river`, `ada`, `june`) or a noun the model did not expect (`stacks`, `shelf`, `gap`, `scrolling`).

## A rename, on the 0.5B only

Qwen2.5-Coder 0.5B Instruct Q8_0, the draft model, not a study model. The thread count was not stored in the score file. The code-only screens were rescored after replacing the sample nouns `ada june lamp quiet river salt sam stacks` with `amy ann bob cat cup dog pen room`. No file in the repo was edited. Numbers are in `out/rename-pilot.json`.

| screen | tokens before → after | bits/token before → after | sum of bits before → after |
|---|---|---|---|
| search | 292 → 290 | 4.537 → 4.542 | 1320.2 → 1312.6 |
| join | 309 → 309 | 3.859 → 3.892 | 1188.7 → 1198.9 |
| detail | 344 → 344 | 4.354 → 4.331 | 1493.6 → 1485.5 |

The mean moved by a few hundredths of a bit. That is inside the run-to-run spread measured on the 7B, and it does not lower the rate. There is no `cursor/prediction-proto-*` branch. A sample-only rename is not a fix this experiment can stand behind.

The same swap was not re-run on the 7B, 8B, or 6.7B. Those models do put 20-plus bits on `river`, `ada`, and `shelf`, so a 7B rerun could move more than the 0.5B did. It was not run.

## Decoding

Each switch is on and off, one program, greedy, n = 1. The program is the search screen. The prompt includes the task's `start.jb` so a prompt-lookup drafter has something to copy. Caps: 200 tokens unconstrained and jump-forward, 160 under the grammar mask, 96 for the speculative request.

### What has already been run

| experiment | result |
|---|---|
| llama.cpp `--grammar-file` on `phrase-logic.gbnf` | abort, exit 134, `expecting newline or end at __program_plus_0`. Run on the 0.5B Q8. A control grammar `root ::= "a" " book"` on the same binary sampled `a book` and exited 0. The feature works. The exported file is a token-level grammar (terminals are lexer names such as `THE` and `WORD`), and llama.cpp's character grammar rejects it. |
| xgrammar | `ModuleNotFoundError`. Not installed. |
| sglang | `ModuleNotFoundError`. Not installed. |
| vllm | `ModuleNotFoundError`. Not installed. No GPU, so those servers were not started. |

The grammar mask that does run is the Rust Earley cursor in `study/prediction/crates/forced`, applied as a bit mask to llama.cpp logits. On the release binary a mask of a 152,064-piece vocab took 0.042 s mid-line and 0.063 s at the start of a line. That timing is the mask alone, not a full decode. The mask agrees with the full parser on every character prefix of the three gold screens, and it rejects `{`, `1`, and `While`. `class` is accepted, because a logic program may start with a word.

### Study-model on/off table

One program, the search screen. The prompt includes the task's `start.jb` and asks for the empty-result sentence to become `nothing on the shelf`. Greedy, 4 threads. Caps: 200 unconstrained and jump-forward, 160 under the mask, 96 for the speculative request. No sample reached a finished screen (`eog` is false wherever the model was still going at the cap). Time to a complete program was therefore not measured. The total is time to the cap or to the abort.

| model | mode | sampled | first token (s) | total (s) | result |
|---|---|---:|---:|---:|---|
| Qwen 7B | off | 200 | 6.65 | 55.1 | opens with a markdown fence, then the program, including the edit. Cut at the cap. |
| Qwen 7B | jump | 0 | | | aborts on the fence: `unexpected '`'` |
| Qwen 7B | grammar mask | 160 | 7.82 | 189.3 | legal prefix, contains the edit, not a finished screen. Mask mean 0.86 s, max 6.09 s. |
| Qwen 7B | speculative | 96 | not reported | 11.8 | 91 of 91 drafts accepted (1.00), mean draft length 23.75 |
| Llama 3 8B | off | 200 | 7.63 | 77.6 | opens with "Here is the modified Junebug program:". Cut at the cap. |
| Llama 3 8B | jump | 0 | | | aborts on that preamble: `unexpected 'H'` |
| Llama 3 8B | grammar mask | 160 | 9.38 | 197.1 | legal prefix, contains the edit, not a finished screen. Mask mean 0.81 s, max 6.21 s. |
| Llama 3 8B | speculative | 96 | not reported | 41.1 | draft not loaded. See below. |
| DeepSeek 6.7B | off | 200 | 10.78 | 74.9 | opens with "Here is the full Junebug program:". Cut at the cap. |
| DeepSeek 6.7B | jump | 0 | | | aborts on that preamble: `unexpected 'H'` |
| DeepSeek 6.7B | grammar mask | 160 | 12.31 | 103.4 | legal prefix, the edit is not in these 160 tokens. Mask mean 0.22 s, max 2.15 s. |
| DeepSeek 6.7B | speculative | 96 | not reported | 23.5 | 87 of 96 drafts accepted (0.906), mean draft length 11.88 |

A prefix is "legal" when the Rust cursor accepts it. `can_end` was false on all three grammar samples: the cap arrived before `the search screen shows`, so the finished-screen parser does not accept them. The mask is what kept the sample inside the language. Unconstrained samples leave the language at the first character (`H` or a fence), which is why jump-forward never appends a token. Jump-forward only appends a keyword, comma, or colon when that literal is the only legal continuation. It does not jump indent, dedent, newline, word, string, or number.

Speculative decoding is llama-server `--spec-type draft-simple,ngram-simple`, ngram size 4, draft length 4. The prompt contains the source program, so prompt lookup can copy it. Qwen's draft vocab is 151,936 against the 7B's 152,064. The server loaded the draft anyway and accepted every draft. Llama 3.2 1B was rejected: `the target and draft vocabs are not compatible`. The 96 Llama tokens are ordinary decoding after that rejection, and there is no acceptance rate. DeepSeek 1.3B matches the 6.7B and was the pair that actually drafted. The server does not report time to first token on these rows; `ttft_s` is null in the JSON. The total is prompt milliseconds plus predicted milliseconds.

## Agent benchmark

The 10 tasks from buggy 0003, `spikes/jcp-0003`. This is the real run, not the dry run.

One greedy sample. pass@1 is that first sample. One retry, cap raised by 64, if the grade fails. Caps are 320 tokens for a phrase-screen task and 160 for a core task. Threads are 4. A junebug sample counts only if `grade_junebug` passes. A TypeScript sample counts only if `grade_typescript` passes. The two graders are called separately so the other language's reference cannot pass the task. Reference solutions for tasks 01 and 07 were checked first and grade true for both languages. The junebug prompt includes the task's starting program. The TypeScript prompt includes the test file.

A phrase-screen program that does not parse raises inside the grader. The runner keeps the token count and records the failure. It does not turn that into a zero-token row.

Tokens are prompt tokens plus sampled tokens, summed across the first sample and the retry. Seconds are the model's prefill plus generation, not wall time. DeepSeek's rows use the `### Instruction` wrapper described above. Qwen and Llama use the templates in their GGUFs.

| model | lang | pass@1 | solved, including the retry |
|---|---|---:|---:|
| Qwen 7B | junebug | 4 / 10 | 7 / 10 |
| Qwen 7B | TypeScript | 1 / 10 | 1 / 10 |
| Llama 3 8B | junebug | 0 / 10 | 0 / 10 |
| Llama 3 8B | TypeScript | 0 / 10 | 0 / 10 |
| DeepSeek 6.7B | junebug | 0 / 10 | 0 / 10 |
| DeepSeek 6.7B | TypeScript | 0 / 10 | 0 / 10 |

Qwen's solved junebug tasks used 6,095 tokens and 749 s of model time across the seven tasks. The one solved TypeScript task (`04-field-hint`) used 184 tokens and 8.3 s. Llama and DeepSeek solved nothing, so there is no per-solved-task token total for them. Their samples are in the per-task tables.

Qwen's junebug passes are tasks 01, 04, 06, and 09 on the first sample, and 02, 03, and 10 on the retry. Llama's junebug samples open with "Here is the edited program:" and the grader fails on that `H`. DeepSeek's samples open the same way, often inside a fence. The prompt says to output only the program. The grader scores the whole text. Stripping the fence on DeepSeek tasks 01 and 02 still did not produce a screen the grader accepts (no view header, or an unterminated string). That strip was a check, not the scored sample.

### Qwen 7B

| task | lang | pass@1 | retries | solved | tokens | seconds |
|---|---|---|---:|---|---:|---:|
| 01-status-sentence | junebug | true | 0 | true | 696 | 87.0 |
| 01-status-sentence | typescript | false | 1 | false | 562 | 39.6 |
| 02-catalog-book | junebug | false | 1 | true | 1382 | 175.2 |
| 02-catalog-book | typescript | false | 1 | false | 441 | 26.3 |
| 03-retry-start | junebug | false | 1 | true | 1540 | 188.1 |
| 03-retry-start | typescript | false | 1 | false | 246 | 13.5 |
| 04-field-hint | junebug | true | 0 | true | 681 | 88.0 |
| 04-field-hint | typescript | true | 0 | true | 184 | 8.3 |
| 05-add-field | junebug | false | 1 | false | 236 | 22.0 |
| 05-add-field | typescript | false | 1 | false | 318 | 17.5 |
| 06-fix-case | junebug | true | 0 | true | 171 | 16.5 |
| 06-fix-case | typescript | false | 1 | false | 494 | 47.3 |
| 07-list-filter | junebug | false | 1 | false | 350 | 56.0 |
| 07-list-filter | typescript | false | 1 | false | 476 | 38.7 |
| 08-effect-error | junebug | false | 1 | false | 298 | 35.2 |
| 08-effect-error | typescript | false | 1 | false | 568 | 46.0 |
| 09-when-list | junebug | true | 0 | true | 186 | 16.0 |
| 09-when-list | typescript | false | 1 | false | 418 | 31.1 |
| 10-email-pair | junebug | false | 1 | true | 1439 | 177.8 |
| 10-email-pair | typescript | false | 1 | false | 620 | 42.3 |

### Llama 3 8B

| task | lang | pass@1 | retries | solved | tokens | seconds |
|---|---|---|---:|---|---:|---:|
| 01-status-sentence | junebug | false | 1 | false | 1398 | 185.1 |
| 01-status-sentence | typescript | false | 1 | false | 580 | 46.4 |
| 02-catalog-book | junebug | false | 1 | false | 1388 | 191.3 |
| 02-catalog-book | typescript | false | 1 | false | 506 | 46.2 |
| 03-retry-start | junebug | false | 1 | false | 1541 | 205.7 |
| 03-retry-start | typescript | false | 1 | false | 264 | 17.9 |
| 04-field-hint | junebug | false | 1 | false | 1362 | 185.6 |
| 04-field-hint | typescript | false | 1 | false | 494 | 50.0 |
| 05-add-field | junebug | false | 1 | false | 272 | 32.3 |
| 05-add-field | typescript | false | 1 | false | 508 | 67.5 |
| 06-fix-case | junebug | false | 1 | false | 352 | 36.5 |
| 06-fix-case | typescript | false | 1 | false | 644 | 89.9 |
| 07-list-filter | junebug | false | 1 | false | 268 | 37.6 |
| 07-list-filter | typescript | false | 1 | false | 588 | 70.7 |
| 08-effect-error | junebug | false | 1 | false | 322 | 43.8 |
| 08-effect-error | typescript | false | 1 | false | 582 | 51.6 |
| 09-when-list | junebug | false | 1 | false | 342 | 36.8 |
| 09-when-list | typescript | false | 1 | false | 412 | 37.6 |
| 10-email-pair | junebug | false | 1 | false | 1440 | 193.3 |
| 10-email-pair | typescript | false | 1 | false | 774 | 86.3 |

### DeepSeek 6.7B

| task | lang | pass@1 | retries | solved | tokens | seconds |
|---|---|---|---:|---|---:|---:|
| 01-status-sentence | junebug | false | 1 | false | 1688 | 211.9 |
| 01-status-sentence | typescript | false | 1 | false | 998 | 104.6 |
| 02-catalog-book | junebug | false | 1 | false | 1664 | 199.7 |
| 02-catalog-book | typescript | false | 1 | false | 1208 | 154.5 |
| 03-retry-start | junebug | false | 1 | false | 1769 | 196.0 |
| 03-retry-start | typescript | false | 1 | false | 576 | 48.6 |
| 04-field-hint | junebug | false | 1 | false | 1649 | 192.2 |
| 04-field-hint | typescript | false | 1 | false | 798 | 65.2 |
| 05-add-field | junebug | false | 1 | false | 596 | 78.0 |
| 05-add-field | typescript | false | 1 | false | 860 | 105.2 |
| 06-fix-case | junebug | false | 1 | false | 628 | 64.1 |
| 06-fix-case | typescript | false | 1 | false | 946 | 99.8 |
| 07-list-filter | junebug | false | 1 | false | 547 | 68.8 |
| 07-list-filter | typescript | false | 1 | false | 878 | 80.0 |
| 08-effect-error | junebug | false | 1 | false | 683 | 128.7 |
| 08-effect-error | typescript | false | 1 | false | 1064 | 123.5 |
| 09-when-list | junebug | false | 1 | false | 726 | 85.4 |
| 09-when-list | typescript | false | 1 | false | 907 | 108.6 |
| 10-email-pair | junebug | false | 1 | false | 1736 | 206.1 |
| 10-email-pair | typescript | false | 1 | false | 1217 | 121.5 |

## Candidate buggies

Not applied. Grammar sources and `SPEC` were not edited.

1. `hinting` is the one closed-dictionary word that stays two tokens on Qwen 7B and Llama 3 8B inside these programs. The extra piece costs about 1–2 bits. A one-token spelling is a vocabulary change. It is a small part of a ~1000-bit screen.
2. Chasing DeepSeek's remaining splits (`ignoring`, `scrolling`, `selects`, `tapping`, `submits`, `retries`) would be a vocabulary change aimed at one tokenizer. The second piece is nearly free on that model, except `hinting`.
3. No grammar change is recommended from the forced-token measurement. About half of the junebug lexer tokens are already forced. The expensive model tokens are names and nouns the grammar is right to leave open.

## What did not run

- No GPU, so no GPU quant and no sglang or vllm server.
- Q8 of the 7B–8B study models. Q6_K is what was scored.
- DeepSeek-Coder-V2.
- xgrammar. The import failed. It is not installed.
- llama.cpp `--grammar-file` did not constrain a junebug program. It aborted on the exported token grammar. A one-line control grammar on the same binary did run.
- The noun rename on the 7B, 8B, and 6.7B. The only rename measurement is the 0.5B pilot.
- Llama 3 speculative decoding. The draft vocab was rejected, and the 96 tokens are ordinary decoding.
- A finished program from the decoding caps. Grammar samples stop at 160 tokens, before the view header. Unconstrained samples stop at 200, still incomplete. Time to a complete program was not measured.
- Time to first token on the speculative rows. Those server timings do not include it.
