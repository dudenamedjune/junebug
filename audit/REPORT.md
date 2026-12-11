# Operator completeness and total semantics

Junebug spec v0.1.2, read from `SPEC.md` and `grammar/syntax.ebnf` on this branch. The spec and the grammar were not edited. `tools/` was not edited: `tools/conformance.py` says no junebug interpreter exists, so the reference evaluator is the Rust crate `audit/eval`, written from the spec text. IEEE helpers in that crate are a labeled reading of the float gaps, not spec results.

## How the grid was built

The operator list is the intersection of the grammar productions (`fail_expr`, `orelse_expr`, `or_expr`, `and_expr`, `not_expr`, `cmp_op`, `add_op`, `mul_op`, unary `-` and `try`) and the §6 op list. Extracted 18 operators. Grammar/spec mismatches: 0. Precedence notes (grammar nesting against the §5.4 table): 0.

Same-type cells are one operator against one type. Types: Int, Float, Bool, Text, Nothing, enum-plain, enum-payload, struct, List, Map, Set, maybe, result, function. Mixed-type pairs (the two operands differ) are counted separately.

## Gap count

15 unique gaps. Same-type grid: 252 cells, of which 87 are open (6 partial, 80 ambiguous, 1 undefined). Closed: 53 value rules, 112 compile or panic codes. Mixed pairs: 2548 (906 open, 1638 JB2003, 4 a stated value rule).

Open cells by gap id (a cell can name more than one gap):

| gap | same-type cells |
|---|---|
| `bool-operand` | 39 |
| `enum-order` | 4 |
| `float-arith` | 5 |
| `float-cmp` | 4 |
| `float-mod` | 1 |
| `int-div-min` | 1 |
| `int-mod-min` | 1 |
| `int-mod-zero` | 1 |
| `map-equality` | 2 |
| `orelse-non-or` | 12 |
| `orelse-result-type` | 2 |
| `set-equality` | 2 |
| `short-circuit-polarity` | 2 |
| `try-non-or` | 12 |

`eq-different-types` is the mixed-pair gap. It is not in the same-type table. `maybe` compared with `Nothing` by `is` is the §8.11 narrowing case and is counted in the mixed defined column.

### The gaps

**float-arith** — Float + - * / and unary - are not given operations. §8.1 says Float is ieee-754 binary64 and that Int does not convert to it. It does not say that `+` `-` `*` `/` or unary `-` are the IEEE-754 operations. §15.7 and §15.8 use `+`, `-` and `/` on ordinary finite floats, which shows the operators apply, not what overflow or division by zero do. §9.8 lists overflow (JB5001) and division by zero (JB5003) with no type restriction. IEEE-754 default handling yields ±infinity for both. Those two readings disagree, so the cells are not total.

**float-mod** — Float mod is not specified. §8.1 attaches `mod` to the Int row only. IEEE-754 has remainder (sign follows the divisor) and the C `fmod` family (sign follows the dividend). The spec names neither, and it never says `mod` accepts Float.

**float-cmp** — Ordered Float comparisons do not say what NaN and -0.0 do. §8.4 lists Float as Comparable and does not define the order. §9.6 attaches IEEE rules to `is` and `is not` only (`nan is nan` is false). It does not say whether `<` is the IEEE unordered compare (NaN yields false, and -0.0 < 0.0 is false), totalOrder, or a panic. `is` itself is decided.

**int-div-min** — Int.min / -1 is not named. The quotient is 2^63, which is not a 64-bit signed value. §8.1 says overflow panics (JB5001), then says `/` truncates toward zero and division by zero panics (JB5003). It never says an unrepresentable quotient is overflow. Reading A: JB5001. Reading B: only JB5003 is a division panic, and this input is unspecified.

**int-mod-zero** — mod by zero is not named. §8.1 and §9.8 call JB5003 division by zero. `mod` is not division. The sign-of-dividend rule does not say what a zero divisor does. Reading A: JB5003, same as `/`. Reading B: unspecified.

**int-mod-min** — Int.min mod -1 is not named. The remainder of a truncating division is 0, which fits in Int, and 0 has no sign to get wrong. The quotient does not fit. §8.1's overflow sentence might be read as panicking anyway. Reading A: the value 0. Reading B: JB5001.

**enum-order** — Case order has no direction. §8.4 says payload-less enums are Comparable by case order. It does not say whether the first declared case is the least or the greatest. Payload enums are not in the Comparable list, so `<` on those is JB2003.

**short-circuit-polarity** — and/or short-circuit, but not on which value. §9.3 says `and` and `or` short-circuit and does not say which left-hand value skips the right-hand operand. The English words decide the result values (so De Morgan is about those values). They do not, by themselves, write down the skip condition. The usual reading is: `and` skips on false, `or` skips on true.

**bool-operand** — and, or and not are never given an operand type. No sentence says these operators require Bool. §8.9 rejects truthiness for `if` (`if count` is JB2003) and does not mention `and`, `or` or `not`. An or-type failure is not a Bool. Reading A: JB2003, the nearest type-mismatch code. Reading B: the diagnostic is unspecified. Either way it is not a boolean operation and a failure is not false.

**orelse-result-type** — or else on two or-types has no result type. §9.4: if the left is nothing or a failure, the result is the right operand; the examples unwrap a success when the right side has the success type (`or else 0`). When both operands are `T or nothing` or `T or E`, the success branch yields T and the empty branch yields an or-type. The spec does not say which type the expression has, or whether the success is rewrapped.

**orelse-non-or** — or else on a plain value is not specified. §9.3 and §9.4 talk about nothing and failure. A plain Int is neither, so the right side would never run. The spec does not say whether that is JB2003 or whether the operator is then the identity.

**try-non-or** — try on a non-or value has two plausible codes. §9.4 defines `try` on failure, success and maybe, and JB2007 when the enclosing `gives` is not a compatible or-type. It does not say which code applies when the operand itself is not an or-type. Reading A: JB2003. Reading B: JB2007.

**map-equality** — Map equality may or may not see insertion order. §9.6 says `is` is structural. §14.3 says map entries iterate in insertion order. §10.1 says is-equal values cannot be told apart. If iteration order is observable, two maps with the same entries in different orders are not `is`. If structural means the entry set, they are. Both readings are in the text.

**set-equality** — Set equality has no item order to be structural about. §14.3 gives `Set` an `items` list and does not say the order. §10.1 then cannot be implemented: if `items` may return two orders, programs can tell the sets apart, so `is` would be false for the same elements. If `items` must be sorted, the spec never says so.

**eq-different-types** — is across two different types has no signature. §8.9 forbids implicit conversions. §9.6 says `is` is structural on Equatable types and does not say the operands must share a type. `1 is 1.0` can be read as JB2003 or as false. `x is nothing` on a `T or nothing` is the one case §8.11 actually defines.

