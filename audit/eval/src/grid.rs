//! Operator × operand-type grid. Rows come from the extracted op list.
//! A cell is one outcome: a value rule, a compile code, a panic code,
//! or an explicit undefined / ambiguous mark. Nothing here invents a rule
//! the spec text does not contain.

use crate::extract::Op;

pub const TYPES: &[&str] = &[
    "Int",
    "Float",
    "Bool",
    "Text",
    "Nothing",
    "enum-plain",
    "enum-payload",
    "struct",
    "List",
    "Map",
    "Set",
    "maybe",
    "result",
    "function",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Value,
    Compile,
    /// Defined on some inputs, and the spec does not decide the rest.
    Partial,
    Ambiguous,
    Undefined,
}

#[derive(Clone, Debug)]
pub struct Cell {
    pub op: String,
    pub ty: String,
    pub kind: Kind,
    pub outcome: String,
    pub detail: String,
    pub gaps: Vec<&'static str>,
}

impl Cell {
    pub fn open(&self) -> bool {
        matches!(self.kind, Kind::Partial | Kind::Ambiguous | Kind::Undefined)
    }
}

#[derive(Clone, Debug)]
pub struct Gap {
    pub id: &'static str,
    pub title: &'static str,
    pub text: &'static str,
}

#[derive(Clone, Debug)]
pub struct Grid {
    pub cells: Vec<Cell>,
    pub mixed_jb2003: u32,
    pub mixed_defined: u32,
    pub mixed_open: u32,
    pub mixed_pairs: u32,
}

pub fn gap_catalog() -> Vec<Gap> {
    vec![
        Gap {
            id: "float-arith",
            title: "Float + - * / and unary - are not given operations",
            text: "§8.1 says Float is ieee-754 binary64 and that Int does not convert to it. It does not say that `+` `-` `*` `/` or unary `-` are the IEEE-754 operations. §15.7 and §15.8 use `+`, `-` and `/` on ordinary finite floats, which shows the operators apply, not what overflow or division by zero do. §9.8 lists overflow (JB5001) and division by zero (JB5003) with no type restriction. IEEE-754 default handling yields ±infinity for both. Those two readings disagree, so the cells are not total.",
        },
        Gap {
            id: "float-mod",
            title: "Float mod is not specified",
            text: "§8.1 attaches `mod` to the Int row only. IEEE-754 has remainder (sign follows the divisor) and the C `fmod` family (sign follows the dividend). The spec names neither, and it never says `mod` accepts Float.",
        },
        Gap {
            id: "float-cmp",
            title: "Ordered Float comparisons do not say what NaN and -0.0 do",
            text: "§8.4 lists Float as Comparable and does not define the order. §9.6 attaches IEEE rules to `is` and `is not` only (`nan is nan` is false). It does not say whether `<` is the IEEE unordered compare (NaN yields false, and -0.0 < 0.0 is false), totalOrder, or a panic. `is` itself is decided.",
        },
        Gap {
            id: "int-div-min",
            title: "Int.min / -1 is not named",
            text: "The quotient is 2^63, which is not a 64-bit signed value. §8.1 says overflow panics (JB5001), then says `/` truncates toward zero and division by zero panics (JB5003). It never says an unrepresentable quotient is overflow. Reading A: JB5001. Reading B: only JB5003 is a division panic, and this input is unspecified.",
        },
        Gap {
            id: "int-mod-zero",
            title: "mod by zero is not named",
            text: "§8.1 and §9.8 call JB5003 division by zero. `mod` is not division. The sign-of-dividend rule does not say what a zero divisor does. Reading A: JB5003, same as `/`. Reading B: unspecified.",
        },
        Gap {
            id: "int-mod-min",
            title: "Int.min mod -1 is not named",
            text: "The remainder of a truncating division is 0, which fits in Int, and 0 has no sign to get wrong. The quotient does not fit. §8.1's overflow sentence might be read as panicking anyway. Reading A: the value 0. Reading B: JB5001.",
        },
        Gap {
            id: "enum-order",
            title: "Case order has no direction",
            text: "§8.4 says payload-less enums are Comparable by case order. It does not say whether the first declared case is the least or the greatest. Payload enums are not in the Comparable list, so `<` on those is JB2003.",
        },
        Gap {
            id: "short-circuit-polarity",
            title: "and/or short-circuit, but not on which value",
            text: "§9.3 says `and` and `or` short-circuit and does not say which left-hand value skips the right-hand operand. The English words decide the result values (so De Morgan is about those values). They do not, by themselves, write down the skip condition. The usual reading is: `and` skips on false, `or` skips on true.",
        },
        Gap {
            id: "bool-operand",
            title: "and, or and not are never given an operand type",
            text: "No sentence says these operators require Bool. §8.9 rejects truthiness for `if` (`if count` is JB2003) and does not mention `and`, `or` or `not`. An or-type failure is not a Bool. Reading A: JB2003, the nearest type-mismatch code. Reading B: the diagnostic is unspecified. Either way it is not a boolean operation and a failure is not false.",
        },
        Gap {
            id: "orelse-result-type",
            title: "or else on two or-types has no result type",
            text: "§9.4: if the left is nothing or a failure, the result is the right operand; the examples unwrap a success when the right side has the success type (`or else 0`). When both operands are `T or nothing` or `T or E`, the success branch yields T and the empty branch yields an or-type. The spec does not say which type the expression has, or whether the success is rewrapped.",
        },
        Gap {
            id: "orelse-non-or",
            title: "or else on a plain value is not specified",
            text: "§9.3 and §9.4 talk about nothing and failure. A plain Int is neither, so the right side would never run. The spec does not say whether that is JB2003 or whether the operator is then the identity.",
        },
        Gap {
            id: "try-non-or",
            title: "try on a non-or value has two plausible codes",
            text: "§9.4 defines `try` on failure, success and maybe, and JB2007 when the enclosing `gives` is not a compatible or-type. It does not say which code applies when the operand itself is not an or-type. Reading A: JB2003. Reading B: JB2007.",
        },
        Gap {
            id: "map-equality",
            title: "Map equality may or may not see insertion order",
            text: "§9.6 says `is` is structural. §14.3 says map entries iterate in insertion order. §10.1 says is-equal values cannot be told apart. If iteration order is observable, two maps with the same entries in different orders are not `is`. If structural means the entry set, they are. Both readings are in the text.",
        },
        Gap {
            id: "set-equality",
            title: "Set equality has no item order to be structural about",
            text: "§14.3 gives `Set` an `items` list and does not say the order. §10.1 then cannot be implemented: if `items` may return two orders, programs can tell the sets apart, so `is` would be false for the same elements. If `items` must be sorted, the spec never says so.",
        },
        Gap {
            id: "eq-different-types",
            title: "is across two different types has no signature",
            text: "§8.9 forbids implicit conversions. §9.6 says `is` is structural on Equatable types and does not say the operands must share a type. `1 is 1.0` can be read as JB2003 or as false. `x is nothing` on a `T or nothing` is the one case §8.11 actually defines.",
        },
    ]
}

