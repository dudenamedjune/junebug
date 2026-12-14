# Strict prose only

June, 2026-12-14: "It's more about being able to describe everything like a book. Business and non engineers don't need to go low level so whenever we need technical implement we can use the highest level word to describe it in junebug and the implementation lives in the adapter."

A `.jb` reads like a book. Whenever something technical is needed, the author uses the highest-level English word for it, and the adapter implements it.

June, the same day: "We don't want every possible thing in the language."

The core vocabulary stays small. A new word is coined and bound to an adapter export. The core does not gain a phrase for it.

A `.jb` file is domain language and business logic written as English sentences from the closed vocabulary. The host owns UI and event wiring. The parser and type checker reject code syntax in a source file and name the English sentence to write instead. Core syntax stays internal text that the English lowerer reprints. IR and codegen stay as they are. Host ABI 2.0 stays as it is for the action rule in JCP-0015.

This plan is the checklist. It does not change the compiler. JCP-0015 is **Accepted**. Provenance quotes her card answer `yes, accept and sign off` at 5:02 PM CT, on Lang's question. This branch does not fold it into `SPEC.md` or `spec/SPEC.src.md`.

Ground truth is `main` at `a3bff097`. `changes/` on that commit stops at JCP-0012. Reserved numbers are listed in `changes/RESERVED.md`. JCP-0013 is the event verb chooses, and the order of those sentences. Provenance quotes her on the verb. SPEC §5.6 pattern 5 still says `When clicked, action.` JCP-0014 is PR #56, Proposed. This proposal is JCP-0015. JCP-0024 is domain types. JCP-0025 is adapter words. JCP-0026 is coining, for a type or an operation. None is drafted. All three sit after the JB1006 flip. The previous revision put JCP-0024, including coining, at step 8. Coining stays its own JCP. Provenance quotes her on that split. Coining is JCP-0026 at step 13. Domain types stay JCP-0024 at step 15. Pattern numbers below are JCP-0010's. JCP-0014 would copy them into SPEC §5.6. This plan does not require that acceptance.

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

The keys are `incremint` and `increment`. The distance is 1. `[Navier Stokes]`, `[Navier-Stokes]`, and `[navier stokes]` are one key, `navier stokes`. Coining two of them is JB1007. `jb fmt` rewrites the others to the spelling in the vocabulary entry.

One code for both messages. A missing action name and an unknown export are the same missing export. The check runs when `jb check` reads the vocabulary package, not at link time. The link trap `unknown action` (`docs/abi/v1-freeze.md:83`) stays for a host that sends a symbol the module does not declare.

**JB1008** is a warning. A sentence that appears three or more times in one project gets it. The hint suggests an action or a coined word. The check still passes. The rule is in Saying it once. JB1xxx is the syntax range in SPEC §11.5. This is the next code after JB1007. JB3002 stays the profile prefer-rule.

A near miss is one suggestion. The distance is Levenshtein at most 1 on the key. That is JCP-0010's cap for a name (`changes/JCP-0010.md:225`, `changes/JCP-0010.md:258`). A key is a near miss only when it differs by exactly one edit, and that edit inserts, deletes, or replaces a letter with another letter. Any other edit, including a digit inserted, deleted, or changed, a letter swapped with a digit, or a space, disqualifies the suggestion. `[F-15]` does not suggest `[F-16]`. `incremint` still suggests `increment`. `incremint1` against `increment2` differs by a letter edit and a digit edit, so it gives no suggestion. The sentence-frame cap of 2 does not apply. A tie goes to the lesser key in unsigned byte order. The message quotes the export's `english` field, not the key. The squeeze hint is a separate rule from the near-miss rule. Lang and Archy specified this.

## Where the check sits

Two entries read a user file today.

`jb build` reaches `parse` through `tools/ir/src/lower.rs:61`. A capital first word selects English (`english_body.rs:2180`). `lower_source` reprints core text (`english_body.rs:2215`), and `parse_legacy` parses that string. A lowercase first word skips the lowerer and is core syntax. The conformance runner imports the same `parse` (`tools/conformance/src/main.rs`).

`jb check` and `jb fmt` call `jb_fmt::analyze`. An English file stops in `sentence_report` (`tools/fmt/src/analyze.rs:152`) and never lowers. A core file goes to `total::analyze` (`analyze.rs:1504`). Profile rules are a third entry, `check::check` (`check.rs:541`). `jb-check core` calls `core_check` (`main.rs:67`).

The implementation sequence splits `parse` into `parse_user` and `parse_core` before JB1006 exists. `parse_core` keeps today's behavior for the conformance corpus, `jb-check core`, and tool fixtures. `parse_user` is the path for a source file. That split is a behavior-preserving PR. JB1006 lands only on `parse_user`, in its own last commit.

## Spelling in a source file

The hyphen-join draft is dropped. Provenance quotes her word `great` on Lang's explanation. A hyphen with a letter on each side does not join words in the lexer. There is no lexer change and no EBNF change. `parse_core` keeps `a-b` as subtraction (`syntax.ebnf:67`).

Inside brackets, a hyphen is part of the coined word. Bracket contents are not lexed as code. `[Navier-Stokes]`, `[Covid-19]`, `[F-16]`, and `[R2-D2]` are valid spellings. They are not minus tokens. Their keys are `navier stokes`, `covid 19`, `f 16`, and `r2 d2`. Provenance quotes her `yes` on a word that starts with a digit.

Outside brackets, `-` stays the minus token (`lexical.ebnf:30`). In strict prose that token is JB1006. The hint is to write `minus`.

The pinned dash set maps to a space, then the case fold runs. A word may start with a digit. `[Navier Stokes]`, `[Navier-Stokes]`, and `[navier stokes]` produce the key `navier stokes`. They are the same coined word.

The spelling in the vocabulary entry is the display name. `jb fmt` rewrites every other spelling of that key to the coined spelling. A file does not mix them.

Coining two words whose keys collide is JB1007. `[Navier Stokes]` and `[Navier-Stokes]` are that collision.

The vocabulary entry is coined as `Navier-Stokes`.

```text
Say the [navier stokes] result.
```

`jb fmt` writes:

```text
Say the [Navier-Stokes] result.
```

Outside brackets, minus stays code.

```text
Remember total as count - step.
```

```text
JB1006: `count - step` is code syntax. Write `count minus step`.
```

An accent, an apostrophe, or any other non-ASCII letter in the source stays JB0001. The lexer has no token for them today. The display spelling, including accents, lives only in the package `english` field. The source writes `Naive`. The field may say `Naïve`.

Full Unicode in the source is a separate lexer proposal. It is not this decision.

## The match key

The key is specified as one function in JCP-0015. It is Unicode 16.0.0 NFKC, then full case fold (statuses C and F), then NFD, then drop category Mn, then the punctuation rules there. A combining accent matches the base letter. `ø`, `ł`, `æ`, `đ`, and dotless `ı` do not decompose, so they are rejected. On every accepted string, `key(key(s))` equals `key(s)`. An accepted word matches `[a-z0-9]+`, and the first word is not an article, so those checks leave the string unchanged. An empty result is JB1007.