Ranked by what a lowering would get wrong, not by cell count:

1. `int-div-min`, `int-mod-min`, `int-mod-zero`. These are the inputs on which LLVM `sdiv`/`srem` are undefined behavior.
2. `float-arith`. IEEE infinity versus a §9.8 panic, on every float arithmetic operator.
3. `float-cmp`. NaN and -0.0 under `<` `<=` `>` `>=`.
4. `float-mod`. No operation is named.
5. `short-circuit-polarity`. Which boolean value skips the right operand.
6. `enum-order`. Case order has no direction.
7. `map-equality`, `set-equality`. Structural `is` versus observable order.
8. `bool-operand`. `and` / `or` / `not` have no operand type, so an or-type failure has no diagnostic code.
9. `try-non-or`, `orelse-result-type`, `orelse-non-or`. Control operators whose result type or error code is not written down.

## Corner cases

| case | spec |
|---|---|
| `Int.min / -1` | ambiguous (`int-div-min`). Quotient 2^63 does not fit. Overflow is JB5001, and the division paragraph never says an unrepresentable quotient is overflow. |
| `Int.min mod -1` | ambiguous (`int-mod-min`). Truncating remainder is 0, which fits. The quotient does not. |
| `mod` with a negative operand | defined. Toward zero, remainder takes the sign of the dividend (§8.1). `5 mod 2` is 1, `5 mod -2` is 1, `-5 mod 2` is -1, `-5 mod -2` is -1, `7 mod -3` is 1, `-7 mod 3` is -1, `-7 mod -3` is -1. |
| `mod` by 0 | ambiguous (`int-mod-zero`). JB5003 says division by zero. |
| `/` by 0 | JB5003. |
| `nan is nan` | false (§9.6). |
| `-0.0 is 0.0` | true (§9.6, IEEE equality). |
| `nan < x`, `-0.0 < 0.0` | undefined as a spec rule (`float-cmp`). An IEEE reading of both is false. |
| Text order | lexicographic by Unicode scalar (§8.4). Not locale, not UTF-16 code units. A shorter string that is a prefix is less. UTF-8 byte order matches scalar order for well-formed text; UTF-16 does not. |
| structs, payload enums | no order. `<` is JB2003 (§8.4). |
| payload-less enums | comparable by case order, direction unstated (`enum-order`). |
| `and` / `or` / `not` on an or-type failure | not a boolean operation. The failure is not false (§8.9 has no truthiness). The diagnostic code is not stated (`bool-operand`). |
| `not a is b` | defined. `not` is level 5, `is` is level 6, so this is `not (a is b)`. `(not a) is b` needs parentheses. `a is b is c` is JB1001. |

Parser trees from `audit/eval` (the grammar chain, not a second grammar):

- `not a is b` → `not(Is(a,b))`
- `not a is not b` → `not(IsNot(a,b))`
- `(not a) is b` → `Is(not(a),b)`
- `not a < b` → `not(Lt(a,b))`
- `not a and b` → `And(not(a),b)`
- `a or b and c` → `Or(a,And(b,c))`
- `a + b * c` → `Add(a,Mul(b,c))`
- `a - b - c` → `Sub(Sub(a,b),c)`
- `a or else b or else c` → `OrElse(a,OrElse(b,c))`
- `fail a or b` → `fail(Or(a,b))`
- `- a * b` → `Mul(neg(a),b)`
- `try - a` → `try(neg(a))`
- `a is b is c` → JB1001 comparison does not chain

Wasmtime on the same corners (the spec column is the evaluator; wasmtime is the engine, which wraps or traps where the spec panics or is open):

- `-9223372036854775808 div_s -1`: spec open int-div-min, wasmtime trap (wasm trap: integer overflow)
- `-9223372036854775808 rem_s -1`: spec open int-mod-min, wasmtime value 0
- `1 div_s 0`: spec panic JB5003, wasmtime trap (wasm trap: integer divide by zero)
- `1 rem_s 0`: spec open int-mod-zero, wasmtime trap (wasm trap: integer divide by zero)
- `5 div_s -2`: spec value -2, wasmtime value -2
- `5 rem_s -2`: spec value 1, wasmtime value 1
- `-5 div_s 2`: spec value -2, wasmtime value -2
- `-5 rem_s 2`: spec value -1, wasmtime value -1
- `-5 div_s -2`: spec value 2, wasmtime value 2
- `-5 rem_s -2`: spec value -1, wasmtime value -1
- `9223372036854775807 add 1`: spec panic JB5001, wasmtime value -9223372036854775808
- `neg -9223372036854775808`: spec panic JB5001, wasmtime value -9223372036854775808
- `nan is nan`: spec false (§9.6), wasmtime f64.eq Ok(false)
- `-0.0 is 0.0`: spec true (§9.6), wasmtime f64.eq Ok(true)
- `nan < 1.0`: spec open (float-cmp); IEEE reading false, wasmtime f64.lt Ok(false)
- `-0.0 < 0.0`: spec open (float-cmp); IEEE reading false, wasmtime f64.lt Ok(false)

## Tests

Property and differential counts are `junebug_eval::run_proofs()`. The in-process fuzzer is a bounded loop inside that call, separate from libFuzzer. `cargo test -p junebug-eval` on rustc 1.83.0: 8 passed, 0 failed.

- De Morgan: 8/8 pairs passed (`not (a and b)` equals `not a or not b`, and the dual).
- Short-circuit: right-hand side skipped 2 times and evaluated 2 times. The skip reading used here is `and` on false and `or` on true, which is the usual reading of `short-circuit-polarity`, not a sentence in §9.3.
- Division identity `a is (a / b) * b + a mod b`, only where `/`, `mod`, `*` and `+` all return values: 173471 checked, 173471 passed, 1 left open by the spec, 0 reconstruction panics (the quotient and remainder fit, the product does not).
- Same identity in i128, including `Int.min / -1`: 173472/173472 passed.
- Against Rust `checked_add/sub/mul/div/rem/neg`: 869862 cases, 869443 agree, 419 spec-open (not a failure), 0 disagree.
- Negative `mod` hand cases: 9/9. Text order cases: 9/9. Float `is` cases (NaN, -0.0): 6/6.
- In-process expression fuzz: 50000 executions, no panic.

### Spec evaluator against wasmtime, same inputs

Integer inputs are 19 values (0, ±1, ±2, ±3, ±5, ±7, ±9, ±100, min, max, min/2, max/2), every pair. Float inputs are 14 bit patterns (both zeros, ±1, ±inf, two NaN payloads, min, max, min positive, 1.5, -2.5). Float arithmetic is the IEEE reading, because the spec cell is open.

