# Reserved JCP numbers

JCP-0015 is **Proposed**. The numbers below are named there and in `docs/plans/strict-prose.md`. They are not accepted proposals. A later proposal takes the next free number after 0026, or it reuses a row here only after June rejects that row.

Rows 0016 through 0023 were reserved to port examples 07 through 10. June's book rule on 2026-12-14 redirected some of them. June's small-core rule the same day keeps none of them as a new core phrase. The old purpose stays in the cell. No number is freed, and none is deleted.

| Number | Held for |
|---|---|
| 0013 | Click order. Sentences under `When clicked:` run from top to bottom. |
| 0014 | PR #56. One pattern list. Proposed on its own branch. |
| 0015 | Strict prose, authored action names, and the vocabulary package. |
| 0016 | Was a call with more than one argument. The book rule says that form is technical. The small-core rule says it is not a core phrase. Held. The recommendation is to reword the sentence. The home of the word is JCP-0025. |
| 0017 | Was a core phrase, `the total of the values`. The small-core rule says a total is not in every domain, so this is not a core phrase. The number stays. Coin the word under JCP-0026. The `reduce` in example 07 is not a sentence. |
| 0018 | Was a core phrase, `the decimal of the count`. The small-core rule says a conversion is not in every domain, so this is not a core phrase. The number stays. Coin the word under JCP-0026. Display rounding is June's call. |
| 0019 | Was tests as book sentences. The small-core rule says a test is not in every domain, so this is not a core phrase. Example 07 stays a core fixture. June's call if a business test sentence should override that. |
| 0020 | Was modules (`use`, `export`, a dotted path). The book rule says that form is technical. The small-core rule agrees. Held, not a planned `use` sentence. One file, plus the vocabulary package. A chapter sentence is June's call. |
| 0021 | Was list phrases, including an empty list, an added item, and `the tasks that are not done`. The small-core rule says a filter is not in every domain, so those phrases are not core. `the list of` already exists and stays. `map`, `filter`, and `reduce` were already not this sentence. `a group of` is not a new core phrase. The number stays. |
| 0022 | Was square root. The book rule says example 08 names the distance. The small-core rule agrees. The number stays so it is not reused. It is not a planned sentence. The home of the distance word is JCP-0025. |
| 0023 | Was a generic store (`Store of S and A`, a `where` bound). The small-core rule says that is not a core phrase. ABI 2.0 has no restore, so the host cannot keep history or put an old state back. If example 09 still undoes, the program remembers its own past. The number stays. It is not a planned store sentence. Undo wording is June's call. |
| 0024 | Domain types. The runtime form is decided in this JCP. An opaque host handle is Archy's recommendation, not a decision. Coining left this row. It is JCP-0026. Step 15, after the 07 through 10 rewrites. The previous revision put this at step 8, and `f69a3a4` still kept coining here. June has not confirmed the split. June reserved this on 2026-12-14. Not drafted. |
| 0025 | Adapter words. How a `.jb` calls a word the core does not define, such as `the distance from the start to the end`. Not drafted. June's call. Option A is a word library inside the vocabulary package, written by engineers in core. Option B is a host function. The guest calls a new wasm import. That breaks SPEC §14.8 only when hosts differ. No commitment. Step 12, after the JB1006 flip. |
| 0026 | Coining, for an operation or a type. Status is `coined`, `bound`, or `deprecated`. Every entry needs a plain-English `meaning` besides the display name `english`. A coined word may be an engineering term such as `cache` or `retry`. `Define` is input to `jb words add`, not a program sentence. June has not confirmed that, because she pictured a sentence in the `.jb`. Step 13, after JCP-0025 and before the 07 through 10 rewrites. Not drafted. Held for that draft: rename `deprecated` to `replaced_by`, give `waiting on an engineer` an exit status or its own code, and name the words-request file, where it lives, and its format. |
