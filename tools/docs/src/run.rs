//! A small witness for tutorial programs.
//! It runs `print`, `let`, `if`, and `for each` on literals and arithmetic.
//! It is not the compiler. Operator corners stay in `jb_check::total`.

use std::collections::HashMap;

use jb_check::node::Node;
use jb_check::parse;
use jb_check::total::{
    fadd, fcmp, fdiv, fmod_trunc, fmul, fneg, fsub, int_add, int_div, int_mod, int_mul, int_neg,
    int_sub, show, Value,
};

#[derive(Clone, Debug)]
enum Val {
    Int(i64),
    Float(f64),
    Bool(bool),
    Text(String),
    List(Vec<Val>),
    Nothing,
}

fn exec_lines(lines: &[Node], env: &mut HashMap<String, Val>) -> Result<(), String> {
    for line in lines {
        match line.k().as_str() {
            "comment" | "blank" => {}
            "let" => {
                let name = line.str("name").unwrap_or_default();
                let value = eval(&line.node("value").ok_or("let has no value")?, env)?;
                env.insert(name, value);
            }
            "do" => {
                let _ = eval(&line.node("expr").ok_or("do has no expr")?, env)?;
            }
            "if" => {
                let mut taken = false;
                for br in line.list("branches") {
                    if truth(&eval(&br.node("cond").ok_or("if has no cond")?, env)?)? {
                        exec_lines(&br.list("body"), env)?;
                        taken = true;
                        break;
                    }
                }
                if !taken {
                    exec_lines(&line.list("else"), env)?;
                }
            }
            "for" => {
                let var = line.str("var").unwrap_or_default();
                let iter = eval(&line.node("iter").ok_or("for has no list")?, env)?;
                let Val::List(items) = iter else {
                    return Err("for each walks a list literal".into());
                };
                for item in items {
                    env.insert(var.clone(), item);
                    exec_lines(&line.list("body"), env)?;
                }
                env.remove(&var);
            }
            other => return Err(format!("the witness does not run {other}")),
        }
    }
    Ok(())
}

fn eval(n: &Node, env: &mut HashMap<String, Val>) -> Result<Val, String> {
    match n.k().as_str() {
        "int" => Ok(Val::Int(n.int("v").unwrap_or(0))),
        "float" => {
            let text = n.float("v").unwrap_or_else(|| "0.0".into());
            let v: f64 = text.parse().unwrap_or(f64::NAN);
            Ok(Val::Float(v))
        }
        "bool" => Ok(Val::Bool(n.bool("v").unwrap_or(false))),
        "nothing" => Ok(Val::Nothing),
        "text" => {
            let mut s = String::new();
            for part in n.list("parts") {
                if part.k() == "_str" {
                    s.push_str(&part.str("s").unwrap_or_default());
                } else {
                    s.push_str(&display(&eval(&part, env)?));
                }
            }
            Ok(Val::Text(s))
        }
        "name" => {
            let name = n.str("v").unwrap_or_default();
            env.get(&name)
                .cloned()
                .ok_or_else(|| format!("unknown name {name}"))
        }
        "list" => {
            let mut items = Vec::new();
            for item in n.list("items") {
                items.push(eval(&item, env)?);
            }
            Ok(Val::List(items))
        }
        "neg" => match eval(&n.node("x").ok_or("neg")?, env)? {
            Val::Int(a) => int_neg(a).map(Val::Int).map_err(|c| format!("panic {c}")),
            Val::Float(a) => Ok(Val::Float(fneg(a))),
            _ => Err("unary minus needs Int or Float".into()),
        },
        "not" => match eval(&n.node("x").ok_or("not")?, env)? {
            Val::Bool(b) => Ok(Val::Bool(!b)),
            _ => Err("not needs Bool".into()),
        },
        "if" => {
            for br in n.list("branches") {
                if truth(&eval(&br.node("cond").ok_or("if")?, env)?)? {
                    return eval_tail(&br.list("body"), env);
                }
            }
            eval_tail(&n.list("else"), env)
        }
        "bin" => eval_bin(n, env),
        "call" => eval_call(n, env),
        other => Err(format!("the witness does not evaluate {other}")),
    }
}

fn eval_tail(lines: &[Node], env: &mut HashMap<String, Val>) -> Result<Val, String> {
    let expr = lines
        .iter()
        .rev()
        .find(|s| s.k() == "do")
        .and_then(|s| s.node("expr"))
        .ok_or("branch has no value")?;
    eval(&expr, env)
}

fn eval_call(n: &Node, env: &mut HashMap<String, Val>) -> Result<Val, String> {
    let name = n
        .node("fn")
        .filter(|f| f.k() == "name")
        .and_then(|f| f.str("v"))
        .unwrap_or_default();
    if name != "print" {
        return Err(format!("the witness does not call {name}"));
    }
    let args = n.list("args");
    let arg = args.first().ok_or("print needs one argument")?;
    let value = eval(&arg.node("value").ok_or("print arg")?, env)?;
    // The caller owns `out`. Thread it through by writing on a side channel
    // stored in the environment under a reserved key? The signature of eval
    // does not take `out`. Print lines are collected by stashing them on a
    // thread-local used only by this witness.
    LINES.with(|slot| {
        slot.borrow_mut().push(display(&value));
    });
    Ok(Val::Nothing)
}

