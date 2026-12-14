# Strict prose only

June, 2026-12-14: "It's more about being able to describe everything like a book. Business and non engineers don't need to go low level so whenever we need technical implement we can use the highest level word to describe it in junebug and the implementation lives in the adapter."

A `.jb` reads like a book. Whenever something technical is needed, the author uses the highest-level English word for it, and the adapter implements it.

June, the same day: "We don't want every possible thing in the language."

The core vocabulary stays small. A new word is coined and bound to an adapter export. The core does not gain a phrase for it.

A `.jb` file is domain language and business logic written as English sentences from the closed vocabulary. The host owns UI and event wiring. The parser and type checker reject code syntax in a source file and name the English sentence to write instead. Core syntax stays internal text that the English lowerer reprints. IR and codegen stay as they are. Host ABI 2.0 stays as it is for the action rule in JCP-0015.

This plan is the checklist. It does not change the compiler. JCP-0015 is **Proposed**. June has not accepted it, and this branch does not fold it into `SPEC.md` or `spec/SPEC.src.md`.

Ground truth is `main` at `a3bff097`. `changes/` on that commit stops at JCP-0012. Reserved numbers are listed in `changes/RESERVED.md`. JCP-0013 is click order. JCP-0014 is PR #56, Proposed. This proposal is JCP-0015. JCP-0024 is domain types. JCP-0025 is adapter words. JCP-0026 is coining, for a type or an operation. None is drafted. All three sit after the JB1006 flip. The previous revision put JCP-0024, including coining, at step 8. Coining is now step 13, and domain types are step 15. June has not confirmed that split. Pattern numbers below are JCP-0010's. JCP-0014 would copy them into SPEC §5.6. This plan does not require that acceptance.

## What the core parser accepts today

`grammar/syntax.ebnf` is the core grammar. `tools/checker/src/parse.rs` accepts it. `is_controlled` (`english_body.rs:2180`) reads only the first code line. A capital first word is English, and the lowerer reprints core text (`english.rs:2`, `english_body.rs:2215`). A lowercase first word is core syntax (`parse.rs:62` via `tools/ir/src/lower.rs:61`).

The fold checks every sentence. A sentence whose first word is not a stem in `STEMS` (`english.rs:544`) is JB1006, including a later line. `1 is 1` is JB1006 when the file opens with `Say`.

| Core form | Where it is accepted | English sentence |
|---|---|---|
| `let name be expr` and `let name: Type be expr` | `syntax.ebnf:16`, `parse.rs:350` | `Remember name as expr.` (JCP-0010 pattern 10). The value supplies the type. |
| `to name(params) gives Type` and `where` | `syntax.ebnf:20`, `parse.rs:365` | `To verb, given name as type, answer with type:` (JCP-0010 pattern 13). `parse_params` already takes `and` for a second parameter (`english_body.rs:448`). A second argument at the call is not a planned sentence. See the gap table, JCP-0016. A `where` bound is not a planned sentence. See JCP-0023. |
| `type Name has`, `type Name is one of`, `protocol` | `syntax.ebnf:26`, `syntax.ebnf:37`, `parse.rs:450`, `parse.rs:500` | JCP-0010 patterns 14, 15, and 16. |
| `use path`, `export`, `test "…"` | `syntax.ebnf:13`, `syntax.ebnf:41`, `parse.rs:306`, `parse.rs:334`, `parse.rs:581` | `use` and `export` are not a planned sentence. See the gap table, JCP-0020. A test sentence is not a core phrase. Example 07 stays a core fixture. |
| `if`, `else`, `if then else` | `syntax.ebnf:48`, `syntax.ebnf:59`, `parse.rs:630` | `If condition, sentence.` and `Otherwise`. A value is `expr when condition, and expr otherwise`. |
| `match` and `pattern =>` | `syntax.ebnf:51`, `parse.rs:714` | `Look at expr.` then `When it is case, sentence.` |
| `for each` | `syntax.ebnf:47`, `parse.rs:668` | `For each name in expr:` (JCP-0010 pattern 11). |
| `guard expr else expr` | `syntax.ebnf:46`, `parse.rs:655` | `If condition, answer expr.` or `Stop, because expr.` |
| `fail expr` | `syntax.ebnf:58` | `Stop, because expr.` (JCP-0010 pattern 20). |
| `try expr` | `syntax.ebnf:70`, `parse.rs:1137` | `the result of verb applied to expr`. |
| `f(x)` and `f(x, y)` | `syntax.ebnf:72`, `parse.rs:1160` | `verb of expr` is one argument (`english_body.rs:1139`). Two arguments are not a planned sentence. See the gap table, JCP-0016. |
| `x.field` | `parse.rs:1150` | `the field of expr`. |
| `xs[i]` | `parse.rs:1173` | `item n of expr`. |
| `x with (f: e)` | `parse.rs:1183` | `expr with the field changed to expr`. |
| `+` `-` `*` `/` and unary `-` | `syntax.ebnf:67`, `parse.rs:1076`, `parse.rs:1114` | `plus`, `minus`, `times`, `divided by`, and a leading `minus`. |
| `<` `<=` `>` `>=` | `syntax.ebnf:65`, `parse.rs:1057` | `is less than`, `is at most`, `is more than`, `is at least`. |
| `x => e` and `(x, y) => e` | `syntax.ebnf:75`, `parse.rs:1249` | A `From` step (`Write each`, `Keep each`) or `applied one by one`. A total is a coined word, not a new core phrase. |
| `[1, 2]` and `[]` | `syntax.ebnf:82`, `parse.rs:1333` | `the list of 1, and 2` already exists. An empty list is not a new core phrase. The phrase `an empty list of` is listed (`english.rs:83`) and has no parse arm. `an empty table` does (`english_body.rs:1060`). |
| `true` and `false` | `parse.rs:1307` | `yes` and `no`. |
| `(expr)` grouping | `syntax.ebnf:80` | Phrase order. The longer phrase wins. No grouping sentence. |