A word may start with a digit. After the words are split, any word that does not match `[a-z0-9]+` is rejected. `area51` stays `area51`. `3D Model` becomes `3d model`. `[Covid-19]` becomes `covid 19`. `[F-16]` becomes `f 16`. `[R2-D2]` becomes `r2 d2`. `f16` stays `f16`. `covid19` stays `covid19`. Those are different keys from `f 16` and `covid 19`. A key made only of digits is JB1007. `[16]`, `[2026]`, and `the 3` are that rejection. `the 3` drops the article and leaves `3`. A word of only digits may sit beside a word that has a letter. Her `yes` covers a word that starts with a digit. The digits-only rejection is Lang and Archy. An empty key is still JB1007. This shape applies to a bracketed coined word's key and to that entry's `english`. An action's English name is separate. Every word starts with a letter. After `key()`, each word matches `[a-z][a-z0-9]*`. A word that starts with a digit is JB1007 at the declaration. That check is a guard. It is unreachable from source text, because the lexer reads a digit-led token as a number first. The guard exists for names that arrive through package writes and tools. `Call the action F-16 launch` lexes as code. Digit-leading stays on a bracketed coined word. Lang and Archy specified this. An action `symbol` stays an `LNAME` and starts with a letter. Bracket contents never reach the lexer. A name the file defines is still lexed as source, so a token that starts with a digit stays an integer. A period, comma, slash, or parenthesis is rejected earlier. The package entry that contains it is JB1007. The compiler does not delete it and does not turn it into a space.

Only a leading article is dropped, once. That matches JCP-0010 (`changes/JCP-0010.md:27`). `the count` becomes `count`. `count the` stays `count the`. If the first remaining word is still `a`, `an`, or `the`, the key is rejected. `the the hague` and `a an` are JB1007. `The A-Team` is rejected too, because the remaining first word is `a`. That is a known limit. `The` alone is an empty key and is JB1007. An accepted key does not start with an article, so the drop does not fire again. A name in the `.jb` whose key is rejected is JB1007 at that name. `Call the action the the hague.` is JB1007 on `the the hague`.

The compiler does not derive `symbol` from the key. Deriving it would recreate `addStepToCount`.

## The vocabulary package

`jb check`, `jb fmt`, `jb build`, and `jb-lsp` read one vocabulary package. `junebug.toml` names it under `[vocabulary]`. The tools find `junebug.toml` by walking parent directories from the source file. An LSP document uses the same walk from the document path. `junebug.lock` stores `blake3` and `sha3-256` of that package. That is the pair `jb-pkg` already writes (`tools/pkg/src/lock.rs:55-56`, `tools/pkg/src/hash.rs:4-11`). SPEC §12.3 names sha-256 (`spec/SPEC.src.md:583`). The shipped code and the approved spec disagree. That drift is tracked in issue #59 (https://github.com/dudenamedjune/junebug/issues/59). This proposal does not edit SPEC and does not change the shipped pair. A hash that disagrees is JB4005 in ci mode, the mode §12.3 already names. This proposal does not add a second code for a mismatch outside ci mode.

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

`schema` is 1. Any other schema is JB1007 on the file. `name` and `version` identify the vocabulary package. An action `symbol` is an `LNAME` (`lexical.ebnf:6`). It starts with a letter. A digit-leading spelling is a coined key, not an action `symbol`. Any other symbol is JB1007 on that entry.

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

Provenance quotes her `your pick` at 4:46 PM CT, direct from June. Lang's pick is that the author writes the English action name. The vocabulary package supplies the symbol. The lowerer does not invent `addStepToCount`. The generated scheme is `click_name` (`english_body.rs:1788`) and, in JCP-0010's desugar, action words joined by `_`. This branch does not edit the accepted spec.

A domain type such as Navier-Stokes is not an export in this JCP. Provenance quotes the relayed card. The runtime form is decided in JCP-0024. An opaque host handle is Archy's recommendation, not her decision. This plan does not draft that JCP. The action sentence below is in this JCP.

`Call the action` does not parse today.

```text
Call the action increment.
```

It follows the choice it names. The core event sentence is `When the viewer chooses [play]:`. Provenance quotes her. JCP-0013 records it. Lang recommends that a click, a tap, the Enter key, a remote button, and a voice command all count as choosing. The accessibility term is activate. Hover, long-press, and swipe are not core. A device gesture is a coined word, as in `When the viewer [swipes past] a [title]:`. Those gesture details are his recommendation. Her words are `chooses is great`. SPEC §5.6 pattern 5 still says `When clicked, action.` (`SPEC.md`). This plan does not edit that line. The counter that the site shows becomes:

```text
Counter screen.
Start with the count at 0.
Start with the step at 1.
Show a "plus" button. When the viewer chooses [increment]:
Add the step to the count. Call the action increment.
Show a "minus" button. When the viewer chooses [decrement]:
Subtract the step from the count. Call the action decrement.
Show a "reset" button. When the viewer chooses [reset]:
Change the count to 0. Call the action reset.
```

The other sentences match forms the lowerer already accepts, including `the` before a field name (`english_body.rs:512`). The package symbols are `increment`, `decrement`, and `reset`. Those are the strings `site/src/host/event.ts` already sends. Dan does not rename them for this rewrite. Reset restores `count` only. `step` stays 1 on every reachable state. Restoring both fields waits on the event block, JCP-0013.

A type the file defines still lowers through `pascal` (`english.rs:347`, `english_body.rs:824`). That name is internal.

`jb_event` still carries the raw case name (`docs/abi/v1-freeze.md:77`). For an action, that name is the package `symbol`. `jb_state` is unchanged. This action rule adds no wasm import and no wasm export.

## Migration

Read on `a3bff097`, then typechecked with `jb_check::total::analyze`.

Examples 01 through 06 are already English. The first code word of each file is `Say`, `A`, `An`, or `Remember`. `lower_source` reprints 03 to core text with `let area be 3.14159 * radius * radius`. Analyze reports no errors for 01, 02, 05, and 06. It reports JB2005 on `radius` and `width` in 03, and JB2018 plus JB2005 in 04, because that pass does not treat a derived field's sibling as in scope. The prior audit on this commit reported codegen IR for all six. This docs change did not re-run codegen. Step 2 below fixes that scope before any claim that 01 through 06 typecheck in `jb check`.

Examples 07 through 10 are core syntax. Three of them fail this type pass as core text. 07 reports JB2003 at line 9, `these operands do not have this operator`, on the `reduce` and `asFloat` line. 08 typechecks per file and has no loaded module, so `use shapes.geometry` cannot see `geometry`. 09 `main.jb` reports JB2005 at line 35, `unknown name todo`. `store.jb` reports no errors. 10 reports JB2019 at line 15, `` `or else` needs an or-type on the left ``. `If the email is not nothing` is JCP-0010 pattern 12. SPEC §8.11 (`spec/SPEC.src.md:421`) already requires narrowing on a member path, and this pass has none. That is a checker fix against the current spec, not a new sentence. The small-core rule does not port these files form by form. They stay core through the flip. Later rewrites use a coined word or an adapter word.

