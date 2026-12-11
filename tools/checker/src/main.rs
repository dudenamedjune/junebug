use jb_check::{check, parse, print, shadow};
use serde_json::Value;
use std::env;
use std::fs;
use std::process::exit;

fn sorted(v: &Value) -> Value {
    match v {
        Value::Array(xs) => Value::Array(xs.iter().map(sorted).collect()),
        Value::Object(map) => {
            let mut keys: Vec<_> = map.keys().cloned().collect();
            keys.sort();
            let mut out = serde_json::Map::new();
            for k in keys {
                out.insert(k.clone(), sorted(&map[&k]));
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}

fn main() {
    let mut args = env::args().skip(1);
    let cmd = args.next().unwrap_or_else(|| "parse".into());
    if cmd == "recheck" {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let src = fs::read_to_string(root.join("examples/05-counter/main.jb")).unwrap();
        let rules = check::load_rules(&root.join("june.junebug-profile"));
        match check::measure_recheck(&src, &rules) {
            Ok(r) => {
                let status = if r.mean < r.limit { "pass" } else { "miss" };
                let miss = if r.mean < r.limit { 0.0 } else { r.mean - r.limit };
                println!(
                    "recheck n={} mean_ms={:.3} stdev_ms={:.3} min_ms={:.3} max_ms={:.3} limit_ms={:.0} status={} miss_by_ms={:.3} profile_ms={:.3} purity_ms={:.3} shadow_ms={:.3}",
                    r.n, r.mean, r.stdev, r.min, r.max, r.limit, status, miss, r.profile_ms, r.purity_ms, r.shadow_ms
                );
            }
            Err(e) => {
                eprintln!("recheck failed: {e:?}");
                exit(1);
            }
        }
        return;
    }
    if cmd == "shadow" {
        let path = args.next().expect("file");
        let src = fs::read_to_string(&path).unwrap_or_else(|e| {
            eprintln!("{e}");
            exit(1);
        });
        match shadow::check(&src, &path) {
            Ok(ds) => println!("{}", serde_json::to_string(&sorted(&serde_json::Value::Array(ds))).unwrap()),
            Err(e) => {
                println!("{}", serde_json::to_string(&sorted(&e.diagnostic(&path))).unwrap());
                exit(1);
            }
        }
        return;
    }
    if cmd == "check" || cmd == "core" {
        let path = args.next().expect("file");
        let src = fs::read_to_string(&path).unwrap_or_else(|e| {
            eprintln!("{e}");
            exit(1);
        });
        let result = if cmd == "core" {
            check::core_check(&src, &path)
        } else {
            let rules = check::load_rules(std::path::Path::new("june.junebug-profile"));
            check::check(&src, &rules, &path)
        };
        match result {
            Ok(ds) => {
                println!("{}", serde_json::to_string(&sorted(&serde_json::Value::Array(ds))).unwrap());
            }
            Err(e) => {
                println!("{}", serde_json::to_string(&sorted(&e.diagnostic(&path))).unwrap());
                exit(1);
            }
        }
        return;
    }
    if cmd != "parse" && cmd != "fmt" {
        eprintln!("usage: jb-check parse|fmt|check|core FILE");
        exit(2);
    }
    let path = args.next().expect("file");
    let src = fs::read_to_string(&path).unwrap_or_else(|e| {
        eprintln!("{e}");
        exit(1);
    });
    match parse(&src) {
        Ok(tree) => {
            if cmd == "fmt" {
                print!("{}", print::render(&tree));
                return;
            }
            println!("{}", serde_json::to_string(&sorted(&tree.to_json())).unwrap());
        }
        Err(e) => {
            println!("{}", serde_json::to_string(&sorted(&e.diagnostic(&path))).unwrap());
            exit(1);
        }
    }
}
