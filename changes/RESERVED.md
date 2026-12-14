# Reserved JCP numbers

JCP-0015 is **Proposed**. The numbers below are named there and in `docs/plans/strict-prose.md`. They are not accepted proposals. A later proposal takes the next free number after 0026, or it reuses a row here only after June rejects that row.

Rows 0016 through 0023 were reserved to port examples 07 through 10. June's book rule on 2026-12-14 redirected some of them. June's small-core rule the same day keeps none of them as a new core phrase. The old purpose stays in the cell. No number is freed, and none is deleted.

| Number | Held for |
|---|---|
| 0013 | Event order, and the verb chooses. June decided on 2026-12-14 that the core sentence is `When the viewer chooses [play]:`. A click, a tap, the Enter key, a remote button, and a voice command all count as choosing. The accessibility term is activate. Hover, long-press, and swipe are not core. They are coined words bound by an adapter, as in `When the viewer [swipes past] a [title]:`. Sentences under the event run from top to bottom. SPEC §5.6 pattern 5 still says `When clicked, action.` (`SPEC.md`). This row records the replacement. The spec line is not edited here. Not drafted. |
| 0014 | PR #56. One pattern list. Proposed on its own branch. |
| 0015 | Strict prose, authored action names, and the vocabulary package. |
| 0016 | Was a call with more than one argument. June decided on 2026-12-14 that this is a coined word, not a core phrase. The home is the JCP-0025 word library, option A. |
| 0017 | Was a core phrase, `the total of the values`. The small-core rule says a total is not in every domain, so this is not a core phrase. The number stays. Coin the word under JCP-0026. The `reduce` in example 07 is not a sentence. |
| 0018 | Was a core phrase, `the decimal of the count`. June decided on 2026-12-14 that this is a coined word, not a core phrase. |
| 0019 | Was tests as book sentences. June decided on 2026-12-14 that a test sentence is a coined word, not a core phrase. Example 07 stays a core fixture until the rewrite. |
| 0020 | Was modules (`use`, `export`, a dotted path). June decided on 2026-12-14 that a chapter sentence is a coined word, not a core phrase. One file, plus the vocabulary package. |
| 0021 | Was list phrases, including an empty list, an added item, and `the tasks that are not done`. June decided on 2026-12-14 that a filter is a coined word, not a core phrase. `the list of` already exists and stays. |
| 0022 | Was square root. The book rule says example 08 names the distance. The small-core rule agrees. The number stays so it is not reused. It is not a planned sentence. The home of the distance word is JCP-0025. |
| 0023 | Was a generic store (`Store of S and A`, a `where` bound). June decided on 2026-12-14 that a store phrase is a coined word, not a core phrase. ABI 2.0 has no restore. If example 09 still undoes, the program remembers its own past. |
| 0024 | Domain types. The runtime form is decided in this JCP. An opaque host handle is Archy's recommendation, not a decision. Coining left this row. It is JCP-0026. Step 15, after the 07 through 10 rewrites. The previous revision put this at step 8, and `f69a3a4` still kept coining here. Whether that split stays is open question 15. June reserved this on 2026-12-14. Not drafted. |
| 0025 | Adapter words. June decided on 2026-12-14 that this is option A, a word library inside the vocabulary package, written in core. No ABI change. It keeps SPEC §14.8. Not drafted. Step 12, after the JB1006 flip. |
| 0026 | Coining, for an operation or a type. Status is `coined`, `bound`, or `deprecated`. Every entry needs a plain-English `meaning` besides the display name `english`. A coined word is business language, such as `total views`. `cache` stays in the adapter. `jb words rename` uses the deprecated path. The field rename to `replaced_by` stays held. June decided on 2026-12-14 that `Define` goes only to `jb words add`, not into a program. Whether this row stays split from JCP-0024 is open question 15. Step 13, after JCP-0025 and before the 07 through 10 rewrites. Not drafted. Held for that draft: rename `deprecated` to `replaced_by`, give `waiting on an engineer` an exit status or its own code, and name the words-request file, where it lives, and its format. |