pub fn build_grid(ops: &[Op]) -> Grid {
    let mut cells = Vec::new();
    for op in ops {
        for ty in TYPES {
            cells.push(classify(&op.spec_name, ty));
        }
    }
    let mut mixed_jb2003 = 0;
    let mut mixed_defined = 0;
    let mut mixed_open = 0;
    let mut mixed_pairs = 0;
    for op in ops {
        if op.arity != 2 {
            continue;
        }
        for left in TYPES {
            for right in TYPES {
                if left == right {
                    continue;
                }
                mixed_pairs += 1;
                let cell = classify_mixed(&op.spec_name, left, right);
                if cell.open() {
                    mixed_open += 1;
                } else if cell.kind == Kind::Compile {
                    mixed_jb2003 += 1;
                } else {
                    mixed_defined += 1;
                }
            }
        }
    }
    Grid {
        cells,
        mixed_jb2003,
        mixed_defined,
        mixed_open,
        mixed_pairs,
    }
}

pub fn classify(op: &str, ty: &str) -> Cell {
    match op {
        "add" => add(ty),
        "sub" | "mul" => arith(op, ty, false),
        "div" => div(ty),
        "mod" => modulo(ty),
        "neg" => neg(ty),
        "lt" | "le" | "gt" | "ge" => ordered(op, ty),
        "is" | "isnot" => equal(op, ty),
        "and" | "or" => logic(op, ty),
        "not" => not(ty),
        "orelse" => orelse(ty),
        "try" => try_op(ty),
        "fail" => fail(ty),
        _ => panic!("op {op} is not in the §6 list"),
    }
}