`site/demos/counter-store.jb` is the core store the site shows. The rewrite is the screen above. `site/demos/pq-browser.jb` leaves the domain demos. Provenance quotes her. The file is `cryptoProve()` and `print`. The wasm build is a host proof. It is not a sample program. The vocabulary has no sentence for it.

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

None of these gaps brings core syntax back. The numbers stay in `changes/RESERVED.md`. A core phrase is kept only when nearly every domain needs it. None of JCP-0016 through JCP-0023 meet that bar, so none stay class (a). JCP-0014 is unchanged. JCP-0013 records the chooses verb. Provenance quotes her. Provenance quotes her `your pick` at 4:46 PM CT, direct from June. Examples 07 through 10 stay domain fixtures through the flip. None become core phrases. Provenance quotes her `no that's okay go ahead` at 5:01 PM CT, direct from June. Lang read this as: examples 07 through 10 stay waiting. He then asked what "go ahead" covered. The 5:02 PM card answer is the acceptance.

Former (a) rows, and why they are not core:

- 0017, a total. A hello, a screen, and a contact do not sum a list. Coin the word.
- 0018, a decimal. Not every domain converts a count. Coin the word.
- 0019, tests. Not every domain writes a check. Example 07 stays a core fixture.
- 0021, lists, including `the tasks that are not done`. Not every domain filters a list. `the list of` already exists and stays. The filter phrase is a coined word, not a core phrase.

| Gap | What 07 through 10 need now | Class | Recommendation | June's call |
|---|---|---|---|---|
| 0016, several arguments | 07 `clamp(value, low, high)`. 08 `distance(start, end)`. | Not core. An adapter word. | Reword the sentence. Do not add a second argument. The home of the word is JCP-0025. | Her words were `12. none`. Coin the word. |
| 0017, a sum | 07 `values.reduce` with a lambda. | Not core. Was (a). | Coin `total`. Do not add `reduce` or a lambda. | Not in her list. The recommendation stands. |
| 0018, a conversion | 07 `values.count.asFloat`. 08 `.fixed(1)`. | Not core. Was (a) for the decimal. | Coin the word. Do not add a conversion phrase. | Her words were `12. none`. Coin the word. |
| 0019, tests | 07 `test` and `expect`. | Not core. Was (a). | Example 07 stays a core fixture until the rewrite. | Her words were `12. none`. Coin the word. |
| 0020, modules | 08 `use`, `export`, `geometry.Point`. | Not core. | One file, plus the vocabulary package. | Her words at 4:46 PM CT were `your pick`, direct from June. Lang's pick is one file, plus the vocabulary package. A coined word cannot be `use`. A package export is not another source file. |
| 0021, lists | 07 `mean([])`. 09 `[]`, append, `filter`, `map`. | Not core. Was (a) for empty, added, and `the tasks that are not done`. | Do not add those phrases. Coin the word the domain needs. | Her words were `12. none`. Coin the word. |
| 0022, square root | 08 `.squareRoot` inside `distance`. | Not core. | Name the distance. The home of that word is JCP-0025. | Not in her list. The recommendation stands. |
| 0023, a generic store | 09 `Store of S and A`, `where`, `rewound`. | Not core. | The program keeps its own history as ordinary plain state. The history is a list in state, written in plain sentences. There is no adapter word. | Her words at 4:46 PM CT were `your pick`, direct from June. Lang's pick is ordinary plain state. `[go back one step]` is not used. Revisiting it if undo becomes common is Lang's recommendation, not her decision. |

`a group of` is in the phrase list (`english.rs:93`) and `parse_type_atom` does not match it. It is not a new core phrase, and it is not required by examples 07 through 10.

## PR sequence

#55 and #56 land first, in either order. #55 is the English lowering fix for `To` answer types, `Say` of a non-text value, and loud failures for a screen, a title, and a click used in the wrong place. The task records it as approved and waiting on June to merge. GitHub still showed it as a draft, and the review list was empty, when the first draft of this plan was written. #56 is JCP-0014, Proposed. This plan does not redo either PR. This branch does not edit those branches. Provenance quotes her `your pick` on question 6. Lang's pick was that `Say yes.` displays `yes` and `Say no.` displays `no`. The English lowering in #55 prints `true` for a Bool. After this plan settles, that display changes to `yes` and `no`. The change is the #55 follow-up. This branch does not edit #55.

On merge, keep all three CHANGELOG headings, newest first. `## 2026-12-14: JCP-0015 accepted`, then `## 2026-12-13: JCP-0014 proposed`, then `## 2026-12-13: English lowering`, then `## 2026-12-13: JCP-0012`.

This branch is the plan, JCP-0015, the reservation list, the CHANGELOG note, and one shared ignore list. `jb-docs` treats `docs/plans/` as hand-written, the same way it treats `docs/adr/`. The list lives in `tools/docs/src/check.rs`. `tools/docs/src/site.rs` calls that function, so `jb-docs generate` does not delete the plan. Its gates are `python3 tools/build_spec.py --check`, `jb-docs check`, and `cargo test -p jb-docs` because the ignore list is Rust. The docs check should show the 8 known problems and no new one.

June accepted JCP-0015. Provenance quotes her card answer `yes, accept and sign off` at 5:02 PM CT, on Lang's question. Each implementation PR ends green on `cargo test --manifest-path tools/Cargo.toml`, `jb-conformance`, `hosts/verify-all.sh`, `tools/fuzz/run-soak.sh`, and `jb-docs check`. Strict is the default. Provenance quotes her `1. yes`. There is no opt-in flag. JB1006 is the last commit.

The small-core rule keeps no new phrase from JCP-0016 through JCP-0023. Archy's sequence left a step for those phrases. That step is empty, so migrate is step 8.