Brace blocks are not in the grammar. `{` outside a quote is an unexpected character (`lex.rs:258`) and JB0001 (`parse.rs:126`). Inside quotes, `{` starts interpolation (`lexical.ebnf:15`).

These tokens already fail, and the hint names a core spelling. Strict mode must not keep that hint.

| Token | Code today | Hint today | English hint |
|---|---|---|---|
| `==` `!=` `&&` `\|\|` `!` `%` `??` `->` `=` `?` | JB0002 (`parse.rs:95`) | `` `is` ``, `` `be` ``, `` `let` ``, and the other core words | the phrase inside a sentence, such as `count is 1` or `Remember count as 1.` |
| `var` `return` `fn` `class` `import` `null` and the rest of that table | JB1003, JB1004, JB1005 (`parse.rs:138`) | `let`, `guard`, `to`, `use`, `nothing` | the English sentence in the table above |

`is`, `and`, `or`, `not`, and `mod` are legal inside an English sentence. The same words in a core shape, such as `1 is 1`, are JB1006.

## Error codes

`docs/reference/errors.md` lists JB1001 through JB1005 and then JB2001. Nothing in the repo uses JB1006 or JB1007.

**JB1006** is the one code for code syntax in a source file. The hint names the replacement sentence.

```text
JB1006: `count + 1` is code syntax. Write `count plus 1`.
```

One code, one hint per construct. The failure is one fact. The file used core syntax. A code per construct would add a dozen numbers for that one fact. JB0002 and JB1005 stay on the internal core parser, where they still hint core spellings. A user file hits JB1006 first.

**JB1007** is the one code for an English name that is not bound, and for a package entry the key function rejects. The hint quotes the nearest export, or the sentence that would bind the name.

```text
JB1007: the vocabulary package does not declare "incremint". The nearest name is "increment".
JB1007: this button has no English action name. Write `Call the action increment`.
```

The keys are `incremint` and `increment`. The distance is 1. `Navier Stokes` and `Navier-Stokes` are one key, so that pair is a hit when the two spellings are compared.

One code for both messages. A missing action name and an unknown export are the same missing export. The check runs when `jb check` reads the vocabulary package, not at link time. The link trap `unknown action` (`docs/abi/v1-freeze.md:83`) stays for a host that sends a symbol the module does not declare.

A near miss is one suggestion. The distance is Levenshtein at most 1 on the key. That is JCP-0010's cap for a name (`changes/JCP-0010.md:225`, `changes/JCP-0010.md:258`). The sentence-frame cap of 2 does not apply. A tie goes to the lesser key in unsigned byte order. The message quotes the export's `english` field, not the key.

## Where the check sits

Two entries read a user file today.

`jb build` reaches `parse` through `tools/ir/src/lower.rs:61`. A capital first word selects English (`english_body.rs:2180`). `lower_source` reprints core text (`english_body.rs:2215`), and `parse_legacy` parses that string. A lowercase first word skips the lowerer and is core syntax. The conformance runner imports the same `parse` (`tools/conformance/src/main.rs`).

`jb check` and `jb fmt` call `jb_fmt::analyze`. An English file stops in `sentence_report` (`tools/fmt/src/analyze.rs:152`) and never lowers. A core file goes to `total::analyze` (`analyze.rs:1504`). Profile rules are a third entry, `check::check` (`check.rs:541`). `jb-check core` calls `core_check` (`main.rs:67`).

The implementation sequence splits `parse` into `parse_user` and `parse_core` before JB1006 exists. `parse_core` keeps today's behavior for the conformance corpus, `jb-check core`, and tool fixtures. `parse_user` is the path for a source file. That split is a behavior-preserving PR. JB1006 lands only on `parse_user`, in its own last commit.

## Spelling in a source file