| op | cases | values agree | panic and trap | spec panic, wasm wraps | spec open, wasm value | spec open, wasm trap | disagree |
|---|---|---|---|---|---|---|---|
| add | 361 | 327 | 0 | 34 | 0 | 0 | 0 |
| sub | 361 | 327 | 0 | 34 | 0 | 0 | 0 |
| mul | 361 | 253 | 0 | 108 | 0 | 0 | 0 |
| div | 361 | 341 | 19 | 0 | 0 | 1 | 0 |
| mod | 361 | 341 | 0 | 0 | 1 | 19 | 0 |
| neg | 19 | 18 | 0 | 1 | 0 | 0 | 0 |

`add`/`sub`/`mul`/`neg` wrap in wasm, so overflow is the "spec panic, wasm wraps" column. `div_s` traps on 0 (agree with JB5003) and on `Int.min / -1` (spec open). `rem_s` traps on 0 (spec open) and returns 0 for `Int.min rem -1` (spec open).

| IEEE op | cases | bit-equal | both NaN, payload differs | mismatch |
|---|---|---|---|---|
| add | 196 | 196 | 0 | 0 |
| sub | 196 | 196 | 0 | 0 |
| mul | 196 | 196 | 0 | 0 |
| div | 196 | 196 | 0 | 0 |
| neg | 14 | 14 | 0 | 0 |

| compare | cases | agree | disagree | what it is |
|---|---|---|---|---|
| is (f64.eq, spec §9.6) | 196 | 196 | 0 | spec §9.6 |
| lt | 196 | 196 | 0 | IEEE reading of float-cmp, not a spec result |
| le | 196 | 196 | 0 | IEEE reading of float-cmp, not a spec result |
| gt | 196 | 196 | 0 | IEEE reading of float-cmp, not a spec result |
| ge | 196 | 196 | 0 | IEEE reading of float-cmp, not a spec result |

### WebAssembly spec test suite on wasmtime 28.0.1

Files from the official suite (`i64.wast`, `f64.wast`, `f64_cmp.wast`), parsed with the `wast` crate and executed on wasmtime. `nan:canonical` accepts either sign with only the quiet bit set. `nan:arithmetic` accepts any quiet NaN. This validates the engine. It does not close a junebug gap.

| file | directives | return pass | return fail | trap pass | trap fail | invalid pass | invalid fail | malformed pass | malformed fail | skipped |
|---|---|---|---|---|---|---|---|---|---|---|
| `i64.wast` | 416 | 374 | 0 | 10 | 0 | 29 | 0 | 0 | 2 | 0 |
| `f64.wast` | 2514 | 2500 | 0 | 0 | 0 | 11 | 0 | 0 | 2 | 0 |
| `f64_cmp.wast` | 2407 | 2400 | 0 | 0 | 0 | 6 | 0 | 0 | 0 | 0 |

First failures in `/tmp/oracles/wasm-testsuite/i64.wast`:

- assert_malformed wanted "unexpected token" got expected a i64
     --> <anon>:1:31
      |
    1 | (func (result i64) (i64.const nan:arithmetic)) 
      |                               ^
- assert_malformed wanted "unexpected token" got expected a i64
     --> <anon>:1:31
      |
    1 | (func (result i64) (i64.const nan:canonical)) 
      |                               ^

First failures in `/tmp/oracles/wasm-testsuite/f64.wast`:

- assert_malformed wanted "unexpected token" got expected a float
     --> <anon>:1:31
      |
    1 | (func (result f64) (f64.const nan:arithmetic)) 
      |                               ^
- assert_malformed wanted "unexpected token" got expected a float
     --> <anon>:1:31
      |
    1 | (func (result f64) (f64.const nan:canonical)) 
      |                               ^

The malformed rows are a phrase mismatch. wast 221 rejected `nan:arithmetic` and `nan:canonical` inside a module (`expected a i64`, `expected a float`). The suite's required substring is `unexpected token`. The modules were not accepted. Every `assert_return`, `assert_trap`, and `assert_invalid` in these three files passed.

### Berkeley TestFloat

Level 1 vectors from `testfloat_gen` (SoftFloat 3e). Arithmetic and `f64_eq` / `f64_lt` are compared to the host IEEE operations. `f64_rem` is IEEE remainder and is compared to Rust `%` on purpose.

| op | lines | equal | both NaN, payload differs | mismatch |
|---|---|---|---|---|
| `f64_add` | 46464 | 46464 | 0 | 0 |
| `f64_sub` | 46464 | 46464 | 0 | 0 |
| `f64_mul` | 46464 | 46464 | 0 | 0 |
| `f64_div` | 46464 | 46464 | 0 | 0 |
| `f64_rem` | 46464 | 36651 | 0 | 9813 |
| `f64_eq` | 46464 | 46464 | 0 | 0 |
| `f64_lt` | 46464 | 46464 | 0 | 0 |

- `f64_add`: host IEEE op (the float-arith reading) versus SoftFloat bits
- `f64_sub`: host IEEE op (the float-arith reading) versus SoftFloat bits
- `f64_mul`: host IEEE op (the float-arith reading) versus SoftFloat bits
- `f64_div`: host IEEE op (the float-arith reading) versus SoftFloat bits
- `f64_rem`: compared with Rust f64 %, which is not IEEE remainder. Mismatches are the float-mod evidence.
- `f64_eq`: spec `is` / IEEE equality versus SoftFloat f64_eq
- `f64_lt`: IEEE `<` reading (float-cmp gap) versus SoftFloat f64_lt. Not a spec result.

### UBSan

`audit/lower/ubsan.c` compiled with `-fsanitize=undefined -fno-sanitize-recover=undefined -O1`. A non-zero exit and a sanitizer line is the observation.

- sdiv Int.min/-1 (`d`): exit 1, /agent/repos/junebug/audit/lower/ubsan.c:21:32: runtime error: division of -9223372036854775808 by -1 cannot be represented in type 'int64_t' (aka 'long')
- srem Int.min/-1 (`m`): exit 1, /agent/repos/junebug/audit/lower/ubsan.c:22:37: runtime error: division of -9223372036854775808 by -1 cannot be represented in type 'int64_t' (aka 'long')
- add max+1 (`a`): exit 1, /agent/repos/junebug/audit/lower/ubsan.c:23:37: runtime error: signed integer overflow: 9223372036854775807 + 1 cannot be represented in type 'int64_t' (aka 'long')
- neg Int.min (`n`): exit 1, /agent/repos/junebug/audit/lower/ubsan.c:24:32: runtime error: negation of -9223372036854775808 cannot be represented in type 'int64_t' (aka 'long'); cast to an unsigned type to negate this value to itself

### libFuzzer

See the libFuzzer section appended by the fuzz run if `audit/generated/fuzz.txt` exists.