1. Issue #57. The conformance runner asserts code, line, and column. Today it reads only `-- expect: CODE` (`tools/conformance/src/main.rs`). The same PR adds a sidecar for a vocabulary package next to a fixture. Test: an existing negative still passes, and one fixture fails when the column is wrong.
2. Derived-field sibling scope, so a `let` in the same record sees its sibling. Regression tests on examples 03 and 04. After this PR, `total::analyze` reports no JB2005 on `radius` or `width`, and no JB2018 on example 04. The files stay byte-stable.
3. Member-path narrowing, which SPEC §8.11 already requires. Regression test on example 10. The file stays byte-stable. `total::analyze` no longer reports JB2019 at line 15 for a narrowed member path.
4. Split `parse` into `parse_user` and `parse_core`. Route the conformance runner, `jb-check core`, and the tool fixtures to `parse_core`. No diagnostic changes. Test: a scan of all 234 `.jb` files reports the same codes as before the split.
5. `jb check` typechecks lowered prose through `parse_user`. Tests: examples 01 through 06 are clean, and one prose negative per JB200x asserts code, line, and column. The JB2004 negative is a `To` that declares an answer type and has no `Answer` on a path. The message names the action and contains `Answer with`. That action does not return `nothing`. Core fixtures still go through `parse_core`.
6. Vocabulary-package parse, the key function, the collision table, JB1007 for a bad entry or an unknown name, and parsing `Call the action`. The same PR adds `jb words explain` and `jb skill`. A coined word in the source wears brackets. `jb fmt` adds them only when one package entry matches. Unit tests: the sentence after a choice lowers to the package symbol, and the same sentence in any other position is a diagnostic. A property test checks `key(key(s))` equals `key(s)` on accepted strings, including `Covid-19`, `F-16`, `R2-D2`, and `3D Model`. It rejects `the the hague`, `a an`, `16`, `2026`, and `the 3`. Conformance asserts positions. A button with no `Call the action` is still accepted. `hosts/web/counter.jb` has that shape today. `jb words explain` prints each word's kind. `jb skill` writes `SKILL.md`, and CI fails when the committed file differs from that output. The same check reports JB1008 when one sentence appears three or more times. That report is a warning.
7. Skipped. Provenance quotes her `great` on the hyphen. There is no lexer change and no EBNF change. `parse_core` keeps `a-b` as subtraction. Outside brackets, `-` is JB1006 and the hint is `minus`. Inside brackets, `[navier stokes]` formats back to the coined spelling `[Navier-Stokes]`.
8. `jb migrate`. It does not exist. `tools/cli/src/main.rs` dispatches `check`, `fmt`, and `build`. This PR adds the command. Golden before and after files cover each row of the JCP-0015 replacement table. A form with no core sentence gets a failing note that names JCP-0025 or JCP-0026. There is no second spelling and no alias window.
9. Dan's host PR. `hosts/web/counter.jb` gains `Call the action`. `hosts/web/verify.mjs` sends `increment` and `decrement` where it now sends `add1ToCount` (lines 395, 397, 410, 418, 425). The drift test compares the package symbols with `site/src/host/event.ts` in both directions. After that PR is green, a missing `Call the action` becomes JB1007.
10. Move `examples/violations/` and the other core fixtures onto `parse_core`. Examples 07 through 10 stay core for now. A checked-in scan lists every `.jb` file, its entry (`parse_user` or `parse_core`), and the expected outcome. CI fails when the list drifts from the tree. The 202-file table above is the baseline.
11. JB1006, alone, in one revertible commit. The scan shows zero JB1006 outside the `parse_core` corpus. `hosts/verify-all.sh` is already green from step 9, so this commit does not edit `counter.jb` or `verify.mjs`.

Nothing before the flip needs a type or a coined word. `f69a3a4` still put coining inside JCP-0024, after the rewrites. The rewrites need those words first, so coining leaves 0024. The split stays. Provenance quotes her. Coining is JCP-0026. Domain types stay JCP-0024.

12. JCP-0025, adapter words, after June accepts that JCP. Option A is the pick. Provenance quotes her `10. A`. This plan does not draft the JCP. See the adapter-words section. Examples 01 through 06 stay byte-stable. Examples 07 through 10 stay core. JB1006 is already on. Test: one word from the library typechecks, and the suite stays green.
13. JCP-0026, coining, after June accepts it. This plan does not draft that JCP. The design is the next section. The same PR commits the package-hash writer as a test. The same write regenerates `SKILL.md`. `[total]` and `[total views]` may both be entries. Test: one request round-trips into the package, a duplicate key is JB1007, both of those entries are accepted, `jb check` reports `waiting on an engineer` and continues, and `jb build` refuses the file.
14. Rewrite examples 07 through 10 at book level, using words from steps 12 and 13. The old core text stays on `parse_core`. Test: the rewritten example typechecks, and the core form still parses.
15. JCP-0024, domain types only, after June accepts it. This plan does not draft that JCP. The runtime form is decided there. Test: an English name binds to that form, and the suite stays green.

## Coining a word

This is the design for step 13, JCP-0026. That JCP is not drafted. It covers a business word such as `[total views]`. The package `english` is `total views`. `key()` runs on that inside text. JCP-0024 decides only the runtime form of a domain type.

June, 2026-12-14: "I want a way for the agent or human to bind a word to a exported type, say they create a new thing and the dictionary has no way to describe it."

June, the same day: "Could be engineering terms to that non engineers vibe coding don't know."

A coined word is business language. One example is a customer who needs the total views of a product. `cache` and `retry` are not vocabulary words. They live in the adapter that makes the business phrase work. An implementation word is coined only when an engineer must build an adapter export for it. Provenance quotes her on that. Every entry carries a plain-English `meaning`. `explanation` and `example` are optional. The richer-entries paragraphs state them.

The vocabulary package is the one source of truth. `Define` is not a program sentence. A human or an agent passes it to `jb words add`, or writes it in a words-request file that `jb check` never reads as a program.

```text
Define total views as "how many times customers have looked at the product"
```

The word after `Define` is `english`. The quoted text is `meaning`. A `.jb` that contains `Define` is JB1006. The hint is `run jb words add`. The core gains zero sentences. `Define` stays out of programs and goes only to `jb words add`. Provenance quotes her `11. yes`.

`jb words add` and `jb words bind <key> <symbol>` are the writers. `jb words add` runs `key()` on `english` and refuses a key the active collision rows reject. Each write sorts object keys, sorts exports by key, and uses separators comma and colon, UTF-8, with no trailing newline. The write is a package diff, and `junebug.lock` stores the new `blake3` and `sha3-256`. The code-phase PR for step 13 commits that writer as a test. Two writes of one request hash equal. This docs PR does not add the test.

Status is `coined`, `bound`, or `deprecated`. Any other value is JB1007 on the entry.

`english` is the display name. `meaning` is required. It is valid when the trimmed text is not empty, it is at most 140 code points after NFC, and `tokens(meaning)` is not only the words of the key. `total views`, `the total views`, and `total views total views` fail that last check. `how many times customers have looked at the product` passes. A bad meaning is JB1007 on the entry. The 140 count is Lang and Archy's ruling, the same count `explanation` uses.

```text
JB1007: "total views" needs a plain-English meaning.
JB1007: the meaning of "total views" is longer than 140 code points after NFC.
JB1007: the meaning of "total views" only repeats the word.
```

### Richer word entries

June, 2026-12-14: "Yes so when the engineer is implementing the adapter they can have more information on the what and why."

She approved the two optional fields. Provenance quotes the relayed card. `meaning` stays required. Its cap is 140 code points after NFC. Two fields sit beside it. Both are optional.

`explanation` is longer plain English. It says what the word means in the business, and why the author needs it.

`example` is one sentence of Junebug. The sentence uses the word in brackets.

`jb words add` can supply both. The words-request file can supply both.

