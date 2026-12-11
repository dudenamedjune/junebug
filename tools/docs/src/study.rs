//! Oracle for the docs-only cold-reader study.
//! The report is written after a reader who sees only `docs/`.

use jb_check::total::{eval_program, show};

pub struct Item {
    pub id: u8,
    pub source: &'static str,
}

pub fn items() -> &'static [Item] {
    &ITEMS
}

pub fn answer(source: &str) -> Result<String, String> {
    match eval_program(source).map_err(|e| e)? {
        Ok(v) => Ok(show(&v)),
        Err(code) => Ok(format!("panic {code}")),
    }
}

const ITEMS: &[Item] = &[
    Item {
        id: 1,
        source: "to probe()\n  2 + 40\n",
    },
    Item {
        id: 2,
        source: "to probe()\n  -5 mod 2\n",
    },
    Item {
        id: 3,
        source: "to probe()\n  not true\n",
    },
    Item {
        id: 4,
        source: "to probe()\n  true or false\n",
    },
    Item {
        id: 5,
        source: "to probe()\n  1 is not 1\n",
    },
    Item {
        id: 6,
        source: "to probe()\n  2.0 / 0.0\n",
    },
    Item {
        id: 7,
        source: "to probe()\n  -0.0 <= 0.0\n",
    },
    Item {
        id: 8,
        source: "to probe()\n  false and true\n",
    },
    Item {
        id: 9,
        source: "type Ink is one of\n  red\n  green\n  blue\n\nto probe()\n  Ink.blue < Ink.red\n",
    },
    Item {
        id: 10,
        source: "to probe()\n  9 - 4\n",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oracle_matches_the_operator_checker() {
        let want = [
            "42", "-1", "false", "true", "false", "inf", "true", "false", "false", "5",
        ];
        assert_eq!(items().len(), want.len());
        for (item, expect) in items().iter().zip(want) {
            let got = answer(item.source).unwrap_or_else(|e| panic!("{}: {e}", item.id));
            assert_eq!(got, expect, "item {}", item.id);
        }
    }
}
