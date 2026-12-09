# junebug readability study, protocol v0.1 (not run)

status: design only. **no results exist and none are claimed.** materials are built and checked by `study/build_materials.py`. it checks that every junebug item parses and is formatter output, confirms each typescript twin prints the answer key, and writes a balanced assignment. it tests goal 1 of SPEC §1.2 (reads like a book). goal 2 (an agent moves quickly) has its own design in §9.

## 1. questions

- **rq1.** can experienced engineers who haven't learned a new language in years predict what a junebug program prints as accurately as the same program in typescript, on first contact?
- **rq2.** is it faster?
- **rq3.** where do readers misread junebug? the shadowing item s3 and the `or else` and `try` items are targeted at this.
- **rq4.** do the 0.1.1 additions (narrowing, §8.11, and the store, §14.5) read as well as the older constructs? the examples exist (SPEC §15.9, §15.10) but no study items are built for them yet.

## 2. hypotheses (pre-register before the first session)

- **h1, non-inferiority.** predict-the-output accuracy, junebug minus typescript, is greater than −10 percentage points.
- **h2.** median time to a correct answer is lower for junebug than for typescript.
- **h3, exploratory, retired.** on s3-shadow, a share of junebug readers mistake shadowing for mutation. it was meant to inform SPEC §17 q15. june settled q15 on 2026-12-09 (shadowing is the core error JB2012), and s3 is no longer a legal program. drop s3, or show it as a diagnostics-reading task. not decided.

## 3. participants

- **inclusion:** professional software engineers with 5 or more years of paid experience, daily use of typescript or javascript, and **no new programming language learned in the last 3 years**. screener question: "name the last language you learned well enough to ship code in, and the year." a year of 2023 or later excludes.
- **exclusion:** any prior exposure to junebug, quorum, hedy, inform 7 or elm. also excluded: anyone who works on this project.
- **n = 36.** this is a within-subject design with 12 items, 6 per form. for a paired effect of d = 0.5 at α = .05 and power .80, about 34 people are needed. 36 is even, so the 2-form rotation is balanced. pilot with 4 more people, whose data is not analyzed.
- **compensation:** a flat fee, not tied to performance.

## 4. materials

12 items in `study/items/`, each in two forms: `junebug.jb` and `ts.ts`, plus `answer.txt`.

| item | construct probed | lines (junebug) |
|---|---|---|
| s1-clamp | `guard … else` early exit | 7 |
| s2-defaults | maybe plus `or else` | 5 |
| s3-shadow | inner-block `let` shadows the outer name and never mutates it (trap item) | 6 |
| s4-shipping | `match` with literal, guard and wildcard arms, plus inline `if` | 13 |
| s5-scores | `filter` and `reduce` with lambdas | 5 |
| s6-ages | result type, `fail`, `or else fail`, `match ok/failed` | 14 |
| p2-config | SPEC §15.2 | 36 |
| p3-shapes | SPEC §15.3 | 27 |
| p4-eval | SPEC §15.4 | 39 |
| p5-counter | SPEC §15.5 | 27 |
| p6-words | SPEC §15.6 | 10 |
| p8-modules | SPEC §15.8 (two files, shown together) | 20 |

- **warm-up** (not scored): SPEC §15.1, shown in both forms.
- **cheat sheet:** one page, the same for every participant, listing every junebug keyword with a one-line example (SPEC §4.8). there is none for typescript. participants already know it, and this is the realistic comparison.
- **s3 caveat:** typescript can't shadow a `const` with itself in an inner block, so the typescript twin renames the inner binding. that leaks the answer. s3 is therefore excluded from h1 and h2, and its junebug trials (18) are analyzed on their own for h3.
- **display:** monospace 14 px, no syntax highlighting in any form (highlighting quality would confound the comparison), line numbers on.

## 5. design

- 2 forms (junebug, typescript), within subject. each participant sees each item exactly once, in one form, and sees 6 items in each form.
- forms alternate by `form = (item index + participant number) mod 2`. item order is shuffled per participant with a fixed seed (20261209). the full schedule is `study/assignments.csv`, 432 trials.
- the build script checks balance: 6 items per form per participant, and 18 participants per item per form.

## 6. procedure (about 60 minutes, one session, remote or in person)

