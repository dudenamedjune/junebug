# Strict prose only

A `.jb` file is domain language and business logic written as English sentences from the closed vocabulary. The host owns UI and event wiring. The parser and type checker reject code syntax in a source file and name the English sentence to write instead. Core syntax stays internal text that the English lowerer reprints. IR and codegen stay as they are. Host ABI 2.0 stays as it is.

This plan is the checklist. It does not change the compiler. JCP-0015 is **Proposed**. June has not accepted it, and this branch does not fold it into `SPEC.md` or `spec/SPEC.src.md`.

Ground truth is `main` at `a3bff097`. `changes/` on that commit stops at JCP-0012. JCP-0013 is reserved for click order. JCP-0014 is PR #56, Proposed. This proposal is JCP-0015.

## What the core parser accepts today

`grammar/syntax.ebnf` is the core grammar. `tools/checker/src/parse.rs` accepts it. A source file takes that path when its first code word is lowercase (`english_body.rs:2180`, `parse.rs:62`). A capital first word is English, and the lowerer reprints core text (`english.rs:2`, `english_body.rs:2215`).

| Core form | Where it is accepted | English sentence |
|---|---|---|
| `let name be expr` and `let name: Type be expr` | `syntax.ebnf:16`, `parse.rs:350` | `Remember name as expr.` (pattern 10). The value supplies the type. |
| `to name(params) gives Type` and `where` | `syntax.ebnf:20`, `parse.rs:365` | `To verb, given name as type, answer with type:` (pattern 13). `parse_params` already takes `and` for a second parameter (`english_body.rs:448`). A call with two arguments is a gap, JCP-0016. A `where` clause is a gap, JCP-0023. |
| `type Name has`, `type Name is one of`, `protocol` | `syntax.ebnf:26`, `syntax.ebnf:37`, `parse.rs:450`, `parse.rs:500` | Patterns 14, 15, and 16. |
| `use path`, `export`, `test "…"` | `syntax.ebnf:13`, `syntax.ebnf:41`, `parse.rs:306`, `parse.rs:334`, `parse.rs:581` | Gaps, JCP-0020 and JCP-0019. |
| `if`, `else`, `if then else` | `syntax.ebnf:48`, `syntax.ebnf:59`, `parse.rs:630` | `If condition, sentence.` and `Otherwise`. A value is `expr when condition, and expr otherwise`. |
| `match` and `pattern =>` | `syntax.ebnf:51`, `parse.rs:714` | `Look at expr.` then `When it is case, sentence.` |
| `for each` | `syntax.ebnf:47`, `parse.rs:668` | `For each name in expr:` (pattern 11). |
| `guard expr else expr` | `syntax.ebnf:46`, `parse.rs:655` | `If condition, answer expr.` or `Stop, because expr.` |
| `fail expr` | `syntax.ebnf:58` | `Stop, because expr.` (pattern 20). |
| `try expr` | `syntax.ebnf:70`, `parse.rs:1137` | `the result of verb applied to expr`. |
| `f(x)` and `f(x, y)` | `syntax.ebnf:72`, `parse.rs:1160` | `verb of expr` is one argument (`english_body.rs:1139`). Two arguments are a gap, JCP-0016. |
| `x.field` | `parse.rs:1150` | `the field of expr`. |
| `xs[i]` | `parse.rs:1173` | `item n of expr`. |
| `x with (f: e)` | `parse.rs:1183` | `expr with the field changed to expr`. |
| `+` `-` `*` `/` and unary `-` | `syntax.ebnf:67`, `parse.rs:1076`, `parse.rs:1114` | `plus`, `minus`, `times`, `divided by`, and a leading `minus`. |
| `<` `<=` `>` `>=` | `syntax.ebnf:65`, `parse.rs:1057` | `is less than`, `is at most`, `is more than`, `is at least`. |
| `x => e` and `(x, y) => e` | `syntax.ebnf:75`, `parse.rs:1249` | A `From` step (`Write each`, `Keep each`) or `applied one by one`. A lambda argument is a gap, JCP-0017, when the sentence is a sum. |
| `[1, 2]` and `[]` | `syntax.ebnf:82`, `parse.rs:1333` | `the list of 1, and 2`. An empty list is a gap, JCP-0021. The phrase `an empty list of` is listed (`english.rs:83`) and has no parse arm. `an empty table` does (`english_body.rs:1060`). |
| `true` and `false` | `parse.rs:1307` | `yes` and `no`. |
| `(expr)` grouping | `syntax.ebnf:80` | Phrase order. The longer phrase wins. No grouping sentence. |