`cargo +nightly fuzz run expr -- -max_total_time=45 -timeout=10 -rss_limit_mb=2048` from `audit/fuzz`. cargo-fuzz 0.13.2, libFuzzer, address sanitizer, rustc 1.102.0-nightly (e25a27c33 2026-12-10). Exit 0. `Done 799203 runs in 46 second(s)`. Final line: `#799203 DONE cov: 602 ft: 2517 corp: 732/113Kb lim: 2974 exec/s: 17373 rss: 527Mb`. No crash, no sanitizer report.

The C++ standard library was not on clang's default search path for `--target=x86_64-unknown-linux-gnu`. The run used `CPLUS_INCLUDE_PATH=/usr/include/c++/13:/usr/include/x86_64-linux-gnu/c++/13` and `LIBRARY_PATH=/usr/lib/gcc/x86_64-linux-gnu/13:/usr/lib/x86_64-linux-gnu`. An earlier `cargo +nightly fuzz run` without those paths failed to compile (`cstdint` not found) and is not this count.

The in-process loop inside `run_proofs` (50000 executions) is a different run.

## Lowering

A flag means the obvious instruction is undefined behavior or poison on an input junebug must reject or that the spec leaves open. The checked form (`llvm.s*.with.overflow` plus a branch, or an explicit wasm check) is not UB.

| op | llvm | wasm | UB or poison if unchecked | note |
|---|---|---|---|---|
| add | llvm.sadd.with.overflow.i64, then a branch to the panic. Plain `add` wraps. `add nsw` is poison on overflow. | i64.add, which wraps mod 2^64 and does not trap | yes | The C/clang lowering of signed `+` is `add nsw`, poison on overflow, which is not a catchable panic. Wasm `i64.add` is defined and wrong for JB5001 unless a check is emitted in front of it. Checked lowering is not UB. |
| sub | llvm.ssub.with.overflow.i64. `sub nsw` is poison on overflow. | i64.sub, wrapping | yes | Same split as add. `sub nsw` of 0 and Int.min is the unary-minus case. |
| mul | llvm.smul.with.overflow.i64. `mul nsw` is poison on overflow. | i64.mul, wrapping | yes | Same split as add. |
| neg | llvm.ssub.with.overflow.i64(0, x). `sub nsw` is poison when x is Int.min. | no i64.neg. i64.sub of 0 and x wraps, so Int.min stays Int.min | yes | §8.1 makes -Int.min JB5001. Both targets need an explicit check. Wasm wraps; it does not trap. |
| div | sdiv. Division by zero is undefined behavior. Overflow, the example being Int.min / -1, is also undefined behavior. | i64.div_s. Traps on divisor 0 and on Int.min / -1. The trap reasons differ (divide by zero vs overflow). | yes | LLVM sdiv is UB, not a trap, so it cannot implement JB5003 or JB5001 without a check in front. Wasm's trap is defined. It still cannot name JB5001 versus JB5003 unless the embedder reads the trap reason. The spec itself leaves Int.min / -1 ambiguous (int-div-min). |
| mod | srem. Division by zero is undefined behavior. LangRef also makes Int.min % -1 undefined behavior, so srem can be lowered to an instruction that returns both quotient and remainder. | i64.rem_s. Traps only on divisor 0. Int.min rem -1 is 0 and does not trap. | yes | Unchecked srem is UB on both holes the spec leaves open (mod 0, Int.min mod -1). Wasm is defined on Int.min mod -1 and returns 0, which is reading A of int-mod-min. If reading B (JB5001) is chosen, Wasm needs an explicit check because it does not trap. |
| lt/le/gt/ge on Int | icmp slt / sle / sgt / sge | i64.lt_s / le_s / gt_s / ge_s | no | Total signed order. No overflow. |
| is/isnot on Int | icmp eq / ne | i64.eq / ne | no | No overflow. |
| is/isnot on Float | fcmp oeq / une. oeq is false if either operand is NaN. ueq would make `nan is nan` true, which §9.6 forbids. | f64.eq / ne. Both are false when either operand is NaN. f64.eq of -0.0 and 0.0 is 1. | no | Not UB. The wrong fcmp predicate (ueq, uno) violates §9.6 without being poison. This is the one float comparison the spec actually states. |
| lt/le/gt/ge on Float | fcmp olt / ole / ogt / oge if the IEEE unordered reading is chosen. NaN yields false. olt of -0.0 and 0.0 is false. | f64.lt / le / gt / ge, same IEEE unordered compare | no | Not UB. The spec does not say this is the operation (float-cmp). `fcmp ult` would treat NaN as ordered and would be a silent wrong answer, not poison. |
| Float + - * / | fadd / fsub / fmul / fdiv. No undefined behavior. Overflow is ±inf. Division by zero is ±inf. | f64.add / sub / mul / div. Same IEEE defaults. No trap. | no | Not UB or poison. If §9.8 is read as panicking on float overflow and division by zero, both instructions are the wrong semantics unless a check is added. NaN payloads differ between x86, SoftFloat and Wasm's canonical NaN; the spec says nothing about payloads. |
| and/or | a conditional branch. `and`/`or` on i1 evaluates both operands, because both are already values. | br_if. i32.and / i32.or also evaluate both. | no | The bitwise instructions are not UB, and they violate §9.3. If the right operand contains an sdiv, forcing it to run turns a skipped panic into LLVM undefined behavior. The branch is the check. |
| not | xor i1, true | i32.eqz, or i32.xor with 1 | no | No overflow. Operand must already be Bool; that check is in the type checker (the bool-operand gap). |
| orelse / try / fail | conditional branch and return. No arithmetic instruction. | br_if and return | no | Control transfers. No poison. The type rules are the orelse and try gaps, not the instructions. |
| Text + and ordered compare | no arithmetic instruction. A length-checked copy, then icmp of scalar values. | memory copy and a loop of i32 comparisons of scalars | no | A missing length check is a memory-safety bug in the runtime, not an instruction that is poison on a defined input. Scalar order is not a locale compare and not a UTF-16 code-unit compare. |
| List + | allocate and copy. No arithmetic flag. | memory copy | no | §14.3. Map and Set have no `+`. |
| structural is | field-wise icmp / fcmp oeq / memcmp of scalars. No single instruction. | the same, in a loop | no | Map and Set are the equality gaps. A function value is rejected before lowering (JB2003, §9.6). |

Flagged: add, sub, mul, neg, div, mod.

## Missing operators

Not in v0.1.2, and not added. §2.5 adopts a spelling only when it saves at least 1% of the corpus and still reads as a sentence. The corpus mean cited there is 2412. This measurement did not re-run `experiments/tokens.py`.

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

One use saves at most 2 tokens, which is 0.083% of 2412. That is under the 1% bar (about 24 tokens) for every pair, on every tokenizer that loaded.

What the numbers show, without a yes or no on adding them:

- Multi-word spellings (`bit and`, `bit or`, `bit xor`, `bit not`, `shifted left by`, `shifted right by`, `to the power`) cost 1 or 2 more tokens than the symbol, on all six tokenizers, per use. The saving is real and small.
- `xor` ties `!=` on all six. `xor` is one token cheaper than the existing `is not`. A boolean xor is that relation.
- `implies` ties both `=>` and `->` on all six. `=>` is already the lambda arrow. `->` is the foreign spelling the spec rejects for `gives`.
- `UInt` is cheaper than `u64` (mean +1.17 for the symbol) and cheaper than `unsigned Int`. There is no symbol that wins.
- The §2.5 bar is about the corpus, not about one line. None of these spellings clear it by being used once. Whether they are worth having is a product call.

Prototype branches, each with a sample `.jb` and `NOTES.md` only, never `SPEC.md`:

- `cursor/operator-proto-bitwise-and`
- `cursor/operator-proto-bitwise-or`
- `cursor/operator-proto-bitwise-xor`
- `cursor/operator-proto-bitwise-not`
- `cursor/operator-proto-shifts`
- `cursor/operator-proto-power`
- `cursor/operator-proto-unsigned`
- `cursor/operator-proto-xor`
- `cursor/operator-proto-implies`

## Machine

- CPU: Intel(R) Xeon(R) Processor, 4 processors, x86_64
- rustc (stable, property tests): rustc 1.83.0 (90b35a623 2024-11-26)
- rustc (this harness): rustc 1.102.0-nightly (e25a27c33 2026-12-10)
- wasmtime crate: 28.0.1. wast crate: 221.0.2.
- The harness is linked with nightly because cargo 1.83 cannot parse the current crates.io `wat` manifest (`edition2024`), which the wasmtime 28 dependency range resolves to. The eval crate itself has no dependencies and its tests run on stable 1.83.

## Same-type grid

Outcome is exactly one of: a section (value rule), `JB####` (compile or panic), `ambiguous`, or `undefined`. Partial cells cite the rule that covers the other inputs and name the hole.