This spelling is a working draft, pending June. Archy's review of #58 recommended it. June has not accepted it.

A name is one or more ASCII words (`lexical.ebnf:6-10`). A hyphen U+002D with an ASCII letter on each side, and no space on either side, joins those words into one name. `Navier-Stokes` is one name. The join is on `parse_user` only. `parse_core` still treats `a-b` as subtraction (`syntax.ebnf:67`).

`count - 1` keeps the minus token (`lexical.ebnf:30`) and is JB1006, with the hint `count minus 1`. `x-1` has a digit beside the hyphen, so it stays minus and is JB1006. A token that is only digits is an `INT` (`lexical.ebnf:12`), so it is not a name word. Digits may follow a letter inside one word, as in `area51` and `Covid19`. A hyphen beside a digit stays minus, so `Covid-19`, `F-16`, and `R2-D2` are not one source name. When the vocabulary package has the key `covid19`, the JB1006 hint for source `Covid-19` suggests `Covid19`. The display field uses that same spelling. A display name the source cannot spell is rejected by the key function below. That rejection does not depend on this draft.

`count-step`, when `count` and `step` are names already defined, joins into one unknown name. The hint is `count minus step`.

An accent, an apostrophe, or any other non-ASCII letter in the source stays JB0001. The lexer has no token for them today. The display spelling, including accents, lives only in the package `english` field. The source writes `Naive`. The field may say `Naïve`.

Full Unicode in the source is a separate lexer proposal. It is not this draft.

## The match key

The key is specified as one function in JCP-0015. It is Unicode 16.0.0 NFKC, then full case fold (statuses C and F), then NFD, then drop category Mn, then the punctuation rules there. A combining accent matches the base letter. `ø`, `ł`, `æ`, `đ`, and dotless `ı` do not decompose, so they are rejected. On every accepted string, `key(key(s))` equals `key(s)`. An accepted word matches `[a-z][a-z0-9]*`, and the first word is not an article, so those checks leave the string unchanged. An empty result is JB1007.

Digits `0-9` may follow a letter inside a word. After the words are split, any word that does not match `[a-z][a-z0-9]*` is rejected. `area51` stays `area51`. `3D Model` is rejected, because `3d` starts with a digit. `Covid-19` is rejected the same way, because its words are `covid` and `19`. This check is part of the key function, so it holds even if June rejects the spelling draft. A period, comma, slash, or parenthesis is rejected earlier. The package entry that contains it is JB1007. The compiler does not delete it and does not turn it into a space.

Only a leading article is dropped, once. That matches JCP-0010 (`changes/JCP-0010.md:27`). `the count` becomes `count`. `count the` stays `count the`. If the first remaining word is still `a`, `an`, or `the`, the key is rejected. `the the hague` and `a an` are JB1007. `The A-Team` is rejected too, because the remaining first word is `a`. That is a known limit. `The` alone is an empty key and is JB1007. An accepted key does not start with an article, so the drop does not fire again. A name in the `.jb` whose key is rejected is JB1007 at that name. `Call the action the the hague.` is JB1007 on `the the hague`.

The compiler does not derive `symbol` from the key. Deriving it would recreate `addStepToCount`.

## The vocabulary package

`jb check`, `jb fmt`, `jb build`, and `jb-lsp` read one vocabulary package. `junebug.toml` names it under `[vocabulary]`. The tools find `junebug.toml` by walking parent directories from the source file. An LSP document uses the same walk from the document path. `junebug.lock` stores the sha-256 of that package, the same way §12.3 already records a sha-256 per dependency (`spec/SPEC.src.md:583`). A hash that disagrees is JB4005 in ci mode, the mode §12.3 already names. This proposal does not add a second code for a mismatch outside ci mode.

```json
{
  "schema": 1,
  "name": "counter",
  "version": "0.1.0",
  "exports": [
    { "english": "increment", "kind": "action", "symbol": "increment" }
  ]
}
```

`schema` is 1. Any other schema is JB1007 on the file. `name` and `version` identify the vocabulary package. An action `symbol` is an `LNAME` (`lexical.ebnf:6`). Any other symbol is JB1007 on that entry.

No `[vocabulary]` entry in `junebug.toml` means the export list is empty. A program that defines every name, as examples 01 through 06 do, checks against that empty list. This sentence is the only statement of that default.

A host test checks both directions against each dispatch table the host ships. Every action `symbol` in the vocabulary package is a dispatch entry, and every dispatch entry is an action `symbol`. The site table is `site/src/host/event.ts`. The test generates the symbols from the table and fails CI when either side has a name the other lacks. That test is step 9. Three copies of an action name exist until then. The dispatch table, the vocabulary package, and the lowered `Action` case. The lowerer prints `symbol`, so the case matches the package by construction. The test matches the package to the table in both directions.

## Collisions

JB1007 reports both locations. The checker does not pick a winner. This JCP's exports are actions. JCP-0024 is a domain type. JCP-0026 is coining. Neither is drafted here.