Brace blocks are not in the grammar. `{` outside a quote is an unexpected character (`lex.rs:258`) and JB0001 (`parse.rs:126`). Inside quotes, `{` starts interpolation (`lexical.ebnf:15`).

These tokens already fail, and the hint names a core spelling. Strict mode must not keep that hint.

| Token | Code today | Hint today | English hint |
|---|---|---|---|
| `==` `!=` `&&` `\|\|` `!` `%` `??` `->` `=` `?` | JB0002 (`parse.rs:95`) | `` `is` ``, `` `be` ``, `` `let` ``, and the other core words | the phrase inside a sentence, such as `count is 1` or `Remember count as 1.` |
| `var` `return` `fn` `class` `import` `null` and the rest of that table | JB1003, JB1004, JB1005 (`parse.rs:138`) | `let`, `guard`, `to`, `use`, `nothing` | the English sentence in the table above |

`is`, `and`, `or`, `not`, and `mod` are legal inside an English sentence. A line that is core syntax is still rejected when those words appear in a core shape such as `1 is 1`.

## Error codes

`docs/reference/errors.md` lists JB1001 through JB1005 and then JB2001. Nothing in the repo uses JB1006 or JB1007.

**JB1006** is the one code for code syntax in a source file. The hint names the replacement sentence.

```text
JB1006: `count + 1` is code syntax. Write `count plus 1`.
```

One code, one hint per construct. The failure is one fact. The file used core syntax. A code per construct would add a dozen numbers for that one fact. JB0002 and JB1005 stay on the internal core parser, where they still hint core spellings. A user file hits JB1006 first.

**JB1007** is the one code for an English name that is not bound. The hint quotes the nearest export, or the sentence that would bind the name.

```text
JB1007: no adapter exports "Navier Stokes". The nearest name is "Navier-Stokes".
JB1007: this button has no English action name. Write `Call the action increment`.
```

One code for both messages. A missing action name and an unknown export are the same missing binding. The check runs when `jb check` reads the binding list, not at link time. The author is looking at the sentence. The link trap `unknown action` (`docs/abi/v1-freeze.md:83`) stays for a host that sends a symbol the module does not declare.

A near miss is one suggestion. The distance is Levenshtein at most 2 on the key below, which is the limit JCP-0010 already uses for a sentence hint. The message quotes the export's `english` field, not the key.

## Where the check sits

Two entries read a user file today.

`jb build` reaches `parse` through `tools/ir/src/lower.rs:61`. A capital first word selects English (`english_body.rs:2180`). `lower_source` reprints core text (`english_body.rs:2215`), and `parse_legacy` parses that string. A lowercase first word skips the lowerer and is core syntax.

`jb check` and `jb fmt` call `jb_fmt::analyze`. An English file stops in `sentence_report` (`tools/fmt/src/analyze.rs:152`) and never lowers. A core file goes to `total::analyze` (`analyze.rs:1504`). Profile rules are a third entry, `check::check` (`check.rs:541`). `jb-check core` calls `core_check` (`main.rs:67`).

The smallest mechanism is one predicate on those user entries. A `.jb` must be English. The lowerer is the only writer of core text. `parse_legacy` and `total::analyze` then run on that string, so a prose file is typechecked, which `sentence_report` does not do today. `jb-check core` stays for the core fixtures. IR and codegen do not change.

## English names

June, 2026-12-14: "Use the actual english name for things like say navier stoks and then the adapter would solve that as an exported type."

That settles action names. The author writes the English name. The lowerer does not invent `addStepToCount`. The generated scheme is `click_name` (`english_body.rs:1788`) and, in JCP-0010's desugar, action words joined by `_`. Both are superseded when this JCP is accepted. This branch does not edit the accepted spec.

A `.jb` uses the real English name, such as Navier-Stokes. It does not implement that concept. A host adapter exports the type. The English name binds to that export.

The plugin manifest in the plugin-contract draft rejects unknown fields (draft 0.2 §3.1). This JCP does not add a field to that manifest. `jb check` reads a separate binding list, which the adapter author owns.

```json
{
  "abiMajor": 2,
  "exports": [
    { "english": "Navier-Stokes", "kind": "type", "symbol": "navierStokes" },
    { "english": "increment", "kind": "action", "symbol": "increment" }
  ]
}
```