When the engineer runs `jb words bind`, the screen shows `meaning`, `explanation`, and `example`. The request the engineer receives shows those same three.

While the status is `coined`, `explanation` and `example` may be edited. Once the word is `bound`, a change bumps the package version and appends one snapshot of `meaning`, `explanation`, and `example`. That list only grows.

`jb words find` still scores `meaning` only. Hover shows `english` and `meaning`. It does not show `explanation`. `jb words bind` and the skill file show `explanation` as the stored characters. Neither field is required. This plan adds no implementation code.

Three rulings are Lang and Archy's. They are not her decisions.

The cap on `explanation` is 1000 code points after NFC. `meaning`, `explanation`, and `example` are plain text. The text may contain newline, U+000A. It has no other control character. It has no character of Unicode General Category Cf, and no bidi control. The writer stores each of the three as NFC. The caps count code points after that NFC. A surface that shows `explanation` shows the stored characters. Hover is not one of those surfaces. The length holds one what and one why, and the entry stays a word entry.

`jb check` checks `example` with every coined entry treated as a placeholder. The check suppresses only the `waiting on an engineer` message. The entry's own word must appear in brackets in its example, and that appearance is checked. An `example` uses only core words and entries from the vocabulary package it belongs to. A failure is JB1007 on the entry, and the message quotes the inner diagnostic. Every example is checked again on each package write and in CI.

Both fields are part of the entry bytes covered by the lock's `blake3` and `sha3-256`, the same as `meaning`. A change to a bound word's documented intent shows up as a lock change.

Worked entry. The coined word is `[watch time]`.

```text
meaning: how long a customer has kept a title playing
explanation: Watch time is the minutes a customer actually played, and the author needs that count so a shelf can rank what people finish.
example: Say the [watch time] of the [title].
```

`jb words bind` shows the engineer that same block. The request they receive is that same block.

While the status is `coined`, `jb words add` may replace `meaning` on that key. `jb words bind <key> <symbol>` sets the symbol and sets the status to `bound`. The screen for that command is the block above.

A package version is published when a `junebug.lock` pins its `blake3` and `sha3-256`. Those bytes do not change. Immutability holds for that version, not for the word forever. Once the word is `bound`, a change to `meaning`, `explanation`, or `example` bumps the package version and appends one snapshot of those three fields. That list only grows. `jb words rename <old key> <new english>` copies `meaning` and `explanation` onto the new key. It copies `example` and rewrites the old bracketed word to the new one. It sets the old status to `deprecated`, and sets `deprecated` to the new key. The old key stays. The field name `replaced_by` stays held for the JCP-0026 draft. Hover, `jb words find`, and `jb fmt` show the new key.

`jb check` keeps going when it meets a `coined` word. The word is an opaque placeholder, and the rest of the file is still checked. One diagnostic per coined word.

```text
JB1007: "total views" is waiting on an engineer.
```

`jb build` refuses that file. CI refuses it too.

A `bound` word is defined by the option A library. `parse_core` of that library defines the symbol. A missing definition is JB1007. A `coined` entry has no symbol, so that check does not apply to it yet.

`Define` is not in the `.jb`, so the coined word is not a name the file defines. A duplicate key is still JB1007.

`jb words find` does not call `key()`. `key()` rejects punctuation and a doubled article, and a search query may contain both. A digit-led word is a valid coined key when the key also has a letter. `tokens(s)` uses Unicode 16.0.0. It applies NFKC, then the full case fold, then NFD, then drops `Mn`. It splits on every character outside `[a-z0-9]`. It drops empty pieces. It drops these words and no others: `a`, `an`, `the`, `and`, `or`, `of`, `to`, `for`, `from`, `in`, `on`, `with`, `as`, `is`, `are`, `be`, `that`, `this`, `it`. It never rejects. The score is the count of distinct query tokens that appear in the meaning tokens. Score 0 is dropped. The order is the score descending, then the lesser key in unsigned byte order. The command prints the first 5.

`squeeze(k)` deletes each space that has a letter on one side and a digit on the other. `f 16` becomes `f16`. `covid 19` becomes `covid19`. `navier stokes` stays. When a new key and an existing key are not equal, and `squeeze` makes them equal, the new key is JB1007. The message is `did you mean [F16]?` when the existing spelling is `F16`. If two existing keys squeeze to the new key, the lesser key in unsigned byte order is the one suggestion. On lookup, when `squeeze` of the source key equals `squeeze` of exactly one entry key, the hint is `did you mean [english]?`. The squeeze hint is a separate rule from the near-miss rule. Lang and Archy specified this.

On coining, the diagnostic makes one suggestion. A key is a near miss only when it differs by exactly one edit, and that edit inserts, deletes, or replaces a letter with another letter. Any other edit, including a digit inserted, deleted, or changed, a letter swapped with a digit, or a space, disqualifies the suggestion. A tie takes the lesser key. If there is no key miss, and a `tokens()` overlap scores at least 2, the highest score wins, with the same tie-break. The squeeze hint is a separate rule from the near-miss rule.

LSP hover shows `english` and `meaning`. No model is called. A model suggestion is outside the compiler.

A coined word needs human signatures before the shared package. Provenance quotes her. The engineer signs. A stakeholder signs. An agent never signs alone. `CODEOWNERS` on the package file enforces it. Both confirm the `meaning`. When `explanation` or `example` is present, they confirm those too.

## Adapter words

JCP-0025 is how a `.jb` calls a word the core does not define, such as `the distance from the start to the end`. This plan does not draft it. Option A is the pick. Provenance quotes her `10. A`.

Option A. A word library inside the vocabulary package. Engineers write it in core, and `parse_core` checks it. It is the same on every host. It needs no ABI change, and it keeps SPEC §14.8. The cost is that a host cannot supply a private behavior for that word.

Option B was a host-implemented function. The guest would call a new wasm import. June did not pick it.

## Writability

She asked for this section before she signs JCP-0015. Provenance quotes the request. It adds no sentence frame. The scope words below are rules on words the language already uses. The rules are the plan's text for that request.

The source is English. Provenance quotes her. "state English-only as a decision" There is no second dialect. Cook records that AppleScript shipped English, Japanese, and French, and that later versions dropped the dialects (Cook, "AppleScript", HOPL III, 2007, draft of 29 September 2006, `https://www.cs.utexas.edu/~wcook/Drafts/2006/ashopl.pdf`). Display spelling may still carry an accent in the package `english` field. Inside brackets, the coined spelling is the display name, and `jb fmt` restores it.

### What the sources got wrong

Nelson, Graham. "Natural Language, Semantic Analysis and Interactive Fiction." 10 April 2005, revised 10 April 2006. `https://www.cs.tufts.edu/comp/150FP/archive/graham-nelson/WhitePaper.pdf`. Inform 7 aims at "a subset of English." Nelson writes that the largest source of bugs was his own grammar. He asks whether "the door is not closed" equates the door with "open", or forbids equating it with "closed". He also cannot carry a quantifier into the next sentence. "Every man has a weakness. It need only be found out." His current fix is "disallow the use of pronouns except in limited circumstances."