pub fn classify_mixed(op: &str, left: &str, right: &str) -> Cell {
    if left == right {
        return classify(op, left);
    }
    let both = format!("{left} × {right}");
    match op {
        "is" | "isnot"
            if (left == "maybe" && right == "Nothing") || (left == "Nothing" && right == "maybe") =>
        {
            cell(op, &both, Kind::Value, "§8.11", "`x is nothing` on a maybe is the narrowing test", &[])
        }
        "is" | "isnot" => cell(
            op,
            &both,
            Kind::Ambiguous,
            "ambiguous",
            "§8.9 no implicit conversion versus §9.6 structural `is` with no same-type rule",
            &["eq-different-types"],
        ),
        "orelse" if left == "maybe" || left == "result" => cell(
            op,
            &both,
            Kind::Partial,
            "§9.4",
            "empty or failure yields the right operand; the result type is the example's, not a stated rule, when the right side is a different type",
            &["orelse-result-type"],
        ),
        "orelse" => cell(
            op,
            &both,
            Kind::Ambiguous,
            "ambiguous",
            "left operand is not an or-type",
            &["orelse-non-or"],
        ),
        "and" | "or" => cell(
            op,
            &both,
            Kind::Ambiguous,
            "ambiguous",
            "operand type of and/or is not stated",
            &["bool-operand"],
        ),
        _ => cell(
            op,
            &both,
            Kind::Compile,
            "JB2003",
            "§8.9 no implicit conversion; the operator is not defined on this pair",
            &[],
        ),
    }
}

fn add(ty: &str) -> Cell {
    match ty {
        "Int" => cell(
            "add",
            ty,
            Kind::Value,
            "§8.1",
            "64-bit signed sum; a result that does not fit panics JB5001",
            &[],
        ),
        "Float" => open_float("add"),
        "Text" => cell("add", ty, Kind::Value, "§8.1", "`+` concatenates Text", &[]),
        "List" => cell("add", ty, Kind::Value, "§14.3", "`+` concatenates List", &[]),
        _ => rejected("add", ty, "`+` is stated for Int (§8.1), Text (§8.1) and List (§14.3)"),
    }
}

fn arith(op: &str, ty: &str, _text: bool) -> Cell {
    match ty {
        "Int" => cell(
            op,
            ty,
            Kind::Value,
            "§8.1",
            "64-bit signed; a result that does not fit panics JB5001",
            &[],
        ),
        "Float" => open_float(op),
        _ => rejected(op, ty, "stated for Int; Float arithmetic is the float-arith gap"),
    }
}

fn div(ty: &str) -> Cell {
    match ty {
        "Int" => cell(
            "div",
            ty,
            Kind::Partial,
            "§8.1",
            "truncates toward zero; division by zero panics JB5003; Int.min / -1 is not named",
            &["int-div-min"],
        ),
        "Float" => open_float("div"),
        _ => rejected("div", ty, "`/` is stated for Int"),
    }
}

fn modulo(ty: &str) -> Cell {
    match ty {
        "Int" => cell(
            "mod",
            ty,
            Kind::Partial,
            "§8.1",
            "sign of the dividend, which with toward-zero `/` fixes every nonzero divisor whose quotient fits; `mod` 0 and Int.min mod -1 are not named",
            &["int-mod-zero", "int-mod-min"],
        ),
        "Float" => cell(
            "mod",
            ty,
            Kind::Undefined,
            "undefined",
            "no sentence gives Float a mod; IEEE remainder and fmod disagree on the sign",
            &["float-mod"],
        ),
        _ => rejected("mod", ty, "`mod` is stated for Int only"),
    }
}

fn neg(ty: &str) -> Cell {
    match ty {
        "Int" => cell(
            "neg",
            ty,
            Kind::Value,
            "§8.1",
            "unary minus; Int.min does not fit, so JB5001. §4.4 makes a negative literal this operator",
            &[],
        ),
        "Float" => open_float("neg"),
        _ => rejected("neg", ty, "unary `-` is stated for Int"),
    }
}

