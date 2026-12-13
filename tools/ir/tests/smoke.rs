use jb_ir::compile;

fn must(src: &str) -> String {
    match compile(src, "snippet.jb") {
        Ok(c) => c.module.to_string(),
        Err(e) => panic!("{e}\n{src}"),
    }
}

fn must_err(src: &str, code: &str) {
    match compile(src, "snippet.jb") {
        Ok(c) => panic!("expected {code}, lowered\n{}", c.module),
        Err(e) => assert!(e.code.contains(code), "{e}"),
    }
}

#[test]
fn examples_02_through_05_lower() {
    for name in ["02-config", "03-shapes", "04-eval", "05-counter"] {
        let path = format!("../../examples/{name}/main.jb");
        let src = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        match jb_ir::compile(&src, "snippet.jb") {
            Ok(_) => {}
            Err(e) => {
                let canon = jb_check::english::lower_source(&src).unwrap_or_else(|err| err.msg);
                panic!("{name}: {e}\n--- canonical ---\n{canon}");
            }
        }
        let ir = must(&src);
        assert!(
            ir.contains("func main") || ir.contains("@main") || ir.contains("main"),
            "{name} did not lower a main\n{ir}"
        );
    }
    let screen = must(
        "Counter screen.\nStart with count at 0.\nShow the count as the title.\nShow a \"+\" button. When clicked, add 1 to count.\nShow a \"-\" button. When clicked, subtract 1 from count.\n",
    );
    assert!(screen.contains("type State"), "{screen}");
    assert!(screen.contains("fn init"), "{screen}");
    assert!(screen.contains("fn update"), "{screen}");
    assert!(!screen.contains("Node"), "{screen}");
    assert!(!screen.contains("fn view"), "{screen}");
    assert!(!screen.contains("jbScreen"), "{screen}");
}

#[test]
fn hello_and_words() {
    let hello = must(include_str!("../../../examples/01-hello/main.jb"));
    assert!(hello.contains("call.rt jb_print"));
    assert!(!hello.contains("call.rt jb_paint"));
    assert!(!hello.contains("call.rt jb_state"));
    assert!(!hello.contains("adapter "));
    assert!(!hello.contains("nothing"));
    let words = must(include_str!("../../../examples/06-words/main.jb"));
    assert!(words.contains("int.add"));
    assert!(words.contains("overflow:JB5001"));
    assert!(words.contains("map.set"));
    assert!(words.contains("order:replace_in_place"));
    assert!(words.contains("type Entry of K and V"));
    assert!(words.contains("or.is_success"));
}