1. consent and screener (5 min).
2. cheat sheet: 5 minutes to read. it stays visible for the whole session.
3. warm-up item, both forms, with the answer shown afterwards (5 min).
4. 12 scored trials (about 40 min). each trial runs:
   1. **timed reading.** the code appears. the participant presses "i understand it" when ready. reading time is recorded, with a cap of 4 minutes.
   2. **predict the output.** with the code still visible, the participant types the exact output. time from code onset to submit is recorded. one submission only.
   3. **confidence**, on a 1–5 scale.
   4. **two comprehension questions**, multiple choice, with the code hidden. per item, one asks about control flow ("which line decides …") and one about data ("what is the value of … after …"). the questions are written into `study/items/<item>/questions.md` during the pilot and frozen before the first scored session.
5. **spot the bug** (5 min, two items). a one-token change (an off-by-one or a swapped branch) in a junebug item and a typescript item, counterbalanced. the participant marks the line.
6. **exit survey** (5 min): raw nasa-tlx, which form they would rather review code in and why, and free text.

## 7. measures and scoring

- **accuracy:** an exact match of the output, after trimming trailing whitespace, is correct. a secondary partial-credit score counts the fraction of output lines that are correct and in position.
- **time to correct:** seconds from onset to a correct submit. incorrect trials are censored at the cap (survival analysis).
- **reading time,** confidence, comprehension questions correct (0–2), and bug-line hit.
- **error coding:** two coders who don't know the form label every wrong answer with one category: mutation assumed, maybe or result misread, match arm order, lambda scope, interpolation, or other. agreement is measured as cohen's κ, and disagreements are settled by discussion.

## 8. analysis (pre-registered)

- **h1:** a mixed-effects logistic regression, `correct ~ form + position + (1 | participant) + (1 | item)`. compute the junebug-minus-typescript difference on the probability scale with a 90% ci (one-sided non-inferiority at .05, margin −10 pp).
- **h2:** a cox model or log-normal accelerated failure-time model on time to correct, with participant and item frailties.
- **h3:** a count of "mutation assumed" errors on the 18 s3 junebug trials, with a binomial confidence interval. descriptive, no test.
- **exclusions:** trials with reading time under 3 s (a skipped trial) and participants with more than 3 skipped trials.
- **reporting:** every pre-registered test is reported, whatever the result. the raw trial table is published with participant ids removed.

## 9. agent arm (design only, not run)

goal 2 (SPEC §1.2) is about an agent's speed, which a human study can't measure. this arm can, and it is cheap. it is **not built and not run**: it needs a model and a harness, and june hasn't asked for either.

- **task.** 20 small programming tasks, each a description and a test file, such as "add a function that groups words by length" or "make this program print the average". tasks are written against the stdlib of SPEC §14 and checked against a reference solution in typescript and in junebug.
- **forms.** the agent writes junebug, and writes typescript. same tasks, same model, same budget. the junebug prompt includes the spec's cheat sheet and the typescript prompt includes nothing, as in §4.
- **loop.** the agent writes the solution, the toolchain checks it (junebug: parse and profile check, once a compiler exists. the typescript side: `tsc` and the tests), and any diagnostics go back as json lines (SPEC §11.4). the loop stops when the checks pass or after 6 rounds.
- **measures.** tokens out (the solution and every retry), tokens in (the diagnostics fed back), rounds until the checks pass (retries), the share of retries whose first diagnostic carried a mechanical fix, and the share of those fixes the agent applied unchanged.
- **hypotheses, to pre-register.** a1: junebug tasks pass with no more rounds than typescript. a2: total tokens out are lower for junebug. a3: at least half of the first-round diagnostics for junebug carry a span or line fix.
- **a threat.** models have seen far more typescript than junebug. a1 is therefore a hard test, and a miss would say more about training data than about the language. repeat with the junebug cheat sheet in both prompts if it misses.
- **what it can't say.** the grammar is parsed by a throwaway tool and there is no type checker, so the first run measures syntax and diagnostics, not type errors.

## 10. threats to validity

- **familiarity:** typescript is familiar and junebug isn't. this is deliberate, because first contact is what's being asked. a learning-curve follow-up is a later study.
- **item selection:** the worked programs were written by the language designer and may favor junebug. the 6 short items are small on purpose, and items are mixed across forms.
- **a twin isn't neutral:** typescript twins were written to be idiomatic, not minimal. a second reviewer should check each twin before the pilot.
- **the cheat sheet** favors junebug a little. the alternative, giving no help on first contact, measures guessing, not reading.

## 11. running it

```sh
.venv/bin/python study/build_materials.py   # rebuild and verify items, writes assignments.csv
```

present the trials with any survey tool that can show monospace code and time each page (for example psychopy or jspsych). the schedule to follow is `study/assignments.csv`.
