//! One runnable task for every word, node kind, and JB code.
//! The sources are small. The outputs are produced by the runner, not stored here.

use crate::engine::{Task, Via};

pub const BIND: &str = "to main\n  let total be 2 + 3\n  print(\"{total}\")\n";
pub const CHOOSE: &str =
    "to main\n  let n be 1\n  if n > 0\n    print(\"yes\")\n  else\n    print(\"no\")\n";
pub const EACH: &str = "to main\n  for each word in [\"one\", \"two\"]\n    print(word)\n";
pub const NEXT: &str = "to main\n  let count be 0\n  let next be count + 1\n  print(\"{count}\")\n  print(\"{next}\")\n";
pub const HELLO: &str = "to main\n  print(\"hello, world\")\n";

fn src(s: &str) -> String {
    s.to_string()
}

pub fn task_word(word: &str) -> Option<Task> {
    Some(match word {
        "and" => Task::Eval("true and false".into()),
        "as" => Task::Fmt(src("use geometry as geo\n")),
        "be" => Task::Run(BIND.into()),
        "else" => Task::Run(CHOOSE.into()),
        "export" => Task::Fmt(src("export let total be 1\n")),
        "fail" => Task::Fmt(src("to main gives Int or Text\n  fail \"no\"\n")),
        "false" => Task::Eval("false".into()),
        "gives" => Task::Fmt(src("to double(n: Int) gives Int\n  n\n")),
        "has" => Task::Fmt(src("type Point has\n  x: Int\n")),
        "if" => Task::Run(CHOOSE.into()),
        "in" => Task::Run(EACH.into()),
        "is" => Task::Eval("1 is 1".into()),
        "let" => Task::Run(BIND.into()),
        "match" => Task::Fmt(src("to main\n  match 1\n    1 => 1\n    _ => 0\n")),
        "mod" => Task::Eval("5 mod -2".into()),
        "not" => Task::Eval("not false".into()),
        "nothing" => Task::Fmt(src("to main\n  nothing\n")),
        "of" => Task::Fmt(src("to id(xs: List of Int) gives Int\n  1\n")),
        "or" => Task::Eval("false or true".into()),
        "protocol" => Task::Fmt(src("protocol Shape\n  area: Float\n")),
        "self" => Task::Fmt(src(
            "type Box has\n  n: Int\n  to read gives Int\n    self.n\n",
        )),
        "test" => Task::Fmt(src("test \"adds one\"\n  1\n")),
        "then" => Task::Fmt(src("to main gives Int\n  if true then 1 else 0\n")),
        "to" => Task::Fmt(src("to main\n  1\n")),
        "true" => Task::Eval("true".into()),
        "try" => Task::Diag {
            src: src("to f(n: Int) gives Int\n  try n\n"),
            code: "JB2018".into(),
            via: Via::Types,
        },
        "type" => Task::Fmt(src("type Point has\n  x: Int\n")),
        "use" => Task::Fmt(src("use geometry\n")),
        "where" => Task::Fmt(src(
            "to biggest(xs: List of T) gives T where T: Equatable\n  xs\n",
        )),
        "with" => Task::Fmt(src("to main\n  point with (x: 1)\n")),
        "guard" => Task::Fmt(src("to main gives Int\n  guard true else 0\n  1\n")),
        "is one of" => Task::Fmt(src("type Color is one of\n  red\n  green\n")),
        "is not" => Task::Eval("1 is not 2".into()),
        "for each" => Task::Run(EACH.into()),
        "or else" => Task::Diag {
            src: src("to f(n: Int) gives Int\n  n or else 0\n"),
            code: "JB2019".into(),
            via: Via::Types,
        },
        _ => return None,
    })
}

pub fn task_node(kind: &str) -> Option<Task> {
    if let Some(task) = task_word(kind) {
        return Some(task);
    }
    Some(match kind {
        "module" | "do" | "fn" => Task::Fmt(src("to main\n  1\n")),
        "comment" => Task::Fmt(src("-- hello\nto main\n  1\n")),
        "blank" => Task::Fmt(src("to main\n  1\n\nto other\n  2\n")),
        "struct" | "field" => Task::Fmt(src("type Point has\n  x: Int\n")),
        "enum" | "case" => Task::Fmt(src("type Color is one of\n  red\n  green\n")),
        "bool" => Task::Eval("true".into()),
        "int" => Task::Eval("41".into()),
        "float" => Task::Eval("1.0 / 2.0".into()),
        "text" => Task::Run(HELLO.into()),
        "name" => Task::Run(BIND.into()),
        "tref" => Task::Fmt(src("to main\n  Color\n")),
        "list" => Task::Run(EACH.into()),
        "bin" => Task::Eval("2 + 3".into()),
        "neg" => Task::Eval("-5".into()),
        "member" => Task::Fmt(src("to main\n  point.x\n")),
        "call" => Task::Run(HELLO.into()),
        "index" => Task::Fmt(src("to main\n  items[0]\n")),
        "lambda" => Task::Fmt(src("to main\n  items.map(n => n)\n")),
        "for" => Task::Run(EACH.into()),
        "arm" | "pwild" | "plit" => Task::Fmt(src("to main\n  match 1\n    1 => 1\n    _ => 0\n")),
        "pcase" => Task::Fmt(src(
            "type Color is one of\n  red\n  green\n\nto main\n  match Color.red\n    red => 1\n    green => 2\n",
        )),
        "pnothing" => Task::Fmt(src("to main\n  match nothing\n    nothing => 1\n    _ => 0\n")),
        "tname" => Task::Fmt(src("to f(x: Int) gives Int\n  1\n")),
        "tmaybe" => Task::Fmt(src("to f(x: Int or nothing) gives Int\n  1\n")),
        "tresult" => Task::Fmt(src("to f(x: Int or Text) gives Int\n  1\n")),
        "tfn" => Task::Fmt(src("to f(g: (Int) gives Int) gives Int\n  1\n")),
        _ => return None,
    })
}