fn eval_bin(n: &Node, env: &mut HashMap<String, Val>) -> Result<Val, String> {
    let op = n.str("op").unwrap_or_default();
    let left_n = n.node("l").ok_or("bin")?;
    let right_n = n.node("r").ok_or("bin")?;
    if op == "and" || op == "or" {
        let left = truth(&eval(&left_n, env)?)?;
        let skip = (op == "and" && !left) || (op == "or" && left);
        if skip {
            return Ok(Val::Bool(left));
        }
        return Ok(Val::Bool(truth(&eval(&right_n, env)?)?));
    }
    let left = eval(&left_n, env)?;
    let right = eval(&right_n, env)?;
    match (op.as_str(), left, right) {
        ("add", Val::Int(a), Val::Int(b)) => int_add(a, b).map(Val::Int).map_err(panic_code),
        ("sub", Val::Int(a), Val::Int(b)) => int_sub(a, b).map(Val::Int).map_err(panic_code),
        ("mul", Val::Int(a), Val::Int(b)) => int_mul(a, b).map(Val::Int).map_err(panic_code),
        ("div", Val::Int(a), Val::Int(b)) => int_div(a, b).map(Val::Int).map_err(panic_code),
        ("mod", Val::Int(a), Val::Int(b)) => int_mod(a, b).map(Val::Int).map_err(panic_code),
        ("add", Val::Float(a), Val::Float(b)) => Ok(Val::Float(fadd(a, b))),
        ("sub", Val::Float(a), Val::Float(b)) => Ok(Val::Float(fsub(a, b))),
        ("mul", Val::Float(a), Val::Float(b)) => Ok(Val::Float(fmul(a, b))),
        ("div", Val::Float(a), Val::Float(b)) => Ok(Val::Float(fdiv(a, b))),
        ("mod", Val::Float(a), Val::Float(b)) => Ok(Val::Float(fmod_trunc(a, b))),
        ("add", Val::Text(a), Val::Text(b)) => Ok(Val::Text(a + &b)),
        ("eq", a, b) => Ok(Val::Bool(same(&a, &b))),
        ("ne", a, b) => Ok(Val::Bool(!same(&a, &b))),
        (cmp, Val::Int(a), Val::Int(b)) => Ok(Val::Bool(icmp(cmp, a, b))),
        (cmp, Val::Float(a), Val::Float(b)) => Ok(Val::Bool(fcmp(cmp, a, b))),
        _ => Err(format!("the witness cannot apply {op}")),
    }
}

fn panic_code(code: &str) -> String {
    format!("panic {code}")
}

fn truth(v: &Val) -> Result<bool, String> {
    match v {
        Val::Bool(b) => Ok(*b),
        _ => Err("a condition needs Bool".into()),
    }
}

fn same(a: &Val, b: &Val) -> bool {
    match (a, b) {
        (Val::Int(x), Val::Int(y)) => x == y,
        (Val::Bool(x), Val::Bool(y)) => x == y,
        (Val::Float(x), Val::Float(y)) => x == y,
        (Val::Text(x), Val::Text(y)) => x == y,
        (Val::Nothing, Val::Nothing) => true,
        _ => false,
    }
}

fn icmp(op: &str, a: i64, b: i64) -> bool {
    match op {
        "lt" => a < b,
        "le" => a <= b,
        "gt" => a > b,
        "ge" => a >= b,
        _ => false,
    }
}

fn display(v: &Val) -> String {
    match v {
        Val::Int(n) => n.to_string(),
        Val::Bool(b) => b.to_string(),
        Val::Float(f) => show(&Value::Float(*f)),
        Val::Text(s) => s.clone(),
        Val::Nothing => "nothing".into(),
        Val::List(xs) => {
            let inner = xs.iter().map(display).collect::<Vec<_>>().join(", ");
            format!("[{inner}]")
        }
    }
}

std::thread_local! {
    static LINES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub fn run_main(src: &str) -> Result<String, String> {
    LINES.with(|slot| slot.borrow_mut().clear());
    exec_clear(src)?;
    LINES.with(|slot| {
        let lines = slot.borrow();
        if lines.is_empty() {
            Ok(String::new())
        } else {
            Ok(lines.join("\n"))
        }
    })
}

fn exec_clear(src: &str) -> Result<(), String> {
    let tree = parse(src).map_err(|e| e.msg)?;
    let mut main = None;
    for item in tree.list("items") {
        if item.k() == "fn" && item.str("name").as_deref() == Some("main") {
            main = Some(item);
        }
    }
    let main = main.ok_or("program has no main")?;
    let mut env = HashMap::new();
    exec_lines(&main.list("body"), &mut env)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tutorial_steps_print() {
        let hello = run_main("to main\n  print(\"hello, world\")\n").unwrap();
        assert_eq!(hello, "hello, world");
        let bound = run_main("to main\n  let total be 2 + 3\n  print(\"{total}\")\n").unwrap();
        assert_eq!(bound, "5");
        let choice = run_main(
            "to main\n  let n be 1\n  if n > 0\n    print(\"yes\")\n  else\n    print(\"no\")\n",
        )
        .unwrap();
        assert_eq!(choice, "yes");
        let next = run_main(
            "to main\n  let count be 0\n  let next be count + 1\n  print(\"{count}\")\n  print(\"{next}\")\n",
        )
        .unwrap();
        assert_eq!(next, "0\n1");
        let words =
            run_main("to main\n  for each word in [\"one\", \"two\"]\n    print(word)\n").unwrap();
        assert_eq!(words, "one\ntwo");
    }
}