Cook, William R. "AppleScript." HOPL III, 2007. The draft says "Although the naturalistic syntax is easy to read, it can make scripts much more difficult to write." The same draft says "It is easy to read AppleScript, but quite hard to write it," and that "the syntactic variations and flexibility did more to confuse programmers than to help them out." That is the read-only finding. The draft does not use the words "read-only language."

Dijkstra, E. W. EWD667, "On the foolishness of 'natural language programming'" (1978). `https://www.cs.utexas.edu/~EWD/transcriptions/EWD06xx/EWD667.html`. The HTML page did not load in this session. The sentences here are the archive text as printed from that page and from `EWD667.PDF`. "The virtue of formal texts is that their manipulations, in order to be legitimate, need to satisfy only a few simple rules; they are, when you come to think of it, an amazingly effective tool for ruling out all sorts of nonsense that, when we use our native tongues, are almost impossible to avoid." He also writes that a change of interface "can easily increase at both sides of the fence the amount of work to be done." The close of the essay: "I suspect that machines to be programmed in our native tongues —be it Dutch, English, American, French, German, or Swahili— are as damned difficult to make as they would be to use."

What we take from each failure:

- Nelson's `not` does not become an antonym. `is not closed` is the negation of `is closed`. It is not rewritten as `is open`.
- Nelson's pronoun does not cross a period. `it` and `that` bind inside one sentence, or the check fails.
- Cook's extra spellings do not survive. `jb fmt` writes one form, and it does not pick a reading when two exist.
- Cook's dialects do not return. English is the only source language.
- Dijkstra's nonsense does not pass in silence. Two readings are an error. A runtime failure quotes the sentence, so the result is not a quiet wrong answer.
- Dijkstra's wider interface does not grow the core. These are attachment rules, not new sentences. Implementation words stay in the adapter.

### Scope words

`not`, `and`, `or`, `every`, `it`, and `that` do not add a sentence. Each rule is total. If two attachments are possible, the check fails and prints both readings, the smaller one first. It does not pick. `jb fmt` leaves the text alone in that case.

- `not` negates the next comparison and nothing past it. The comparisons already in JCP-0010 are `is`, `is not`, `is empty`, `is not empty`, and the four ordered compares. `not` does not cross `and` or `or`.
- `and` joins two yes-or-no phrases. `or` joins two yes-or-no phrases. A phrase that contains both `and` and `or` fails.
- `every` covers the one noun that follows it, and only inside this sentence. `jb fmt` writes that noun as `For each`, which is JCP-0010 pattern 11. `every` does not bind the next sentence.
- `it` and `its` refer to the one noun of this sentence, or of the block opener `Look at`, `For each`, or `A <name> is`. Zero nouns, or two nouns, is a failure. `it` does not reach the previous sentence.
- `that` starts one comparison on the nearest noun before it whose number matches the verb. The comparison ends before `and` or `or`. This is not the general filter of JCP-0021. That row stays out of the core unless June says otherwise.

Worked example. The business sentence is June's. "Customers need to be able to quickly access their total views on a product." The coined word in the source is `[total views]`. The adapter stores the number. The vocabulary does not contain `cache`.

```text
Say the [total views] of the product that are not hidden.
```

`that` binds to `[total views]`, because `are` is plural and that term is the nearest plural noun. `not` negates `hidden` only.

```text
Say the tasks that are not done or late.
```

This fails. The two readings, smaller first, are `the tasks that are not done, or late` and `the tasks that are not (done or late)`. The message quotes both and does not choose. The author writes one reading as its own sentence.

### The example sentence

`example` is optional. The coining section states the field. When it is present, the engineer and a stakeholder both confirm it with the `meaning` before the word is `bound`. An agent may draft it. An agent does not sign. While the word is `coined`, `jb check` still reports `waiting on an engineer` and `jb build` still refuses the file. Lang and Archy's ruling is the check in the coining section. A missing example is allowed.

```text
Remember the views as the [total views] of the [product].
```

That fragment is the example for `[total views]`. The stakeholder confirms that the count is how many times customers have looked. The adapter stores the number. The vocabulary does not.

### A key coined twice

There is one vocabulary package. Provenance quotes the relayed card. Coining a key that already exists in that package is JB1007. The check runs at `jb words add` and at package write time.

```text
JB1007: "total views" is already coined.
```

Question 13. Her words were `13. yes error`. That approves the error. The alias is not in her words. It is gone.

### One written form

Provenance quotes her `5. sure`. `jb fmt` writes one spelling. `an` comes before a word that starts with A, E, I, O, or U, and `a` otherwise, as JCP-0010 already says. `not` sits immediately before its comparison. `and` and `or` have one space on each side. `every` is written `For each`. After `jb words rename`, the source shows the new english and not the old one. `jb fmt` adds brackets around a coined word only when exactly one package entry matches. Otherwise it leaves the text, and `jb check` reports JB1007. An ambiguous sentence is not rewritten.

### A failure names its sentence

Provenance quotes her `7. Yes`. A runtime failure quotes the sentence that failed, the file, and the line. A trap that names only the lowered core expression is not enough. The lowerer already has the sentence span. This adds no wasm export. It is required.

### Four kinds of text

Outside double quotes, a word is a core word, a coined word, or a name this file defines. Inside double quotes, the text is a literal. Those are the four kinds. A coined word wears brackets. Provenance quotes her `lets do the []`. A word that is none of the four is JB1007.

```text
Say "Welcome back, " followed by the [viewer]'s [name].
```

`Say` and `followed by` are core. `"Welcome back, "` is a literal. `[viewer]` and `[name]` are coined words, or fields of an adapter export. A field resolves through the package. It is not a fifth kind. The possessive sits outside the bracket. Brackets do not nest. A core word never wears brackets. Brackets around a core word are JB1006.

A name this file defines does not wear brackets. `Remember` introduces one. `To` introduces one. The file resolves it. `Remember a count as 0` defines `count`. Writing-test task 2 is not JB1007 for a missing bracket.

The words after `Call the action` are an unbracketed name. That is the same kind as a name this file defines. A `To` resolves first. When the file does not define the name, the vocabulary package resolves it as an action export, by `key()` on those words. When both a `To` and the vocabulary package define the same name, that is the JB1007 collision, not shadowing. The name does not wear brackets. The export's `symbol` is an `LNAME` and starts with a letter. `Call the action increment` is that slot. It is not JB1007 for a missing bracket. Every word of that action name starts with a letter. A word that starts with a digit is JB1007 at the declaration. That check is a guard. It is unreachable from source text, because the lexer reads a digit-led token as a number first. The guard exists for names that arrive through package writes and tools.

A file-defined name whose key equals a coined key is JB1007. The collision table names both locations. The file does not silently win.

`key()` runs on the text inside the brackets. The function is the match-key section. A word may start with a digit. A key made only of digits is JB1007. `[total]` and `[total views]` may both be entries. The brackets mark the boundary.