| Collision | Where JB1007 points |
|---|---|
| The same key twice in the package | both exports |
| The key equals a name the file defines | the export and the definition. Both sides use `key()`. The file does not silently win. Shadowing stays forbidden (`conformance/shadow/`). |
| The key equals a sentence stem | Dormant until JCP-0024 or JCP-0026. Stems are `STEMS` in `english.rs:544`. |
| The key equals a keyword or a phrase | Dormant until JCP-0024 or JCP-0026. Keywords and phrases are `lexical.ebnf:25-29`. |
| The key equals a prelude name | Dormant until JCP-0024 or JCP-0026. Prelude names are SPEC §14.2, including `print`, `panic`, and `expect`. |

The package is one file. A second path is not read. Actions are the only kind in this JCP, and an action name appears only after `Call the action`, so the stem, keyword, phrase, and prelude rows cannot fire. They stay in the table as dormant. `start`, `stop`, `load`, `change`, `test`, `print`, `panic`, and `expect` stay legal action names. This JCP checks duplicate keys and names the file defines, using `key()`.

Word order matters. `stokes navier` does not match `navier stokes`. The function does not stem and does not singularize.

## English names

June, 2026-12-14: "Use the actual english name for things like say navier stoks and then the adapter would solve that as an exported type."

That settles action names. The author writes the English name. The lowerer does not invent `addStepToCount`. The generated scheme is `click_name` (`english_body.rs:1788`) and, in JCP-0010's desugar, action words joined by `_`. Both are superseded when this JCP is accepted. This branch does not edit the accepted spec.

A domain type such as Navier-Stokes is not an export in this JCP. June decided that on 2026-12-14. The runtime form is decided in JCP-0024. An opaque host handle is Archy's recommendation, not June's decision. This plan does not draft that JCP. The action sentence below is in this JCP.

`Call the action` does not parse today.

```text
Call the action increment.
```

It follows the click it names. The counter that the site shows becomes:

```text
Counter screen.
Start with the count at 0.
Start with the step at 1.
Show a "plus" button. When clicked, add the step to the count. Call the action increment.
Show a "minus" button. When clicked, subtract the step from the count. Call the action decrement.
Show a "reset" button. When clicked, change the count to 0. Call the action reset.
```

The other sentences match forms the lowerer already accepts, including `the` before a field name (`english_body.rs:512`). The package symbols are `increment`, `decrement`, and `reset`. Those are the strings `site/src/host/event.ts` already sends. Dan does not rename them for this rewrite. Reset restores `count` only. `step` stays 1 on every reachable state. Restoring both fields waits on the click block, JCP-0013.

A type the file defines still lowers through `pascal` (`english.rs:347`, `english_body.rs:824`). That name is internal.

`jb_event` still carries the raw case name (`docs/abi/v1-freeze.md:77`). For an action, that name is the package `symbol`. `jb_state` is unchanged. This action rule adds no wasm import and no wasm export.

## Migration

Read on `a3bff097`, then typechecked with `jb_check::total::analyze`.

Examples 01 through 06 are already English. The first code word of each file is `Say`, `A`, `An`, or `Remember`. `lower_source` reprints 03 to core text with `let area be 3.14159 * radius * radius`. Analyze reports no errors for 01, 02, 05, and 06. It reports JB2005 on `radius` and `width` in 03, and JB2018 plus JB2005 in 04, because that pass does not treat a derived field's sibling as in scope. The prior audit on this commit reported codegen IR for all six. This docs change did not re-run codegen. Step 2 below fixes that scope before any claim that 01 through 06 typecheck in `jb check`.

Examples 07 through 10 are core syntax. Three of them fail this type pass as core text. 07 reports JB2003 at line 9, `these operands do not have this operator`, on the `reduce` and `asFloat` line. 08 typechecks per file and has no loaded module, so `use shapes.geometry` cannot see `geometry`. 09 `main.jb` reports JB2005 at line 35, `unknown name todo`. `store.jb` reports no errors. 10 reports JB2019 at line 15, `` `or else` needs an or-type on the left ``. `If the email is not nothing` is JCP-0010 pattern 12. SPEC §8.11 (`spec/SPEC.src.md:421`) already requires narrowing on a member path, and this pass has none. That is a checker fix against the current spec, not a new sentence. The small-core rule does not port these files form by form. They stay core through the flip. Later rewrites use a coined word or an adapter word.

`site/demos/counter-store.jb` is the core store the site shows. The rewrite is the screen above. `site/demos/pq-browser.jb` is `cryptoProve()` and `print`. It is a host self-test. It leaves the domain demos. See open question 2.