`kind` is `type` or `action`. `symbol` is an `LNAME` (`lexical.ebnf:6`). The checker rejects any other symbol at check time, so the reprinted core text stays inside the core grammar. The `.jb` never contains the symbol.

The key is only for matching. The compiler does not derive `symbol` from the key. Deriving it would be the generated-name scheme again, and `Navier-Stokes` is not an `LNAME`.

1. Normalize to Unicode NFC, then lowercase, then NFD, then drop combining marks (category Mn). `Naïve` and `Naive` match. `İ` becomes `i`.
2. Delete apostrophes U+0027, U+2019, U+2018, and U+02BC. `Euler's` and `Eulers` match. An apostrophe is not a word break.
3. Turn hyphen, en dash, em dash, and underscore into a space. `Navier-Stokes` and `Navier Stokes` match.
4. Split on whitespace, drop `a`, `an`, and `the`, and join with one space. JCP-0010 already drops those articles.
5. Do not stem and do not singularize. `Stokes` is a name, not the plural of `Stoke`.

Two exports with the same key are JB1007 on the binding list. The checker does not pick one. Word order matters. `Stokes Navier` does not match `Navier Stokes`.

The new sentence is part of this JCP.

`Call the action increment.`

It follows the click it names. The counter that the site shows becomes:

```text
Counter screen.
Start with the count at 0.
Start with the step at 1.
Show a "plus" button. When clicked, add the step to the count. Call the action increment.
Show a "minus" button. When clicked, subtract the step from the count. Call the action decrement.
Show a "reset" button. When clicked, change the count to 0. Call the action reset.
```

`Call the action` does not parse today. The other sentences match forms the lowerer already accepts, including `the` before a field name (`english_body.rs:512`). The binding symbols are `increment`, `decrement`, and `reset`. Those are the strings the site host already sends. Dan does not rename them for this rewrite. Reset restores `count` only. `step` stays 1 on every reachable state. Restoring both fields waits on the click block, JCP-0013.

A type the file defines still lowers through `pascal` (`english.rs:347`, `english_body.rs:824`). That name is internal. A type the file does not define uses the binding `symbol` instead of `pascal` of the English words.

An exported type may appear as a name. It is not a guest value in this JCP. The plugin contract forbids a new wasm import, and ABI 2.0 has no JSON tag for an opaque host value (`docs/abi/v1-freeze.md` records records, lists, maps, and enums). A `State` field of an exported type is JB1007. The message says the name is bound and ABI 2.0 cannot store the value. No ABI JCP is opened here, because the binding itself does not change a byte on the wire.

`jb_event` still carries the raw case name (`docs/abi/v1-freeze.md:77`). That name is the action `symbol`. `jb_state` is unchanged. The plugin contract's three kinds, `send`, and the closed `provides` list stay as drafted.

## Migration

Read on `a3bff097`, then typechecked with `jb_check::total::analyze`.

Examples 01 through 06 are already English. The first code word of each file is `Say`, `A`, `An`, or `Remember`. `lower_source` reprints 03 to core text with `let area be 3.14159 * radius * radius`. Analyze reports no errors for 01, 02, 05, and 06. It reports JB2005 on `radius` and `width` in 03, and JB2018 plus JB2005 in 04, because that pass does not treat a derived field's sibling as in scope. The prior audit on this commit reported codegen IR for all six. This docs change did not re-run codegen.

Examples 07 through 10 are core syntax. A prose rewrite still needs the gaps below, and three of them fail this type pass as core text. 07 reports JB2003 at line 9, `these operands do not have this operator`, on the `reduce` and `asFloat` line. It needs a three-argument call, a sum, an empty list, `test`, `expect`, and `export`. 08 typechecks per file and has no loaded module, so `use shapes.geometry` cannot see `geometry`. It needs `use`, `export`, a qualified name, and `the square root of`. 09 `main.jb` reports JB2005 at line 35, `unknown name todo`. `store.jb` reports no errors. The example needs list append, a generic store, `where`, and `std.store`. 10 reports JB2019 at line 15, `` `or else` needs an or-type on the left ``. `If the email is not nothing` is pattern 12. SPEC §8.11 (`spec/SPEC.src.md:421`) already requires narrowing on a member path, and this pass has none. That is a checker fix against the current spec, not a new sentence.

`site/demos/counter-store.jb` is the core store the site shows. The rewrite is the screen above. `site/demos/pq-browser.jb` is `cryptoProve()` and `print`. It is a host self-test. It leaves the domain demos. See open question 2.