Inside double quotes, the text is a literal. It is not keyed and it is not looked up, even when the letters spell a coined word. Brackets inside the quotes are plain text. A heading `"Continue watching"` stays a literal. So does `"[continue watching]"`.

A coined word outside quotes with no brackets is JB1007. The hint is `write [<term>]`. `key()` supplies the term when one entry matches. `jb fmt` adds the brackets in that one case. When more than one entry matches, `jb fmt` leaves the text and `jb check` reports JB1007.

Brackets around a term with no package entry are JB1007.

```text
JB1007: "<term>" is not coined yet. Run jb words add.
```

A bracketed word whose status is `coined` reports `waiting on an engineer`.

Brackets read less like prose. They show the kind in a plain diff. The LSP still colors the four kinds. `jb words explain <file>` still prints each word's kind.

### The skill file

Provenance quotes her `sounds good`. `jb skill` writes one `SKILL.md` beside `junebug.toml`. The file is generated. It is never hand-written. The spec supplies the core word list, the four kinds of text, the bracket rule, the scope rules, and each error code with its fix. The fix for a missing bracket is `write [<term>]`. The project's vocabulary package supplies each coined word, its `meaning`, its `explanation`, and its example, written in the file as `[total views]`. `explanation` is shown as stored characters. The file also says to run `jb check` and follow the hint. It is what a model needs to write a valid sentence on the first try. It is not the whole spec. CI fails when the committed file differs from what `jb skill` generates, the same way a lock drift fails.

### The writing test

This PR defines the test and does not run it. Agents are expected to be the main writers and to get it right. The test is the proof of that claim. An agent learns Junebug from the spec in context, not from training.

Ten tasks. One model. One person who has not written Junebug. Each subject sees the spec and the vocabulary package, and nothing else. Each task is written twice, strict English first, then core syntax. The first try is the first `jb check` of that file. If it fails, the subject may read the hint and submit once more, with no other help. The second count is how many failures the hint alone fixed.

The model runs each strict task twice, once with `SKILL.md` and once without it. The pass bar is set now. With the skill file, the model passes at least 8 of the 10 strict tasks on the first try, and that count is not lower than its first-try core count. The run without the skill file is reported and is not part of the bar. The person passes at least 6 of the 10 strict tasks on the first try. The hint count is reported and is not part of the bar. An unbracketed coined word counts as a first-try failure.

1. Say hello.
2. Remember a count as 0, then add 1.
3. If the count is not 0, say the count.
4. For each product, say the name.
5. Say the [total views] of a product. The package defines that word. Writing it without brackets fails the first try.
6. Name the tasks that are not done, and leave the late ones out, in one sentence the check accepts.
7. When the viewer chooses [increment], call the action increment.
8. Look at a result. When it is yes, say yes.
9. Say that every product is shown, and do not start the next sentence with it.
10. Say that a customer can see how many times a product was viewed. Do not write `cache`.

## Saying it once

Provenance quotes her `yes andd the DRY section`. Reuse has three levels. The smallest comes first.

1. Name a value inside one action. The core naming sentence is `Remember name as value.` SPEC §5.6 pattern 10 (`SPEC.md`). It lowers to `let`.

```text
Remember the shelf as the [titles] in the [catalog] that are in the [genre].
```

2. An action, reused across one program. The core sentence is `To name, given parameters, answer with type:` SPEC §5.6 pattern 16. It lowers to `to`. Pattern 16 also names the answer type.

```text
To show a shelf for a [genre]:
```

3. A coined word, reused across programs. The vocabulary package holds `[new releases]`. The meaning, the example test, and the engineer binding are the coining section.

`jb check` warns when one sentence appears three or more times in a project. Words outside quotes are compared by `key()`. A literal is compared byte for byte. The hint suggests an action or a coined word.

```text
JB1008: this sentence appears 3 times. Name an action, or coin a word.
```

JB1008 is a warning. The check still passes. A book sometimes repeats for clarity.

## Provenance

Each row is her words, the time on 2026-12-14 in CT, and the channel. A decision is hers only when this list quotes it.

Direct chat with Lang.

- Writability section, 1:54 PM. "add a writability section to the plan..."
- Same message, English-only. "state English-only as a decision"
- Same message, meaning and example confirmed by an engineer and a stakeholder. "3. That would have to be confirmed by the engineer and stake holder"
- Same message, `jb words rename` and one formatter spelling. "5. sure"
- Same message, a runtime error points at its sentence. "7. Yes"
- Same message, words are domain language and the implementation lives in the adapter. "4. cache should probably not live in jb unless it was something that the engineer needs to make an adapter for..."
- Skill file, 2:15 PM. "maybe we add a skills file to let the untrained model know how it works" and then "sounds good"
- Brackets, question 14, 2:38 PM. "lets do the []"
- DRY section, 2:45 PM. "yes andd the DRY section"
- Event verb, question 5, 3:25 PM. "chooses is great"
- Questions 1, 9, 10, 11, 12, and 13, 3:27 PM. "1. yes 6. explain more 9. yes never an agent alone 10. A 11. yes 12. none 13. yes error"
- Questions 2 and 15, 3:35 PM. "2. drop 6. im confused 15.okay coining on it's own JCP"
- Question 6, 3:42 PM. "your pick" Lang's pick in that question was 6a, a forgotten `Answer` stays JB2004, and 6b, `Say yes.` displays yes while machine boundaries keep true and false.
- Hyphen spelling, 3:54 PM. "great" She was answering Lang's explanation that brackets replace the hyphen-join rule, that every spelling shares one key, and that `jb fmt` restores the coined spelling.
- Digit-leading keys, 4:21 PM. "yes" She was answering Lang's question at 3:56 PM. "My pick is to let the key function accept words that start with digits, so [Covid-19] and [F-16] can actually be coined. Want me to fix that?"

Direct from June.

- Open list, 4:46 PM. "your pick" She was answering 0020, 0023, question 3, question 4, and the hash-drift issue.
- 5:01 PM CT. "no that's okay go ahead" Lang read this as: examples 07 through 10 stay waiting. He then asked what "go ahead" covered. The 5:02 PM card answer is the acceptance.
- Acceptance and plan sign-off, 5:02 PM CT. "yes, accept and sign off" Card answer to Lang's question whether "go ahead" meant accepting JCP-0015 and signing off on the plan.

Relayed by Team Runner from June's approval card.

- Question 7, 10:12 AM. "Domain types get their own JCP, as Archy recommends."
- Question 8, 10:12 AM. "One vocabulary package referenced from junebug.toml and pinned in the lock."
- Richer word entries, 4:09 PM. "Yes so when the engineer is implementing the adapter they can have more information on the what and why."

`6. explain more` and `6. im confused` are not a decision on question 6. Question 13's `yes error` approves the error. The alias was Lang's add-on. `12. none` keeps 0016, 0018, 0019, and 0021 out of the core. Her `your pick` at 4:46 PM CT, direct from June, accepts Lang's picks on 0020 and 0023. Those picks are in the gap table.