#[test]
fn surface() {
    let ir = must(
        r#"
to main
  let a be 7
  print("{1 + 2}")
  print("{5 - 1}")
  print("{3 * 4}")
  print("{-a}")
  print("{7 / 2}")
  print("{-5 mod 2}")
"#,
    );
    assert!(ir.contains("int.div"));
    assert!(ir.contains("zero:JB5003"));
    assert!(ir.contains("int.neg"));
    assert!(ir.contains("int.mod"));

    let ir = must(
        r#"
to main
  print("{1.0 + 2.0}")
  print("{1.0 / 0.0}")
  print("{0.0 / 0.0}")
  print("{-0.0}")
  print("{-5.0 mod 2.0}")
  print("{0.0 is -0.0}")
"#,
    );
    assert!(ir.contains("float.div"));
    assert!(ir.contains("! ieee"));
    assert!(ir.contains("float.mod"));
    assert!(ir.contains("fmod_trunc"));
    assert!(ir.contains("float.neg"));
    assert!(ir.contains("float:ordered"));

    let ir = must(
        r#"
to main
  let m: Map of Text and Int be Map.empty
  let n be m.get("a") or else 0
  print("{n}")
"#,
    );
    assert!(ir.contains("or.else") || ir.contains("or.is_success"));
    assert!(ir.contains("map.get"));

    let ir = must(
        r#"
to parse(v: Int or nothing) gives Int or nothing
  try v

to main
  print("{parse(Int.parse("3")) or else 0}")
"#,
    );
    assert!(ir.contains("or.is_success"));
    assert!(ir.contains("or.success"));

    let ir = must(
        r#"
to main
  let m be Map.empty.set("b", 1).set("a", 2).set("b", 9)
  print(m.keys.join(", "))
  let s be Set.empty.add("a").add("a").add("b")
  print(s.items.join(", "))
"#,
    );
    assert!(ir.contains("map.set"));
    assert!(ir.contains("map.keys"));
    assert!(ir.contains("set.add"));
    assert!(ir.contains("order:add_keeps_place"));

    let ir = must(
        r#"
type Rect has
  width: Int
  height: Int
  let area be width * height

to main
  let r be Rect(width: 3, height: 4)
  let r2 be r with (width: 5)
  print("{r2.area}")
  print("{r2.width}")
"#,
    );
    assert!(ir.contains("fn Rect.area"));
    assert!(ir.contains("record"));
    assert!(ir.contains("with"));

    let ir = must(
        r#"
type Color is one of
  red
  green
  blue(n: Int)

to main
  let c be Color.blue(n: 2)
  match c
    red => print("red")
    green => print("green")
    blue(n) => print("{n}")
"#,
    );
    assert!(ir.contains("enum"));
    assert!(ir.contains("blue"));

    let ir = must(
        r#"
to main
  let xs be [1, 2, 3]
  for each x in xs
    print("{x}")
"#,
    );
    assert!(ir.contains("list.get"));
    assert!(ir.contains("oob:JB5002"));

    let ir = must(
        r#"
to main
  let t be true and not false or false
  let n be if t then 1 else 0
  print("{n}")
  if t
    print("yes")
  else
    print("no")
"#,
    );
    assert!(ir.contains("branch"));

    must_err(
        r#"
to main
  let n be Node.button(label: "go", enabled: true, action: 1)
  print(n.description)
"#,
        "JB2005",
    );

    let ir = must(
        r#"
to show(v: Int or nothing) gives Text
  guard v is not nothing else "none"
  "{v}"

to main
  print(show(Int.parse("3")))
"#,
    );
    assert!(ir.contains("or.success_value"));

    let ir = must(
        r#"
to main
  print("{1 / 0}")
"#,
    );
    assert!(ir.contains("int.div"));
    assert!(ir.contains("zero:JB5003"));
    assert!(ir.contains("overflow:JB5001"));

    let ir = must(
        r#"
to main
  let bonus be 2
  let xs be [1, 2, 3]
  let ys be xs.map(n => n + bonus)
  print("{ys.count}")
"#,
    );
    assert!(ir.contains("list.map"));
    assert!(ir.contains("int.add"));

    let ir = must(
        r#"
type E is one of
  boom

to f(n: Int) gives Int or E
  if n is 0 then fail E.boom else n

to main
  print("{f(1) or else 0}")
"#,
    );
    assert!(ir.contains("or.failure"));
    assert!(ir.contains("enum.new E.boom"));
}

#[test]
fn rejected() {
    must_err(
        r#"
to main
  let m be Map.empty
  print("{m.count}")
"#,
        "JB2004",
    );
    must_err(
        r#"
to main
  let m: Map of Float and Int be Map.empty
  print("{m.count}")
"#,
        "JB2017",
    );
    let ir = must(
        r#"
type Entry has
  key: Text
  value: Int

to main
  let row be Entry(key: "a", value: 1)
  print("{row.value}")
"#,
    );
    assert!(ir.contains("type Entry"));
    assert!(!ir.contains("type Entry of K and V"));
    must_err(
        r#"
type Entry has
  key: Text
  value: Int

to main
  let m: Map of Text and Int be Map.empty
  print("{m.entries.count}")
"#,
        "JB2003",
    );
}