`examples/violations/` is eight core files, including the `.fixed` companions. They test rejections (JB1002, JB2011, JB2012, nested `if`, derive-don't-store). Those rules stay on `parse_core`. New strict negatives, one file per construct, expect JB1006 and the English hint. A user file that says `sum be sum + price` is JB1006. It does not reach JB1002.

### Corpus

Measured on this branch. This PR adds no `.jb` file. 234 files end in `.jb`. 27 have an ASCII capital as the first code word, which is `is_controlled`. 202 have a first code word that is not an ASCII capital. 5 have no code word. The empty soak files are `tools/fuzz/corpus/soak/whitespace.jb`, `comment.jb`, and `empty.jb`. `tools/fuzz/corpus/parser/unterminated.jb` starts with a quote. `tools/fuzz/corpus/parser/deep.jb` starts with `(`. `tools/fuzz/corpus/soak/bom.jb` is in the 202. Its first word is `to` after the BOM.

The 202, by directory:

| Directory | Core files |
|---|---|
| `conformance/` | 86 |
| `spikes/` | 46 |
| `tools/fuzz/` | 22 |
| `examples/` | 14 |
| `study/` | 12 |
| `tools/ir/` | 11 |
| `hosts/stress/` | 4 |
| `hosts/web/` | 2 |
| `site/demos/` | 2 |
| `tools/pkg/` | 2 |
| `tools/codegen/` | 1 |

The 14 examples are `07-tests/stats.jb`, both files of `08-modules`, both files of `09-store`, `10-narrowing/main.jb`, and the eight files under `examples/violations/`.

## Vocabulary gaps

None of these gaps brings core syntax back. The numbers stay in `changes/RESERVED.md`. A core phrase is kept only when nearly every domain needs it. None of JCP-0016 through JCP-0023 meet that bar, so none stay class (a). JCP-0013 and JCP-0014 are unchanged. Examples 07 through 10 stay core fixtures until after the JB1006 flip.

Former (a) rows, and why they are not core:

- 0017, a total. A hello, a screen, and a contact do not sum a list. Coin the word.
- 0018, a decimal. Not every domain converts a count. Coin the word.
- 0019, tests. Not every domain writes a check. Example 07 stays a core fixture.
- 0021, lists, including `the tasks that are not done`. Not every domain filters a list. `the list of` already exists and stays. The filter phrase is a coined word, not a core phrase.

| Gap | What 07 through 10 need now | Class | Recommendation | June's call |
|---|---|---|---|---|
| 0016, several arguments | 07 `clamp(value, low, high)`. 08 `distance(start, end)`. | Not core. An adapter word. | Reword the sentence. Do not add a second argument. The home of the word is JCP-0025. | Yes. Where that word lives. |
| 0017, a sum | 07 `values.reduce` with a lambda. | Not core. Was (a). | Coin `total`. Do not add `reduce` or a lambda. | No |
| 0018, a conversion | 07 `values.count.asFloat`. 08 `.fixed(1)`. | Not core. Was (a) for the decimal. | Coin the word. Do not add a conversion phrase. | Yes, on one decimal place, and on JCP-0025. |
| 0019, tests | 07 `test` and `expect`. | Not core. Was (a). | Example 07 stays a core fixture. | Yes. A business test sentence would override the small-core rule. |
| 0020, modules | 08 `use`, `export`, `geometry.Point`. | Not core. | One file. Shared words live in the vocabulary package. | Yes, on a chapter sentence later. |
| 0021, lists | 07 `mean([])`. 09 `[]`, append, `filter`, `map`. | Not core. Was (a) for empty, added, and `the tasks that are not done`. | Do not add those phrases. Coin the word the domain needs. | Yes, if June wants a general filter after all. |
| 0022, square root | 08 `.squareRoot` inside `distance`. | Not core. | Name the distance. The home of that word is JCP-0025. | Yes. Where that word lives. |
| 0023, a generic store | 09 `Store of S and A`, `where`, `rewound`. | Not core. | Do not add a generic store. ABI 2.0 has no restore (`docs/abi/v1-freeze.md`). The host cannot put an old state back. If the example still undoes, the program remembers its own past. | Yes, on whether example 09 keeps undo. |

`a group of` is in the phrase list (`english.rs:93`) and `parse_type_atom` does not match it. It is not a new core phrase, and it is not required by examples 07 through 10.

## PR sequence

#55 and #56 land first, in either order. #55 is the English lowering fix for `To` answer types, `Say` of a non-text value, and loud failures for a screen, a title, and a click used in the wrong place. The task records it as approved and waiting on June to merge. GitHub still showed it as a draft, and the review list was empty, when the first draft of this plan was written. #56 is JCP-0014, Proposed. This plan does not redo either PR. This branch does not edit those branches.

On merge, keep all three CHANGELOG headings, newest first. `## 2026-12-14: JCP-0015 proposed`, then `## 2026-12-13: JCP-0014 proposed`, then `## 2026-12-13: English lowering`, then `## 2026-12-13: JCP-0012`.

This branch is the plan, JCP-0015, the reservation list, the CHANGELOG note, and one shared ignore list. `jb-docs` treats `docs/plans/` as hand-written, the same way it treats `docs/adr/`. The list lives in `tools/docs/src/check.rs`. `tools/docs/src/site.rs` calls that function, so `jb-docs generate` does not delete the plan. Its gates are `python3 tools/build_spec.py --check`, `jb-docs check`, and `cargo test -p jb-docs` because the ignore list is Rust. The docs check should show the 8 known problems and no new one.

After June accepts JCP-0015, each implementation PR ends green on `cargo test --manifest-path tools/Cargo.toml`, `jb-conformance`, `hosts/verify-all.sh`, `tools/fuzz/run-soak.sh`, and `jb-docs check`. Question 1 is open. The recommendation is no opt-in flag, with JB1006 as the last commit.

The small-core rule keeps no new phrase from JCP-0016 through JCP-0023. Archy's sequence left a step for those phrases. That step is empty, so migrate is step 8.

1. Issue #57. The conformance runner asserts code, line, and column. Today it reads only `-- expect: CODE` (`tools/conformance/src/main.rs`). The same PR adds a sidecar for a vocabulary package next to a fixture. Test: an existing negative still passes, and one fixture fails when the column is wrong.
2. Derived-field sibling scope, so a `let` in the same record sees its sibling. Regression tests on examples 03 and 04. After this PR, `total::analyze` reports no JB2005 on `radius` or `width`, and no JB2018 on example 04. The files stay byte-stable.
3. Member-path narrowing, which SPEC §8.11 already requires. Regression test on example 10. The file stays byte-stable. `total::analyze` no longer reports JB2019 at line 15 for a narrowed member path.
4. Split `parse` into `parse_user` and `parse_core`. Route the conformance runner, `jb-check core`, and the tool fixtures to `parse_core`. No diagnostic changes. Test: a scan of all 234 `.jb` files reports the same codes as before the split.
5. `jb check` typechecks lowered prose through `parse_user`. Tests: examples 01 through 06 are clean, and one prose negative per JB200x asserts code, line, and column. Core fixtures still go through `parse_core`.
6. Vocabulary-package parse, the key function, the collision table, JB1007 for a bad entry or an unknown name, and parsing `Call the action`. Unit tests: the sentence after a click lowers to the package symbol, and the same sentence in any other position is a diagnostic. A property test checks `key(key(s))` equals `key(s)` on accepted strings, and it rejects `the the hague`, `a an`, and `3D Model`. Conformance asserts positions. A button with no `Call the action` is still accepted. `hosts/web/counter.jb` has that shape today.
7. The hyphen join, only if June accepts the spelling draft. The change is on `parse_user`. `parse_core` still treats `a-b` as subtraction. Tests: `Navier-Stokes` is one name, `count - 1` and `x-1` are JB1006, `count-step` hints `count minus step` when both halves are defined names, and source `Covid-19` hints `Covid19` when the package has the key `covid19`. If June rejects the draft, this step is skipped.
8. `jb migrate`. It does not exist. `tools/cli/src/main.rs` dispatches `check`, `fmt`, and `build`. This PR adds the command. Golden before and after files cover each row of the JCP-0015 replacement table. A form with no core sentence gets a failing note that names JCP-0025 or JCP-0026. There is no second spelling and no alias window.
9. Dan's host PR. `hosts/web/counter.jb` gains `Call the action`. `hosts/web/verify.mjs` sends `increment` and `decrement` where it now sends `add1ToCount` (lines 395, 397, 410, 418, 425). The drift test compares the package symbols with `site/src/host/event.ts` in both directions. After that PR is green, a missing `Call the action` becomes JB1007.
10. Move `examples/violations/` and the other core fixtures onto `parse_core`. Examples 07 through 10 stay core for now. A checked-in scan lists every `.jb` file, its entry (`parse_user` or `parse_core`), and the expected outcome. CI fails when the list drifts from the tree. The 202-file table above is the baseline.
11. JB1006, alone, in one revertible commit. The scan shows zero JB1006 outside the `parse_core` corpus. `hosts/verify-all.sh` is already green from step 9, so this commit does not edit `counter.jb` or `verify.mjs`.

Nothing before the flip needs a type or a coined word. `f69a3a4` still put coining inside JCP-0024, after the rewrites. The rewrites need those words first, so coining leaves 0024. June has not confirmed that split.

12. JCP-0025, adapter words, after June accepts it. This plan does not draft it, and it does not pick option A or option B. See the adapter-words section. Examples 01 through 06 stay byte-stable. Examples 07 through 10 stay core. JB1006 is already on. Test: one word from the chosen option typechecks, and the suite stays green.
13. JCP-0026, coining, after June accepts it. This plan does not draft that JCP. The design is the next section. The same PR commits the package-hash writer as a test. Test: one request round-trips into the package, a duplicate key is JB1007, `jb check` reports `waiting on an engineer` and continues, and `jb build` refuses the file.
14. Rewrite examples 07 through 10 at book level, using words from steps 12 and 13. The old core text stays on `parse_core`. Test: the rewritten example typechecks, and the core form still parses.
15. JCP-0024, domain types only, after June accepts it. This plan does not draft that JCP. The runtime form is decided there. Test: an English name binds to that form, and the suite stays green.

## Coining a word

This is the design for step 13, JCP-0026. That JCP is not drafted. It covers an operation such as `total` and a type such as `cache`. JCP-0024 decides only the runtime form of a domain type.

June, 2026-12-14: "I want a way for the agent or human to bind a word to a exported type, say they create a new thing and the dictionary has no way to describe it."

June, the same day: "Could be engineering terms to that non engineers vibe coding don't know."

A coined word may be an engineering term such as `cache` or `retry`. The display name can be that term. Every entry carries a plain-English `meaning`.

The vocabulary package is the one source of truth. `Define` is not a program sentence. A human or an agent passes it to `jb words add`, or writes it in a words-request file that `jb check` never reads as a program.

```text
Define cache as "a store that keeps a recent answer"
```

The word after `Define` is `english`. The quoted text is `meaning`. A `.jb` that contains `Define` is JB1006. The hint is `run jb words add`. The core gains zero sentences. June pictured this as a sentence in the program. That change is open question 11.

`jb words add` and `jb words bind <key> <symbol>` are the writers. `jb words add` runs `key()` on `english` and refuses a key the active collision rows reject. Each write sorts object keys, sorts exports by key, and uses separators comma and colon, UTF-8, with no trailing newline. The write is a package diff, and `junebug.lock` stores the new sha-256. The code-phase PR for step 13 commits that writer as a test. Two writes of one request hash equal. An earlier throwaway of one package, with that meaning and status `coined`, hashed to `dd5bffbdab26987221227b73ada4a6edbbcfab73d6ba376d9011fecd78c95ad3`. This docs PR does not add the test.

Status is `coined`, `bound`, or `deprecated`. Any other value is JB1007 on the entry.

`english` is the display name. `meaning` is required. It is valid when the trimmed text is not empty, it is at most 140 characters, and `tokens(meaning)` is not only the words of the key. `cache`, `the cache`, and `cache cache` fail that last check. `a store that keeps a recent answer` passes. A bad meaning is JB1007 on the entry.

```text
JB1007: "cache" needs a plain-English meaning.
JB1007: the meaning of "cache" is longer than 140 characters.
JB1007: the meaning of "cache" only repeats the word.
```

While the status is `coined`, `jb words add` may replace `meaning` on that key. `jb words bind <key> <symbol>` sets the symbol and sets the status to `bound`.

A package version is published when a `junebug.lock` pins its sha-256. Those bytes do not change. Immutability holds for that version, not for the word forever. Once the word is `bound`, a meaning change bumps the package version and appends the old meaning to `meanings` on the same key. That list only grows. A rename sets the old status to `deprecated` and sets `deprecated` to the new key. The old key stays. Hover and `jb words find` show the new key.

`jb check` keeps going when it meets a `coined` word. The word is an opaque placeholder, and the rest of the file is still checked. One diagnostic per coined word.

```text
JB1007: "cache" is waiting on an engineer.
```

`jb build` refuses that file. CI refuses it too.

A `bound` word is checked against the JCP-0025 option June picks. Under option A, `parse_core` of the package library defines the symbol. Under option B, the adapter exports it, and the drift test checks both directions. A missing definition is JB1007. A `coined` entry has no symbol, so neither check applies to it yet.

`Define` is not in the `.jb`, so the coined word is not a name the file defines. A duplicate key is still JB1007.

`jb words find` does not call `key()`. `key()` rejects punctuation, a digit-led word, and a doubled article, and a search query may contain all three. `tokens(s)` uses Unicode 16.0.0. It applies NFKC, then the full case fold, then NFD, then drops `Mn`. It splits on every character outside `[a-z0-9]`. It drops empty pieces. It drops these words and no others: `a`, `an`, `the`, `and`, `or`, `of`, `to`, `for`, `from`, `in`, `on`, `with`, `as`, `is`, `are`, `be`, `that`, `this`, `it`. It never rejects. The score is the count of distinct query tokens that appear in the meaning tokens. Score 0 is dropped. The order is the score descending, then the lesser key in unsigned byte order. The command prints the first 5.

On coining, the diagnostic makes one suggestion. A key at Levenshtein distance at most 1 wins, and a tie takes the lesser key. If there is no key miss, and a `tokens()` overlap scores at least 2, the highest score wins, with the same tie-break.

LSP hover shows `english` and `meaning`. No model is called. A model suggestion is outside the compiler.

Whether a coined word needs review before the shared package is open question 9. The recommendation is that an owner signs, an agent never signs alone, and `CODEOWNERS` on the package file enforces it.

## Adapter words

JCP-0025 is how a `.jb` calls a word the core does not define, such as `the distance from the start to the end`. This plan does not draft it and does not pick. June decides.

Option A. A word library inside the vocabulary package. Engineers write it in core, and `parse_core` checks it. It is the same on every host. It needs no ABI change, and it keeps SPEC §14.8. The cost is that a host cannot supply a private behavior for that word.

Option B. A host-implemented function. The guest calls a new wasm import. That is an ABI change. Each host must match, or the same `.jb` can fail on one host and pass on another. That breaks SPEC §14.8 (`spec/SPEC.src.md:892`). The cost is the ABI bump. The gain is a word whose work truly belongs to the host, such as a screen or a device.

Calculations such as distance are a natural fit for option A. Things the host owns are a natural fit for option B. That split is a recommendation, not a decision.

## Open questions

1. **Open. Is strict the default?** Recommendation: yes. Step 11 removes core syntax from user files, and there is no opt-in flag. The other option is a flag that leaves core syntax legal in a user file. That flag would keep the dialect this proposal closes.
2. **Drop `pq-browser.jb` from the domain demos and label the wasm a host proof.** The file is a crypto self-test, and the vocabulary has no sentence for it.
3. **Settled by June on 2026-12-14.** The author writes the English action name. The vocabulary package supplies the symbol. See the English names section. This branch does not change JCP-0012 or the spec.
4. **Matched to the small-core rule.** Examples 07 through 10 stay domain logic and stay core fixtures through the flip. No row from 0016 through 0023 becomes a core phrase. A later rewrite uses a coined word or an adapter word. Hiding the files is not the recommendation.
5. **Click sentences run from top to bottom.** That is the order the lines are written. JCP-0013 owns the rule. The block is not lowered today (`english_body.rs:260`).
6. **Open. June has not answered the two questions carried from the #55 review.** PR #55 implements one side of each. That implementation is not a decision.
   - A `To` with effects and no `Answer`. Recommendation: the function returns `nothing`, so a procedure is a legal sentence. The other option is to keep JB2004, which is what the checker does today and what #55 implements. Returning `nothing` admits the screen's effect-only actions without a dummy answer. Keeping JB2004 forces every `To` to name a result, which matches the current spec and rejects a procedure that only mutates.
   - `Say yes.` Recommendation: print `true`. Bool description is already `true` or `false` (CHANGELOG, 0.3.0). The other option is to print `yes`. Printing `true` keeps one description for every bool. Printing `yes` matches the source word and makes the printed text differ from the description.
7. **Decided by June on 2026-12-14.** Domain types get their own JCP. JCP-0015 exports are `kind: action` only. The runtime form is decided in JCP-0024. This plan does not draft it. Its place after the flip is open question 10.
8. **Decided by June on 2026-12-14.** There is one vocabulary package. `junebug.toml` names it under `[vocabulary]`. `junebug.lock` pins its sha-256. Every host implements that package, so the same `.jb` checks the same way on web, Swift, and Kotlin. That keeps SPEC §14.8 (`spec/SPEC.src.md:892`).
9. **Open. Does a coined word need review before the shared package, and by whom?** Recommendation: an owner signs. An agent never signs alone. `CODEOWNERS` on the package file enforces it. One shared package is the point of question 8.
10. **Open. Two placements.** Where an adapter word lives is JCP-0025, with option A and option B and no pick. JCP-0024, JCP-0025, and JCP-0026 stay after the flip. June has not confirmed taking coining out of JCP-0024.
11. **Open. `Define` is not a program sentence.** June pictured a sentence in the `.jb`. This plan passes `Define cache as "a store that keeps a recent answer"` to `jb words add`. A `.jb` that contains `Define` is JB1006, and the hint is `run jb words add`. The core gains zero sentences. Recommendation: yes.
12. **Open. Six gaps stay out of the core unless June says otherwise.** The plan coins the word, or leaves the example as it is. Keeping any of these in the core is June's call.
    - 0016. Coin the word and put it in JCP-0025. A counted phrase in the core is June's call.
    - 0018. Coin the word. A decimal phrase in the core is June's call.
    - 0019. Leave example 07 a core fixture. A test sentence in the core is June's call.
    - 0020. Keep one file and the vocabulary package. A chapter sentence in the core is June's call.
    - 0021. Coin the word the domain needs. A filter phrase in the core is June's call.
    - 0023. Keep the history in the program. A store phrase in the core is June's call.

## Token cost

JCP-0010 measured examples 01 through 06 at 1313 to 1895 cl100k tokens, **+44%**. Strict mode makes that English the only source form, so it does not add a second copy of the program. The new sentence is `Call the action <name>.`, once per button. This docs change did not re-tokenize. The added cost is those short sentences, and camelCase identifiers leave the source. That last sentence is an inference, not a new measurement.