## Open questions

1. **Her words, Provenance, 3:27 PM CT.** "1. yes" Strict is the default. There is no opt-in flag. Step 11 removes core syntax from user files.
2. **Her words, Provenance, 3:35 PM CT.** "2. drop" `pq-browser.jb` leaves the domain demos. The wasm build is a host proof. It is not a sample program. The file is a crypto self-test, and the vocabulary has no sentence for it.
3. **Her words, Provenance, 4:46 PM CT.** "your pick" Direct from June. Lang's pick is that the author writes the English action name. The vocabulary package supplies the symbol. See the English names section. This branch does not change JCP-0012 or the spec.
4. **Her words, Provenance, 4:46 PM CT.** "your pick" Direct from June. Lang's pick is that examples 07 through 10 stay domain fixtures through the flip. None become core phrases. A later rewrite uses a coined word or an adapter word.
5. **Her words, Provenance, 3:25 PM CT.** "chooses is great" The event verb is chooses. The core sentence is `When the viewer chooses [play]:`. Lang recommends that a click, a tap, the Enter key, a remote button, and a voice command all count as choosing. The accessibility term is activate. Hover, long-press, and swipe are not core. They are coined words, as in `When the viewer [swipes past] a [title]:`. Those gesture details are his recommendation. Sentences under the event run from top to bottom. JCP-0013 owns the verb and the order. The block is not lowered today (`english_body.rs:260`). SPEC §5.6 pattern 5 still says `When clicked, action.` This plan does not edit that line.
6. **Her words, Provenance, 3:42 PM CT.** "your pick" Lang's pick is both parts below.
   - A `To` that declares an answer type and has no `Answer` sentence on some path stays an error. The code is JB2004. This is the existing rule, kept. JCP-0010 says a body that does not determine a type is JB2004, and the checker does not invent `or nothing`. The action does not return `nothing` on that path. The message names the action and suggests adding `Answer with ...`.

```text
To show a shelf, answer with a yes or no:
    Say "looking".
```

```text
JB2004: show shelf declares an answer and this path has no Answer. Add `Answer with ...`.
```

   - Text shown to people uses `yes` and `no`. `Say yes.` displays `yes`. `Say no.` displays `no`. JSON output, a wasm host, a JS host, a Swift host, a Kotlin host, and any value serialized for another program keep `true` and `false`. One rule covers that split. The same value has two faces.

```text
Say yes.
```

A person sees `yes`. The same value in JSON is `true`.

```text
Say no.
```

A person sees `no`. The same value in JSON is `false`.

PR #55 prints `true` for a Bool on the screen. After this plan settles, that display changes to `yes` and `no`. The change is the #55 follow-up. This branch does not edit #55.

7. **Relayed, Provenance, 10:12 AM CT.** "Domain types get their own JCP, as Archy recommends." JCP-0015 exports are `kind: action` only. The runtime form is decided in JCP-0024. This plan does not draft it. Coining stays in JCP-0026. Question 15 records that split.
8. **Relayed, Provenance, 10:12 AM CT.** "One vocabulary package referenced from junebug.toml and pinned in the lock." `junebug.toml` names it under `[vocabulary]`. `junebug.lock` pins its `blake3` and `sha3-256`. Every host implements that package, so the same `.jb` checks the same way on web, Swift, and Kotlin. That keeps SPEC §14.8 (`spec/SPEC.src.md:892`).
9. **Her words, Provenance, 3:27 PM CT.** "9. yes never an agent alone" A coined word needs human signatures before the shared package. The engineer signs. A stakeholder signs. An agent never signs alone. `CODEOWNERS` on the package file enforces it. The 1:54 PM line confirms the `meaning` and the example.
10. **Her words, Provenance, 3:27 PM CT.** "10. A" An adapter word is option A. It is a word library in the vocabulary package, written in core. There is no ABI change. Coining stays in JCP-0026. Question 15 records that split.
11. **Her words, Provenance, 3:27 PM CT.** "11. yes" `Define` stays out of programs. It goes only to `jb words add`. A `.jb` that contains `Define` is JB1006. The hint is `run jb words add`.
12. **Her words, Provenance, 3:27 PM CT.** "12. none" 0016, 0018, 0019, and 0021 stay out of the core and are coined words. Her `your pick` at 4:46 PM CT, direct from June, accepts Lang's picks on 0020 and 0023. 0020 is one file, plus the vocabulary package. A coined word cannot be `use`, because a package export is not another source file. 0023 is ordinary plain state. The program keeps its own history as a list in state, written in plain sentences. There is no adapter word. `[go back one step]` is not used. Revisiting it if undo becomes common is Lang's recommendation, not her decision. A coined word cannot be `Store of S and A`, because a bracketed word has no type parameter and ABI 2.0 has no restore.
13. **Her words, Provenance, 3:27 PM CT.** "13. yes error" That approves the error. Coining a key that already exists in the one package is JB1007 at `jb words add` and at package write time. The alias is gone.
14. **Her words, Provenance, 2:38 PM CT.** "lets do the []" A coined word wears brackets in the source, as in `Say "Welcome back, " followed by the [viewer]'s [name].` The source form of a heading word is `[continue watching]`. Brackets read less like prose. They show the kind in a plain diff. The LSP still colors the four kinds. `jb words explain <file>` still prints each word's kind.
15. **Her words, Provenance, 3:35 PM CT.** "15.okay coining on it's own JCP" Coining stays its own JCP. That JCP is JCP-0026. It stays separate from JCP-0024. Coining is step 13. Domain types are step 15.

The hyphen spelling is her `great` at 3:54 PM CT. Digit-leading keys are her `yes` at 4:21 PM CT. `[Covid-19]`, `[F-16]`, and `[R2-D2]` are valid. Their keys are `covid 19`, `f 16`, and `r2 d2`.

The richer-entry cap, the example check, the lock pair, the digits-only rejection, the letter-digit squeeze, the digit-edit exclusion, the letter-first action name, and the `To` collision are Lang and Archy's rulings. They are not her decisions. SPEC §12.3 names sha-256. Shipped `jb-pkg` writes `blake3` and `sha3-256`. That drift is tracked in issue #59 (https://github.com/dudenamedjune/junebug/issues/59). This plan does not edit SPEC. June accepted JCP-0015 and signed off on the plan. Provenance quotes her `no that's okay go ahead` at 5:01 PM CT and her card answer `yes, accept and sign off` at 5:02 PM CT, on Lang's question. The fold into SPEC is a later step.

## Token cost

JCP-0010 measured examples 01 through 06 at 1313 to 1895 cl100k tokens, **+44%**. Strict mode makes that English the only source form, so it does not add a second copy of the program. The new sentence is `Call the action <name>.`, once per button. This docs change did not re-tokenize. The added cost is those short sentences, and camelCase identifiers leave the source. That last sentence is an inference, not a new measurement.