| op | type | outcome | gaps | what the spec says |
|---|---|---|---|---|
| `fail` | Int | §9.4 | — | returns that failure from the enclosing function. The type of `fail` is Never (§8.1). Any type may be a failure type (§8.6) |
| `fail` | Float | §9.4 | — | returns that failure from the enclosing function. The type of `fail` is Never (§8.1). Any type may be a failure type (§8.6) |
| `fail` | Bool | §9.4 | — | returns that failure from the enclosing function. The type of `fail` is Never (§8.1). Any type may be a failure type (§8.6) |
| `fail` | Text | §9.4 | — | returns that failure from the enclosing function. The type of `fail` is Never (§8.1). Any type may be a failure type (§8.6) |
| `fail` | Nothing | §9.4 | — | returns that failure from the enclosing function. The type of `fail` is Never (§8.1). Any type may be a failure type (§8.6) |
| `fail` | enum-plain | §9.4 | — | returns that failure from the enclosing function. The type of `fail` is Never (§8.1). Any type may be a failure type (§8.6) |
| `fail` | enum-payload | §9.4 | — | returns that failure from the enclosing function. The type of `fail` is Never (§8.1). Any type may be a failure type (§8.6) |
| `fail` | struct | §9.4 | — | returns that failure from the enclosing function. The type of `fail` is Never (§8.1). Any type may be a failure type (§8.6) |
| `fail` | List | §9.4 | — | returns that failure from the enclosing function. The type of `fail` is Never (§8.1). Any type may be a failure type (§8.6) |
| `fail` | Map | §9.4 | — | returns that failure from the enclosing function. The type of `fail` is Never (§8.1). Any type may be a failure type (§8.6) |
| `fail` | Set | §9.4 | — | returns that failure from the enclosing function. The type of `fail` is Never (§8.1). Any type may be a failure type (§8.6) |
| `fail` | maybe | §9.4 | — | returns that failure from the enclosing function. The type of `fail` is Never (§8.1). Any type may be a failure type (§8.6) |
| `fail` | result | §9.4 | — | returns that failure from the enclosing function. The type of `fail` is Never (§8.1). Any type may be a failure type (§8.6) |
| `fail` | function | §9.4 | — | returns that failure from the enclosing function. The type of `fail` is Never (§8.1). Any type may be a failure type (§8.6) |
| `orelse` | Int | ambiguous | orelse-non-or | the left operand is neither nothing nor a failure |
| `orelse` | Float | ambiguous | orelse-non-or | the left operand is neither nothing nor a failure |
| `orelse` | Bool | ambiguous | orelse-non-or | the left operand is neither nothing nor a failure |
| `orelse` | Text | ambiguous | orelse-non-or | the left operand is neither nothing nor a failure |
| `orelse` | Nothing | ambiguous | orelse-non-or | the left operand is neither nothing nor a failure |
| `orelse` | enum-plain | ambiguous | orelse-non-or | the left operand is neither nothing nor a failure |
| `orelse` | enum-payload | ambiguous | orelse-non-or | the left operand is neither nothing nor a failure |
| `orelse` | struct | ambiguous | orelse-non-or | the left operand is neither nothing nor a failure |
| `orelse` | List | ambiguous | orelse-non-or | the left operand is neither nothing nor a failure |
| `orelse` | Map | ambiguous | orelse-non-or | the left operand is neither nothing nor a failure |
| `orelse` | Set | ambiguous | orelse-non-or | the left operand is neither nothing nor a failure |
| `orelse` | maybe | §9.4 | orelse-result-type | nothing or a failure yields the right operand (§9.3); a success unwraps in the examples. Two or-typed operands have no stated result type |
| `orelse` | result | §9.4 | orelse-result-type | nothing or a failure yields the right operand (§9.3); a success unwraps in the examples. Two or-typed operands have no stated result type |
| `orelse` | function | ambiguous | orelse-non-or | the left operand is neither nothing nor a failure |
| `or` | Int | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `or` | Float | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `or` | Bool | §9.3 | short-circuit-polarity | the English word fixes the truth table; §9.3 requires short-circuit and does not say which value skips the right operand |
| `or` | Text | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `or` | Nothing | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `or` | enum-plain | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `or` | enum-payload | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `or` | struct | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `or` | List | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `or` | Map | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `or` | Set | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `or` | maybe | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `or` | result | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `or` | function | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `and` | Int | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `and` | Float | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `and` | Bool | §9.3 | short-circuit-polarity | the English word fixes the truth table; §9.3 requires short-circuit and does not say which value skips the right operand |
| `and` | Text | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `and` | Nothing | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `and` | enum-plain | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `and` | enum-payload | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `and` | struct | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `and` | List | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `and` | Map | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `and` | Set | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `and` | maybe | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `and` | result | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `and` | function | ambiguous | bool-operand | no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool |
| `not` | Int | ambiguous | bool-operand | no sentence says `not` requires Bool. §8.9's truthiness ban is written for `if` |
| `not` | Float | ambiguous | bool-operand | no sentence says `not` requires Bool. §8.9's truthiness ban is written for `if` |
| `not` | Bool | §4.8 | — | boolean negation; the operand type is the English word, and `not` does not short-circuit |
| `not` | Text | ambiguous | bool-operand | no sentence says `not` requires Bool. §8.9's truthiness ban is written for `if` |
| `not` | Nothing | ambiguous | bool-operand | no sentence says `not` requires Bool. §8.9's truthiness ban is written for `if` |
| `not` | enum-plain | ambiguous | bool-operand | no sentence says `not` requires Bool. §8.9's truthiness ban is written for `if` |
| `not` | enum-payload | ambiguous | bool-operand | no sentence says `not` requires Bool. §8.9's truthiness ban is written for `if` |
| `not` | struct | ambiguous | bool-operand | no sentence says `not` requires Bool. §8.9's truthiness ban is written for `if` |
| `not` | List | ambiguous | bool-operand | no sentence says `not` requires Bool. §8.9's truthiness ban is written for `if` |
| `not` | Map | ambiguous | bool-operand | no sentence says `not` requires Bool. §8.9's truthiness ban is written for `if` |
| `not` | Set | ambiguous | bool-operand | no sentence says `not` requires Bool. §8.9's truthiness ban is written for `if` |
| `not` | maybe | ambiguous | bool-operand | no sentence says `not` requires Bool. §8.9's truthiness ban is written for `if` |
| `not` | result | ambiguous | bool-operand | no sentence says `not` requires Bool. §8.9's truthiness ban is written for `if` |
| `not` | function | ambiguous | bool-operand | no sentence says `not` requires Bool. §8.9's truthiness ban is written for `if` |
| `is` | Int | §9.6 | — | structural equality on an Equatable type (§8.4: every type except a function) |
| `is` | Float | §9.6 | — | IEEE equality. `nan is nan` is false, so `nan is not nan` is true. -0.0 is 0.0 |
| `is` | Bool | §9.6 | — | structural equality on an Equatable type (§8.4: every type except a function) |
| `is` | Text | §9.6 | — | structural equality on an Equatable type (§8.4: every type except a function) |
| `is` | Nothing | §9.6 | — | structural equality on an Equatable type (§8.4: every type except a function) |
| `is` | enum-plain | §9.6 | — | structural equality on an Equatable type (§8.4: every type except a function) |
| `is` | enum-payload | §9.6 | — | structural equality on an Equatable type (§8.4: every type except a function) |
| `is` | struct | §9.6 | — | structural equality on an Equatable type (§8.4: every type except a function) |
| `is` | List | §9.6 | — | structural equality on an Equatable type (§8.4: every type except a function) |
| `is` | Map | ambiguous | map-equality | structural (§9.6) versus observational equality under insertion-order iteration (§10.1, §14.3) |
| `is` | Set | ambiguous | set-equality | `items` has no stated order, so §10.1 does not determine `is` |
| `is` | maybe | §9.6 | — | structural equality on an Equatable type (§8.4: every type except a function) |
| `is` | result | §9.6 | — | structural equality on an Equatable type (§8.4: every type except a function) |
| `is` | function | JB2003 | — | §9.6: comparing a function value is JB2003 |
| `isnot` | Int | §9.6 | — | structural equality on an Equatable type (§8.4: every type except a function) |
| `isnot` | Float | §9.6 | — | IEEE equality. `nan is nan` is false, so `nan is not nan` is true. -0.0 is 0.0 |
| `isnot` | Bool | §9.6 | — | structural equality on an Equatable type (§8.4: every type except a function) |
| `isnot` | Text | §9.6 | — | structural equality on an Equatable type (§8.4: every type except a function) |
| `isnot` | Nothing | §9.6 | — | structural equality on an Equatable type (§8.4: every type except a function) |
| `isnot` | enum-plain | §9.6 | — | structural equality on an Equatable type (§8.4: every type except a function) |
| `isnot` | enum-payload | §9.6 | — | structural equality on an Equatable type (§8.4: every type except a function) |
| `isnot` | struct | §9.6 | — | structural equality on an Equatable type (§8.4: every type except a function) |
| `isnot` | List | §9.6 | — | structural equality on an Equatable type (§8.4: every type except a function) |
| `isnot` | Map | ambiguous | map-equality | structural (§9.6) versus observational equality under insertion-order iteration (§10.1, §14.3) |
| `isnot` | Set | ambiguous | set-equality | `items` has no stated order, so §10.1 does not determine `is` |
| `isnot` | maybe | §9.6 | — | structural equality on an Equatable type (§8.4: every type except a function) |
| `isnot` | result | §9.6 | — | structural equality on an Equatable type (§8.4: every type except a function) |
| `isnot` | function | JB2003 | — | §9.6: comparing a function value is JB2003 |
| `lt` | Int | §8.4 | — | Int is Comparable; the order is the signed numeric order of §8.1 |
| `lt` | Float | ambiguous | float-cmp | Float is Comparable (§8.4) but NaN and -0.0 are only discussed for `is` (§9.6) |
| `lt` | Bool | JB2003 | — | not in the §8.4 Comparable list |
| `lt` | Text | §8.4 | — | by scalar order: lexicographic order of Unicode scalar values (§8.1), not locale and not UTF-16 code units |
| `lt` | Nothing | JB2003 | — | not in the §8.4 Comparable list |
| `lt` | enum-plain | ambiguous | enum-order | Comparable by case order (§8.4); the spec does not say which end is smaller |
| `lt` | enum-payload | JB2003 | — | not in the §8.4 Comparable list |
| `lt` | struct | JB2003 | — | not in the §8.4 Comparable list |
| `lt` | List | JB2003 | — | not in the §8.4 Comparable list |
| `lt` | Map | JB2003 | — | not in the §8.4 Comparable list |
| `lt` | Set | JB2003 | — | not in the §8.4 Comparable list |
| `lt` | maybe | JB2003 | — | not in the §8.4 Comparable list |
| `lt` | result | JB2003 | — | not in the §8.4 Comparable list |
| `lt` | function | JB2003 | — | not in the §8.4 Comparable list |
| `le` | Int | §8.4 | — | Int is Comparable; the order is the signed numeric order of §8.1 |
| `le` | Float | ambiguous | float-cmp | Float is Comparable (§8.4) but NaN and -0.0 are only discussed for `is` (§9.6) |
| `le` | Bool | JB2003 | — | not in the §8.4 Comparable list |
| `le` | Text | §8.4 | — | by scalar order: lexicographic order of Unicode scalar values (§8.1), not locale and not UTF-16 code units |
| `le` | Nothing | JB2003 | — | not in the §8.4 Comparable list |
| `le` | enum-plain | ambiguous | enum-order | Comparable by case order (§8.4); the spec does not say which end is smaller |
| `le` | enum-payload | JB2003 | — | not in the §8.4 Comparable list |
| `le` | struct | JB2003 | — | not in the §8.4 Comparable list |
| `le` | List | JB2003 | — | not in the §8.4 Comparable list |
| `le` | Map | JB2003 | — | not in the §8.4 Comparable list |
| `le` | Set | JB2003 | — | not in the §8.4 Comparable list |
| `le` | maybe | JB2003 | — | not in the §8.4 Comparable list |
| `le` | result | JB2003 | — | not in the §8.4 Comparable list |
| `le` | function | JB2003 | — | not in the §8.4 Comparable list |
| `gt` | Int | §8.4 | — | Int is Comparable; the order is the signed numeric order of §8.1 |
| `gt` | Float | ambiguous | float-cmp | Float is Comparable (§8.4) but NaN and -0.0 are only discussed for `is` (§9.6) |
| `gt` | Bool | JB2003 | — | not in the §8.4 Comparable list |
| `gt` | Text | §8.4 | — | by scalar order: lexicographic order of Unicode scalar values (§8.1), not locale and not UTF-16 code units |
| `gt` | Nothing | JB2003 | — | not in the §8.4 Comparable list |
| `gt` | enum-plain | ambiguous | enum-order | Comparable by case order (§8.4); the spec does not say which end is smaller |
| `gt` | enum-payload | JB2003 | — | not in the §8.4 Comparable list |
| `gt` | struct | JB2003 | — | not in the §8.4 Comparable list |
| `gt` | List | JB2003 | — | not in the §8.4 Comparable list |
| `gt` | Map | JB2003 | — | not in the §8.4 Comparable list |
| `gt` | Set | JB2003 | — | not in the §8.4 Comparable list |
| `gt` | maybe | JB2003 | — | not in the §8.4 Comparable list |
| `gt` | result | JB2003 | — | not in the §8.4 Comparable list |
| `gt` | function | JB2003 | — | not in the §8.4 Comparable list |
| `ge` | Int | §8.4 | — | Int is Comparable; the order is the signed numeric order of §8.1 |
| `ge` | Float | ambiguous | float-cmp | Float is Comparable (§8.4) but NaN and -0.0 are only discussed for `is` (§9.6) |
| `ge` | Bool | JB2003 | — | not in the §8.4 Comparable list |
| `ge` | Text | §8.4 | — | by scalar order: lexicographic order of Unicode scalar values (§8.1), not locale and not UTF-16 code units |
| `ge` | Nothing | JB2003 | — | not in the §8.4 Comparable list |
| `ge` | enum-plain | ambiguous | enum-order | Comparable by case order (§8.4); the spec does not say which end is smaller |
| `ge` | enum-payload | JB2003 | — | not in the §8.4 Comparable list |
| `ge` | struct | JB2003 | — | not in the §8.4 Comparable list |
| `ge` | List | JB2003 | — | not in the §8.4 Comparable list |
| `ge` | Map | JB2003 | — | not in the §8.4 Comparable list |
| `ge` | Set | JB2003 | — | not in the §8.4 Comparable list |
| `ge` | maybe | JB2003 | — | not in the §8.4 Comparable list |
| `ge` | result | JB2003 | — | not in the §8.4 Comparable list |
| `ge` | function | JB2003 | — | not in the §8.4 Comparable list |
| `add` | Int | §8.1 | — | 64-bit signed sum; a result that does not fit panics JB5001 |
| `add` | Float | ambiguous | float-arith | representation is ieee-754 binary64 (§8.1); the operation is not stated; §9.8 panics on overflow and division by zero; §15.7 uses the operator on finite values |
| `add` | Bool | JB2003 | — | `+` is stated for Int (§8.1), Text (§8.1) and List (§14.3) |
| `add` | Text | §8.1 | — | `+` concatenates Text |
| `add` | Nothing | JB2003 | — | `+` is stated for Int (§8.1), Text (§8.1) and List (§14.3) |
| `add` | enum-plain | JB2003 | — | `+` is stated for Int (§8.1), Text (§8.1) and List (§14.3) |
| `add` | enum-payload | JB2003 | — | `+` is stated for Int (§8.1), Text (§8.1) and List (§14.3) |
| `add` | struct | JB2003 | — | `+` is stated for Int (§8.1), Text (§8.1) and List (§14.3) |
| `add` | List | §14.3 | — | `+` concatenates List |
| `add` | Map | JB2003 | — | `+` is stated for Int (§8.1), Text (§8.1) and List (§14.3) |
| `add` | Set | JB2003 | — | `+` is stated for Int (§8.1), Text (§8.1) and List (§14.3) |
| `add` | maybe | JB2003 | — | `+` is stated for Int (§8.1), Text (§8.1) and List (§14.3) |
| `add` | result | JB2003 | — | `+` is stated for Int (§8.1), Text (§8.1) and List (§14.3) |
| `add` | function | JB2003 | — | `+` is stated for Int (§8.1), Text (§8.1) and List (§14.3) |
| `sub` | Int | §8.1 | — | 64-bit signed; a result that does not fit panics JB5001 |
| `sub` | Float | ambiguous | float-arith | representation is ieee-754 binary64 (§8.1); the operation is not stated; §9.8 panics on overflow and division by zero; §15.7 uses the operator on finite values |
| `sub` | Bool | JB2003 | — | stated for Int; Float arithmetic is the float-arith gap |
| `sub` | Text | JB2003 | — | stated for Int; Float arithmetic is the float-arith gap |
| `sub` | Nothing | JB2003 | — | stated for Int; Float arithmetic is the float-arith gap |
| `sub` | enum-plain | JB2003 | — | stated for Int; Float arithmetic is the float-arith gap |
| `sub` | enum-payload | JB2003 | — | stated for Int; Float arithmetic is the float-arith gap |
| `sub` | struct | JB2003 | — | stated for Int; Float arithmetic is the float-arith gap |
| `sub` | List | JB2003 | — | stated for Int; Float arithmetic is the float-arith gap |
| `sub` | Map | JB2003 | — | stated for Int; Float arithmetic is the float-arith gap |
| `sub` | Set | JB2003 | — | stated for Int; Float arithmetic is the float-arith gap |
| `sub` | maybe | JB2003 | — | stated for Int; Float arithmetic is the float-arith gap |
| `sub` | result | JB2003 | — | stated for Int; Float arithmetic is the float-arith gap |
| `sub` | function | JB2003 | — | stated for Int; Float arithmetic is the float-arith gap |
| `mul` | Int | §8.1 | — | 64-bit signed; a result that does not fit panics JB5001 |
| `mul` | Float | ambiguous | float-arith | representation is ieee-754 binary64 (§8.1); the operation is not stated; §9.8 panics on overflow and division by zero; §15.7 uses the operator on finite values |
| `mul` | Bool | JB2003 | — | stated for Int; Float arithmetic is the float-arith gap |
| `mul` | Text | JB2003 | — | stated for Int; Float arithmetic is the float-arith gap |
| `mul` | Nothing | JB2003 | — | stated for Int; Float arithmetic is the float-arith gap |
| `mul` | enum-plain | JB2003 | — | stated for Int; Float arithmetic is the float-arith gap |
| `mul` | enum-payload | JB2003 | — | stated for Int; Float arithmetic is the float-arith gap |
| `mul` | struct | JB2003 | — | stated for Int; Float arithmetic is the float-arith gap |
| `mul` | List | JB2003 | — | stated for Int; Float arithmetic is the float-arith gap |
| `mul` | Map | JB2003 | — | stated for Int; Float arithmetic is the float-arith gap |
| `mul` | Set | JB2003 | — | stated for Int; Float arithmetic is the float-arith gap |
| `mul` | maybe | JB2003 | — | stated for Int; Float arithmetic is the float-arith gap |
| `mul` | result | JB2003 | — | stated for Int; Float arithmetic is the float-arith gap |
| `mul` | function | JB2003 | — | stated for Int; Float arithmetic is the float-arith gap |
| `div` | Int | §8.1 | int-div-min | truncates toward zero; division by zero panics JB5003; Int.min / -1 is not named |
| `div` | Float | ambiguous | float-arith | representation is ieee-754 binary64 (§8.1); the operation is not stated; §9.8 panics on overflow and division by zero; §15.7 uses the operator on finite values |
| `div` | Bool | JB2003 | — | `/` is stated for Int |
| `div` | Text | JB2003 | — | `/` is stated for Int |
| `div` | Nothing | JB2003 | — | `/` is stated for Int |
| `div` | enum-plain | JB2003 | — | `/` is stated for Int |
| `div` | enum-payload | JB2003 | — | `/` is stated for Int |
| `div` | struct | JB2003 | — | `/` is stated for Int |
| `div` | List | JB2003 | — | `/` is stated for Int |
| `div` | Map | JB2003 | — | `/` is stated for Int |
| `div` | Set | JB2003 | — | `/` is stated for Int |
| `div` | maybe | JB2003 | — | `/` is stated for Int |
| `div` | result | JB2003 | — | `/` is stated for Int |
| `div` | function | JB2003 | — | `/` is stated for Int |
| `mod` | Int | §8.1 | int-mod-zero, int-mod-min | sign of the dividend, which with toward-zero `/` fixes every nonzero divisor whose quotient fits; `mod` 0 and Int.min mod -1 are not named |
| `mod` | Float | undefined | float-mod | no sentence gives Float a mod; IEEE remainder and fmod disagree on the sign |
| `mod` | Bool | JB2003 | — | `mod` is stated for Int only |
| `mod` | Text | JB2003 | — | `mod` is stated for Int only |
| `mod` | Nothing | JB2003 | — | `mod` is stated for Int only |
| `mod` | enum-plain | JB2003 | — | `mod` is stated for Int only |
| `mod` | enum-payload | JB2003 | — | `mod` is stated for Int only |
| `mod` | struct | JB2003 | — | `mod` is stated for Int only |
| `mod` | List | JB2003 | — | `mod` is stated for Int only |
| `mod` | Map | JB2003 | — | `mod` is stated for Int only |
| `mod` | Set | JB2003 | — | `mod` is stated for Int only |
| `mod` | maybe | JB2003 | — | `mod` is stated for Int only |
| `mod` | result | JB2003 | — | `mod` is stated for Int only |
| `mod` | function | JB2003 | — | `mod` is stated for Int only |
| `neg` | Int | §8.1 | — | unary minus; Int.min does not fit, so JB5001. §4.4 makes a negative literal this operator |
| `neg` | Float | ambiguous | float-arith | representation is ieee-754 binary64 (§8.1); the operation is not stated; §9.8 panics on overflow and division by zero; §15.7 uses the operator on finite values |
| `neg` | Bool | JB2003 | — | unary `-` is stated for Int |
| `neg` | Text | JB2003 | — | unary `-` is stated for Int |
| `neg` | Nothing | JB2003 | — | unary `-` is stated for Int |
| `neg` | enum-plain | JB2003 | — | unary `-` is stated for Int |
| `neg` | enum-payload | JB2003 | — | unary `-` is stated for Int |
| `neg` | struct | JB2003 | — | unary `-` is stated for Int |
| `neg` | List | JB2003 | — | unary `-` is stated for Int |
| `neg` | Map | JB2003 | — | unary `-` is stated for Int |
| `neg` | Set | JB2003 | — | unary `-` is stated for Int |
| `neg` | maybe | JB2003 | — | unary `-` is stated for Int |
| `neg` | result | JB2003 | — | unary `-` is stated for Int |
| `neg` | function | JB2003 | — | unary `-` is stated for Int |
| `try` | Int | ambiguous | try-non-or | the operand is not an or-type. JB2003 and JB2007 are both plausible and neither sentence picks one |
| `try` | Float | ambiguous | try-non-or | the operand is not an or-type. JB2003 and JB2007 are both plausible and neither sentence picks one |
| `try` | Bool | ambiguous | try-non-or | the operand is not an or-type. JB2003 and JB2007 are both plausible and neither sentence picks one |
| `try` | Text | ambiguous | try-non-or | the operand is not an or-type. JB2003 and JB2007 are both plausible and neither sentence picks one |
| `try` | Nothing | ambiguous | try-non-or | the operand is not an or-type. JB2003 and JB2007 are both plausible and neither sentence picks one |
| `try` | enum-plain | ambiguous | try-non-or | the operand is not an or-type. JB2003 and JB2007 are both plausible and neither sentence picks one |
| `try` | enum-payload | ambiguous | try-non-or | the operand is not an or-type. JB2003 and JB2007 are both plausible and neither sentence picks one |
| `try` | struct | ambiguous | try-non-or | the operand is not an or-type. JB2003 and JB2007 are both plausible and neither sentence picks one |
| `try` | List | ambiguous | try-non-or | the operand is not an or-type. JB2003 and JB2007 are both plausible and neither sentence picks one |
| `try` | Map | ambiguous | try-non-or | the operand is not an or-type. JB2003 and JB2007 are both plausible and neither sentence picks one |
| `try` | Set | ambiguous | try-non-or | the operand is not an or-type. JB2003 and JB2007 are both plausible and neither sentence picks one |
| `try` | maybe | §9.4 | — | on nothing, the enclosing function returns nothing; otherwise unwrap. JB2007 if `gives` is not a compatible or-type |
| `try` | result | §9.4 | — | on failure, the enclosing function returns that failure; otherwise unwrap. JB2007 if `gives` is not compatible |
| `try` | function | ambiguous | try-non-or | the operand is not an or-type. JB2003 and JB2007 are both plausible and neither sentence picks one |