`examples/violations/` tests rejections (JB1002, JB2011, JB2012, nested `if`, derive-don't-store). Those rules stay on `jb-check core`, so the fixtures move to the core corpus and out of `examples/`. New strict negatives, one file per construct, expect JB1006 and the English hint. A user file that says `sum be sum + price` is JB1006. It does not reach JB1002.

## Vocabulary gaps

Each gap grows the closed vocabulary. None of them brings core syntax back.

| JCP | Gap | Proposed sentence |
|---|---|---|
| 0013, reserved | Click block order | Sentences under `When clicked:` run from top to bottom. |
| 0014, PR #56 | One pattern list | No new sentence. SPEC §5.6 adopts the JCP-0010 numbers when June accepts it. |
| 0016 | A call with more than one argument | `the clamp of the value, the low, and the high` |
| 0017 | A sum | `the sum of the values` |
| 0018 | A written conversion | `the decimal of the count` |
| 0019 | Tests | `Test "clamp keeps the value".` and `Expect the clamp of 5, 0, and 10 is 5.` |
| 0020 | Modules | `Use shapes.geometry.` and `Share distance.` |
| 0021 | List growth | `an empty list of text` and `the items with the task added` |
| 0022 | Square root | `the square root of the distance` |
| 0023 | A generic store | `A store of a state and an action, where the state is plain.` |

`a group of` is in the phrase list (`english.rs:93`) and `parse_type_atom` does not match it. It belongs with JCP-0021. It is not required by examples 07 through 10.

## PR sequence

#55 and #56 land first, in either order. #55 is the English lowering fix for `To` answer types, `Say` of a non-text value, and loud failures for a screen, a title, and a click used in the wrong place. The task records it as approved and waiting on June to merge. GitHub still shows it as a draft, and the review list was empty when this plan was written. #56 is JCP-0014, Proposed, approved on the same terms, and it is not a draft. This plan does not redo either PR. The later merge of #56 and this branch must keep both CHANGELOG sections. Both insert a heading above `## 2026-12-13: JCP-0012`.

This branch is docs only, plus one ignore so `docs/plans/` is hand-written, the same way `docs/adr/` already is (`tools/docs/src/check.rs`). Its gates are `python3 tools/build_spec.py --check` and `jb-docs check`. The docs check should show the 8 known problems and no new one.

After June accepts JCP-0015, the implementation PRs follow. Each one ends green on `cargo test --manifest-path tools/Cargo.toml`, `jb-conformance`, `hosts/verify-all.sh`, `tools/fuzz/run-soak.sh`, and `jb-docs check`. There is no opt-in flag.

1. Checker narrowing for SPEC §8.11, then one vocabulary JCP per row above, and the matching example rewritten in the same PR. 01 through 06 stay byte-stable.
2. The binding list, JB1007, and `Call the action`, with new fixtures only.
3. Move `examples/violations/` onto `jb-check core`. Move `pq-browser.jb` out of the domain demos. Rewrite `counter-store.jb` as the screen above. Then JB1006 rejects core syntax in every remaining `.jb`.

Host edits stay with Dan, after approval, and they are out of scope here. The authored names match the host's current `increment`, `decrement`, and `reset`.

## Open questions

1. **Strict is the default.** The last PR removes core syntax from user files. No opt-in flag. An opt-in flag would keep the dialect this proposal closes.
2. **Drop `pq-browser.jb` from the domain demos and label the wasm a host proof.** The file is a crypto self-test, and the vocabulary has no sentence for it.
3. **Settled by June on 2026-12-14.** The author writes the English name. The binding list supplies the symbol. See the English names section. This branch does not change JCP-0012 or the spec.
4. **Grow the vocabulary until 07 through 10 are English.** Those files are domain logic. Hiding them leaves the gaps in place.
5. **Click sentences run from top to bottom.** That is the order the lines are written. JCP-0013 owns the rule. The block is not lowered today (`english_body.rs:260`).
6. **A `To` with no `Answer` stays JB2004. `Say yes` prints `true`.** PR #55 implements both. Bool description is already `true` and `false`.

## Token cost

JCP-0010 measured examples 01 through 06 at 1313 to 1895 cl100k tokens, **+44%**. Strict mode makes that English the only source form, so it does not add a second copy of the program. The new sentence is `Call the action <name>.`, once per button. This docs change did not re-tokenize. The added cost is those short sentences, and camelCase identifiers leave the source. That last sentence is an inference, not a new measurement.