fn ordered(op: &str, ty: &str) -> Cell {
    match ty {
        "Int" => cell(op, ty, Kind::Value, "§8.4", "Int is Comparable; the order is the signed numeric order of §8.1", &[]),
        "Text" => cell(
            op,
            ty,
            Kind::Value,
            "§8.4",
            "by scalar order: lexicographic order of Unicode scalar values (§8.1), not locale and not UTF-16 code units",
            &[],
        ),
        "Float" => cell(
            op,
            ty,
            Kind::Ambiguous,
            "ambiguous",
            "Float is Comparable (§8.4) but NaN and -0.0 are only discussed for `is` (§9.6)",
            &["float-cmp"],
        ),
        "enum-plain" => cell(
            op,
            ty,
            Kind::Ambiguous,
            "ambiguous",
            "Comparable by case order (§8.4); the spec does not say which end is smaller",
            &["enum-order"],
        ),
        _ => rejected(op, ty, "not in the §8.4 Comparable list"),
    }
}

fn equal(op: &str, ty: &str) -> Cell {
    match ty {
        "function" => cell(
            op,
            ty,
            Kind::Compile,
            "JB2003",
            "§9.6: comparing a function value is JB2003",
            &[],
        ),
        "Float" => cell(
            op,
            ty,
            Kind::Value,
            "§9.6",
            "IEEE equality. `nan is nan` is false, so `nan is not nan` is true. -0.0 is 0.0",
            &[],
        ),
        "Map" => cell(
            op,
            ty,
            Kind::Ambiguous,
            "ambiguous",
            "structural (§9.6) versus observational equality under insertion-order iteration (§10.1, §14.3)",
            &["map-equality"],
        ),
        "Set" => cell(
            op,
            ty,
            Kind::Ambiguous,
            "ambiguous",
            "`items` has no stated order, so §10.1 does not determine `is`",
            &["set-equality"],
        ),
        _ => cell(
            op,
            ty,
            Kind::Value,
            "§9.6",
            "structural equality on an Equatable type (§8.4: every type except a function)",
            &[],
        ),
    }
}

fn logic(op: &str, ty: &str) -> Cell {
    if ty == "Bool" {
        cell(
            op,
            ty,
            Kind::Partial,
            "§9.3",
            "the English word fixes the truth table; §9.3 requires short-circuit and does not say which value skips the right operand",
            &["short-circuit-polarity"],
        )
    } else {
        cell(
            op,
            ty,
            Kind::Ambiguous,
            "ambiguous",
            "no operand type is stated. §8.9 rejects truthiness for `if` only. An or-type failure is not a Bool",
            &["bool-operand"],
        )
    }
}

fn not(ty: &str) -> Cell {
    if ty == "Bool" {
        cell("not", ty, Kind::Value, "§4.8", "boolean negation; the operand type is the English word, and `not` does not short-circuit", &[])
    } else {
        cell(
            "not",
            ty,
            Kind::Ambiguous,
            "ambiguous",
            "no sentence says `not` requires Bool. §8.9's truthiness ban is written for `if`",
            &["bool-operand"],
        )
    }
}

fn orelse(ty: &str) -> Cell {
    match ty {
        "maybe" | "result" => cell(
            "orelse",
            ty,
            Kind::Partial,
            "§9.4",
            "nothing or a failure yields the right operand (§9.3); a success unwraps in the examples. Two or-typed operands have no stated result type",
            &["orelse-result-type"],
        ),
        _ => cell(
            "orelse",
            ty,
            Kind::Ambiguous,
            "ambiguous",
            "the left operand is neither nothing nor a failure",
            &["orelse-non-or"],
        ),
    }
}

fn try_op(ty: &str) -> Cell {
    match ty {
        "maybe" => cell(
            "try",
            ty,
            Kind::Value,
            "§9.4",
            "on nothing, the enclosing function returns nothing; otherwise unwrap. JB2007 if `gives` is not a compatible or-type",
            &[],
        ),
        "result" => cell(
            "try",
            ty,
            Kind::Value,
            "§9.4",
            "on failure, the enclosing function returns that failure; otherwise unwrap. JB2007 if `gives` is not compatible",
            &[],
        ),
        _ => cell(
            "try",
            ty,
            Kind::Ambiguous,
            "ambiguous",
            "the operand is not an or-type. JB2003 and JB2007 are both plausible and neither sentence picks one",
            &["try-non-or"],
        ),
    }
}

fn fail(ty: &str) -> Cell {
    cell(
        "fail",
        ty,
        Kind::Value,
        "§9.4",
        "returns that failure from the enclosing function. The type of `fail` is Never (§8.1). Any type may be a failure type (§8.6)",
        &[],
    )
}