pub fn task_error(code: &str) -> Option<Task> {
    let plain = "to main\n  1\n";
    Some(match code {
        "JB0001" => Task::Diag {
            src: src("to main\n  print(\"bad \\q escape\")\n"),
            code: code.into(),
            via: Via::Parse,
        },
        "JB0002" => Task::Diag {
            src: src("to f(a: Int) gives Bool\n  a == 1\n"),
            code: code.into(),
            via: Via::Parse,
        },
        "JB0003" => Task::Observed {
            src: src("to main\n  let let be 1\n"),
            spec_code: "JB0003".into(),
        },
        "JB0004" => Task::Diag {
            src: src("to main\n  print(9223372036854775808)\n"),
            code: code.into(),
            via: Via::Parse,
        },
        "JB1001" => Task::Diag {
            src: src("to f(n: Int) gives Int\n  n is 1 is 2\n"),
            code: code.into(),
            via: Via::Parse,
        },
        "JB1002" => Task::Diag {
            src: src("to main\n  let n be 1\n  n be 2\n"),
            code: code.into(),
            via: Via::Parse,
        },
        "JB1003" => Task::Diag {
            src: src("to main\n  var n be 1\n"),
            code: code.into(),
            via: Via::Parse,
        },
        "JB1004" => Task::Diag {
            src: src("to f(n: Int) gives Int\n  return n\n"),
            code: code.into(),
            via: Via::Parse,
        },
        "JB1005" => Task::Diag {
            src: src("class Point\n  x: Int\n"),
            code: code.into(),
            via: Via::Parse,
        },
        "JB2001" => Task::Absent {
            src: src("type Color is one of\n  red\n  green\n\nto main\n  match Color.red\n    red => 1\n"),
            code: code.into(),
        },
        "JB2002" => Task::Absent {
            src: src("to main\n  match 1\n    1 => 1\n    1 => 2\n    _ => 0\n"),
            code: code.into(),
        },
        "JB2003" => Task::Diag {
            src: src("to f() gives Bool\n  1 is 1.0\n"),
            code: code.into(),
            via: Via::Types,
        },
        "JB2004" => Task::Absent {
            src: src("to main\n  let xs be []\n  xs\n"),
            code: code.into(),
        },
        "JB2005" => Task::Diag {
            src: src("to main\n  missing\n"),
            code: code.into(),
            via: Via::Types,
        },
        "JB2006" => Task::Absent {
            src: src("to f() gives Int or Text\n  fail \"x\"\n"),
            code: code.into(),
        },
        "JB2007" => Task::Diag {
            src: src("type E is one of\n  boom\n\nto f(r: Int or E) gives Int or nothing\n  try r\n"),
            code: code.into(),
            via: Via::Types,
        },
        "JB2008" => Task::Absent {
            src: src("type Point has\n  x: Int\n  y: Int\n\nto main\n  Point(1, 2)\n"),
            code: code.into(),
        },
        "JB2009" => Task::Absent {
            src: src("to main\n  point with (nope: 1)\n"),
            code: code.into(),
        },
        "JB2010" => Task::Absent {
            src: src("protocol Shape\n  area: Float\n\ntype Dot: Shape has\n  name: Text\n"),
            code: code.into(),
        },
        "JB2011" => Task::Diag {
            src: src("to main\n  let lines be [1, 2].map(number => print(\"{number}\"))\n"),
            code: code.into(),
            via: Via::Core,
        },
        "JB2012" => Task::Diag {
            src: src("to main\n  let count be 1\n  let count be 2\n"),
            code: code.into(),
            via: Via::Shadow,
        },
        "JB2013" => Task::Absent {
            src: src("to f(x: Int or Int) gives Int\n  1\n"),
            code: code.into(),
        },
        "JB2014" => Task::Absent {
            src: src("to f() gives Int\n  let n be 1\n"),
            code: code.into(),
        },
        "JB2015" => Task::Absent {
            src: src("let a be b\nlet b be a\n"),
            code: code.into(),
        },
        "JB2016" => Task::Diag {
            src: src("to f(n: Int) gives Bool\n  n and true\n"),
            code: code.into(),
            via: Via::Types,
        },
        "JB2017" => Task::Diag {
            src: src("to f(m: Map of Float and Text) gives Int\n  1\n"),
            code: code.into(),
            via: Via::Types,
        },
        "JB2018" => Task::Diag {
            src: src("to f(n: Int) gives Int\n  try n\n"),
            code: code.into(),
            via: Via::Types,
        },
        "JB2019" => Task::Diag {
            src: src("to f(n: Int) gives Int\n  n or else 0\n"),
            code: code.into(),
            via: Via::Types,
        },
        "JB2020" => Task::Diag {
            src: src("to f(m: Int or nothing) gives Int\n  m or else \"no\"\n"),
            code: code.into(),
            via: Via::Types,
        },
        "JB2021" => Task::Diag {
            src: src("Say the release key.\n"),
            code: code.into(),
            via: Via::Parse,
        },
        "JB3001" => Task::Diag {
            src: src(
                "to classify(size: Int) gives Text\n  if size > 0\n    if size > 100\n      \"big\"\n    else\n      \"small\"\n  else\n    \"not positive\"\n",
            ),
            code: code.into(),
            via: Via::Profile,
        },
        "JB3002" => Task::Diag {
            src: src(
                "to half(count: Int) gives Int or Text\n  if count mod 2 is 0\n    count / 2\n  else\n    fail \"odd\"\n",
            ),
            code: code.into(),
            via: Via::Profile,
        },
        "JB3101" | "JB3102" => Task::Absent {
            src: src(plain),
            code: code.into(),
        },
        "JB3103" => Task::Query("let:made-up-fact".into()),
        "JB4001" | "JB4002" | "JB4005" | "JB4006" => Task::Absent {
            src: src(plain),
            code: code.into(),
        },
        "JB4101" => Task::Diag {
            src: src("Say \"sk-live-4eC39HqLyjWDarjtT1zdp7dc\".\n"),
            code: code.into(),
            via: Via::Parse,
        },
        "JB4003" => Task::Absent {
            src: src("use missing\n"),
            code: code.into(),
        },
        "JB4004" => Task::Absent {
            src: src("use geometry\n"),
            code: code.into(),
        },
        "JB5000" => Task::Absent {
            src: src("to main\n  panic(\"stop\")\n"),
            code: code.into(),
        },
        "JB5001" => Task::Eval("9223372036854775807 + 1".into()),
        "JB5002" => Task::Absent {
            src: src("to main\n  items[0]\n"),
            code: code.into(),
        },
        "JB5003" => Task::Eval("1 / 0".into()),
        _ => return None,
    })
}

pub fn extra_bin_tasks() -> Vec<(&'static str, Task)> {
    vec![
        ("add", Task::Eval("2 + 3".into())),
        ("sub", Task::Eval("8 - 3".into())),
        ("mul", Task::Eval("4 * 3".into())),
        ("div", Task::Eval("5 / 2".into())),
        ("mod", Task::Eval("5 mod -2".into())),
        ("and", Task::Eval("true and false".into())),
        ("or", Task::Eval("false or true".into())),
        ("is", Task::Eval("1 is 1".into())),
        ("is not", Task::Eval("1 is not 2".into())),
        ("lt", Task::Eval("1 < 2".into())),
        ("float div", Task::Eval("1.0 / 0.0".into())),
        ("neg zero", Task::Eval("-0.0 < 0.0".into())),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ebnf::load as load_ebnf;
    use crate::engine::prepare;
    use crate::spec::load as load_spec;
    use std::fs;

    #[test]
    fn every_catalog_task_runs() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let syntax = fs::read_to_string(root.join("grammar/syntax.ebnf")).unwrap();
        let lexical = fs::read_to_string(root.join("grammar/lexical.ebnf")).unwrap();
        let grammar = load_ebnf(&syntax, &lexical).unwrap();
        let spec = load_spec(&fs::read_to_string(root.join("SPEC.md")).unwrap()).unwrap();
        for word in grammar.words() {
            let task = task_word(&word).unwrap_or_else(|| panic!("no task for {word}"));
            prepare(&task, &root).unwrap_or_else(|e| panic!("{word}: {e}"));
        }
        for node in &spec.nodes {
            let task =
                task_node(&node.name).unwrap_or_else(|| panic!("no task for node {}", node.name));
            prepare(&task, &root).unwrap_or_else(|e| panic!("{}: {e}", node.name));
        }
        for err in &spec.errors {
            let task = task_error(&err.code).unwrap_or_else(|| panic!("no task for {}", err.code));
            prepare(&task, &root).unwrap_or_else(|e| panic!("{}: {e}", err.code));
        }
        for (name, task) in extra_bin_tasks() {
            prepare(&task, &root).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }
}