fn open_float(op: &str) -> Cell {
    cell(
        op,
        "Float",
        Kind::Ambiguous,
        "ambiguous",
        "representation is ieee-754 binary64 (§8.1); the operation is not stated; §9.8 panics on overflow and division by zero; §15.7 uses the operator on finite values",
        &["float-arith"],
    )
}

fn rejected(op: &str, ty: &str, why: &str) -> Cell {
    cell(op, ty, Kind::Compile, "JB2003", why, &[])
}

fn cell(op: &str, ty: &str, kind: Kind, outcome: &str, detail: &str, gaps: &[&'static str]) -> Cell {
    Cell {
        op: op.to_string(),
        ty: ty.to_string(),
        kind,
        outcome: outcome.to_string(),
        detail: detail.to_string(),
        gaps: gaps.to_vec(),
    }
}

pub fn grid_markdown(grid: &Grid) -> String {
    let mut out = String::new();
    out.push_str("Outcome is exactly one of: a section (value rule), `JB####` (compile or panic), `ambiguous`, or `undefined`. Partial cells cite the rule that covers the other inputs and name the hole.\n\n");
    out.push_str("| op | type | outcome | gaps | what the spec says |\n|---|---|---|---|---|\n");
    for c in &grid.cells {
        let gaps = if c.gaps.is_empty() { "—".to_string() } else { c.gaps.join(", ") };
        out.push_str(&format!(
            "| `{}` | {} | {} | {} | {} |\n",
            c.op,
            c.ty,
            c.outcome,
            gaps,
            c.detail.replace('|', "/")
        ));
    }
    out
}

pub fn count_kinds(cells: &[Cell]) -> [usize; 5] {
    let mut n = [0; 5];
    for c in cells {
        let i = match c.kind {
            Kind::Value => 0,
            Kind::Compile => 1,
            Kind::Partial => 2,
            Kind::Ambiguous => 3,
            Kind::Undefined => 4,
        };
        n[i] += 1;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extract::{extract, repo_file};

    fn grid() -> Grid {
        let spec = repo_file("SPEC.md");
        let ebnf = repo_file("grammar/syntax.ebnf");
        let ex = extract(&spec, &ebnf);
        assert!(ex.mismatches.is_empty());
        build_grid(&ex.ops)
    }

    #[test]
    fn every_cell_cites_one_outcome_and_a_known_gap() {
        let g = grid();
        assert_eq!(g.cells.len(), 18 * TYPES.len());
        let ids: Vec<&str> = gap_catalog().into_iter().map(|g| g.id).collect();
        for c in &g.cells {
            assert!(!c.outcome.is_empty(), "{} {}", c.op, c.ty);
            assert!(c.outcome.starts_with('§') || c.outcome.starts_with("JB") || c.outcome == "ambiguous" || c.outcome == "undefined");
            for gap in &c.gaps {
                assert!(ids.contains(gap), "unknown gap {gap}");
            }
            if c.open() {
                assert!(!c.gaps.is_empty(), "{} {} is open with no gap id", c.op, c.ty);
            }
        }
    }

    #[test]
    fn closed_cells_are_the_ones_the_spec_actually_writes() {
        let g = grid();
        let at = |op, ty| g.cells.iter().find(|c| c.op == op && c.ty == ty).unwrap();
        assert_eq!(at("add", "Int").kind, Kind::Value);
        assert_eq!(at("add", "Text").outcome, "§8.1");
        assert_eq!(at("add", "List").outcome, "§14.3");
        assert_eq!(at("add", "Map").outcome, "JB2003");
        assert_eq!(at("is", "function").outcome, "JB2003");
        assert_eq!(at("is", "Float").outcome, "§9.6");
        assert_eq!(at("lt", "struct").outcome, "JB2003");
        assert_eq!(at("lt", "enum-payload").outcome, "JB2003");
        assert_eq!(at("fail", "function").kind, Kind::Value);
        assert_eq!(at("try", "maybe").kind, Kind::Value);
        assert!(at("div", "Int").gaps.contains(&"int-div-min"));
        assert!(at("mod", "Int").gaps.contains(&"int-mod-zero"));
        assert!(at("and", "result").gaps.contains(&"bool-operand"));
        assert_eq!(at("div", "Float").kind, Kind::Ambiguous);
        assert_eq!(at("mod", "Float").kind, Kind::Undefined);
    }
}
