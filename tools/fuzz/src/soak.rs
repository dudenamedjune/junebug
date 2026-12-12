//! Deterministic and randomized soak for the junebug lexer, parser, and type checker.
//!
//! Nightly cargo-fuzz is not required. Each input is bounded, a panic is caught,
//! and a watchdog aborts the process when one input stops making progress.

use jb_check::lex;
use std::env;
use std::fs;
use std::io::Write;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::exit;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

const DICT: &[&[u8]] = &[
    b"to",
    b"main",
    b"print",
    b"if",
    b"then",
    b"else",
    b"let",
    b"be",
    b"Say",
    b"\"",
    b"\n",
    b"  ",
    b"(",
    b")",
    b"{",
    b"}",
    b"true",
    b"false",
    b"9223372036854775807",
    b"9223372036854775808",
    b"-9223372036854775808",
    b"-9223372036854775807",
    b"sk-live-",
    b"release key",
    b"signing key",
    b"decapsulation key",
    b"secret bytes",
    b" or ",
    b" and ",
    b"gives",
    b"fail",
    b"nothing",
    b"Int",
    b"ghp_",
    b"sk-ant-",
];

const MAX_BYTES: usize = 2048;
const MAX_PAREN_DEPTH: i32 = 192;

static CURRENT: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static LAST_PANIC: Mutex<String> = Mutex::new(String::new());
static TICK: AtomicU64 = AtomicU64::new(0);
static STOP: AtomicBool = AtomicBool::new(false);

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        if z == 0 {
            z = 0xA5A5_A5A5_A5A5_A5A5;
        }
        Rng(z)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        if x == 0 {
            x = 0x9E37_79B9_7F4A_7C15;
        }
        self.0 = x;
        x
    }

    fn gen(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next_u64() as usize) % n
        }
    }
}

struct Stats {
    inputs: u64,
    corpus: u64,
    mutated: u64,
    lex_ok: u64,
    lex_err: u64,
    parse_ok: u64,
    parse_err: u64,
    typecheck: u64,
    typecheck_ok: u64,
    typecheck_err: u64,
    utf8_reject: u64,
    panics: u64,
    max_us: u128,
}

impl Stats {
    fn new() -> Self {
        Stats {
            inputs: 0,
            corpus: 0,
            mutated: 0,
            lex_ok: 0,
            lex_err: 0,
            parse_ok: 0,
            parse_err: 0,
            typecheck: 0,
            typecheck_ok: 0,
            typecheck_err: 0,
            utf8_reject: 0,
            panics: 0,
            max_us: 0,
        }
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn collect_files(dir: &Path, jb_only: bool, out: &mut Vec<PathBuf>) {
    if !dir.is_dir() {
        return;
    }
    let mut stack = vec![dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if !path.is_file() {
                continue;
            }
            if jb_only && path.extension().and_then(|e| e.to_str()) != Some("jb") {
                continue;
            }
            out.push(path);
        }
    }
}

fn load_seeds() -> Vec<Vec<u8>> {
    let root = repo_root();
    let mut paths = Vec::new();
    collect_files(&root.join("examples"), true, &mut paths);
    collect_files(&root.join("conformance"), true, &mut paths);
    collect_files(&root.join("tools/ir/tests/fixtures"), true, &mut paths);
    collect_files(&root.join("tools/fuzz/corpus"), false, &mut paths);
    paths.sort();
    paths.dedup();
    let mut seeds = Vec::with_capacity(paths.len());
    for path in paths {
        match fs::read(&path) {
            Ok(bytes) => seeds.push(bytes),
            Err(err) => eprintln!("fuzz skip {}: {err}", path.display()),
        }
    }
    seeds
}

fn clamp_parens(buf: &mut Vec<u8>) {
    let mut depth = 0i32;
    for byte in buf.iter_mut() {
        match *byte {
            b'(' | b'[' | b'{' => {
                depth += 1;
                if depth > MAX_PAREN_DEPTH {
                    *byte = b'x';
                    depth -= 1;
                }
            }
            b')' | b']' | b'}' => {
                if depth > 0 {
                    depth -= 1;
                }
            }
            _ => {}
        }
    }
}

fn insert_slice(buf: &mut Vec<u8>, at: usize, extra: &[u8]) {
    if buf.len() + extra.len() > MAX_BYTES {
        return;
    }
    let at = at.min(buf.len());
    buf.splice(at..at, extra.iter().copied());
}

fn mutate(seed: &[u8], rng: &mut Rng, out: &mut Vec<u8>) {
    out.clear();
    if seed.len() > MAX_BYTES {
        out.extend_from_slice(&seed[..MAX_BYTES]);
    } else {
        out.extend_from_slice(seed);
    }
    if out.is_empty() {
        out.push(b'\n');
    }
    let ops = 1 + rng.gen(6);
    for _ in 0..ops {
        if out.len() > MAX_BYTES {
            out.truncate(MAX_BYTES);
        }
        match rng.gen(10) {
            0 if !out.is_empty() => {
                let i = rng.gen(out.len());
                out[i] ^= 1u8 << rng.gen(8);
            }
            1 => {
                let i = rng.gen(out.len() + 1);
                if out.len() < MAX_BYTES {
                    out.insert(i, rng.next_u64() as u8);
                }
            }
            2 if out.len() > 1 => {
                let i = rng.gen(out.len());
                out.remove(i);
            }
            3 => {
                let word = DICT[rng.gen(DICT.len())];
                let i = rng.gen(out.len() + 1);
                insert_slice(out, i, word);
            }
            4 if !out.is_empty() => {
                let n = rng.gen(out.len());
                out.truncate(n.max(1));
            }
            5 if out.len() > 1 && out.len() < MAX_BYTES => {
                let start = rng.gen(out.len());
                let room = (out.len() - start).min(16);
                if room > 0 {
                    let len = 1 + rng.gen(room);
                    let chunk = out[start..start + len].to_vec();
                    let at = rng.gen(out.len() + 1);
                    insert_slice(out, at, &chunk);
                }
            }
            6 => {
                let i = rng.gen(out.len() + 1);
                insert_slice(out, i, &[0xff, 0xfe]);
            }
            7 => {
                let i = rng.gen(out.len() + 1);
                insert_slice(out, i, b"\n  ");
            }
            8 if !out.is_empty() => {
                let alphabet = b" \n\t\"(){}[]+-*/:.";
                let i = rng.gen(out.len());
                out[i] = alphabet[rng.gen(alphabet.len())];
            }
            _ => {
                let word = DICT[rng.gen(DICT.len())];
                let i = rng.gen(out.len() + 1);
                insert_slice(out, i, word);
            }
        }
    }
    if out.len() > MAX_BYTES {
        out.truncate(MAX_BYTES);
    }
    if out.is_empty() {
        out.push(b'\n');
    }
    clamp_parens(out);
}

fn gen_structured(rng: &mut Rng, out: &mut Vec<u8>) {
    let program = match rng.gen(8) {
        0 => {
            let nums = [
                "0",
                "1",
                "2",
                "41",
                "9223372036854775807",
                "9223372036854775808",
                "-9223372036854775808",
                "-9223372036854775807",
            ];
            format!("to main\n  print(\"{{{}}}\")\n", nums[rng.gen(nums.len())])
        }
        1 => {
            let depth = 1 + rng.gen(36);
            let mut text = String::from("to main\n");
            for level in 0..depth {
                for _ in 0..=level {
                    text.push_str("  ");
                }
                text.push_str("if true\n");
            }
            for _ in 0..=depth {
                text.push_str("  ");
            }
            text.push_str("print(\"nested\")\n");
            text
        }
        2 => {
            let lines = [
                "Say the release key.\n",
                "Say the signing key.\n",
                "Say the decapsulation key.\n",
                "Say the secret bytes.\n",
                "Say \"sk-live-4eC39HqLyjWDarjtT1zdp7dc\".\n",
                "Say \"sk-live-short\".\n",
                "Say \"hello, world\".\n",
                "Say \"ghp_abcdefghijklmnop\".\n",
                "Say \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\".\n",
            ];
            lines[rng.gen(lines.len())].to_string()
        }
        3 => format!(
            "to main\n  let value be {}\n  print(\"{{value}}\")\n",
            rng.gen(40)
        ),
        4 => "to main gives Nothing or Text\n  fail \"nope\"\n".to_string(),
        5 => "to main\n  print(\"{1 / 0}\")\n".to_string(),
        6 => "to main\n  if true\n    print(\"yes\")\n  else\n    print(\"no\")\n".to_string(),
        _ => format!(
            "to main\n  let left be {}\n  let right be {}\n  print(\"{{left + right}}\")\n",
            rng.gen(20),
            rng.gen(20)
        ),
    };
    out.clear();
    out.extend_from_slice(program.as_bytes());
    if out.len() > MAX_BYTES {
        out.truncate(MAX_BYTES);
    }
    clamp_parens(out);
}

fn stages(text: &str, stats: &mut Stats) {
    match lex::lex(text) {
        Ok(_) => stats.lex_ok += 1,
        Err(_) => stats.lex_err += 1,
    }
    let parsed = jb_check::parse(text);
    if parsed.is_ok() {
        stats.parse_ok += 1;
        stats.typecheck += 1;
        match jb_ir::compile(text, "fuzz.jb") {
            Ok(_) => stats.typecheck_ok += 1,
            Err(_) => stats.typecheck_err += 1,
        }
    } else {
        stats.parse_err += 1;
    }
}

fn exercise(data: &[u8], stats: &mut Stats) {
    stats.inputs += 1;
    jb_check::fuzz_parse(data);
    if let Ok(text) = std::str::from_utf8(data) {
        stages(text, stats);
    } else {
        stats.utf8_reject += 1;
        let text = String::from_utf8_lossy(data);
        stages(&text, stats);
    }
}

fn record_failure(kind: &str, detail: &str) {
    let root = repo_root();
    let crash_dir = root.join("tools/fuzz/crashes");
    let _ = fs::create_dir_all(&crash_dir);
    let bytes = CURRENT.lock().map(|g| g.clone()).unwrap_or_default();
    let bin_path = crash_dir.join(format!("{kind}.bin"));
    let _ = fs::write(&bin_path, &bytes);
    let preview = String::from_utf8_lossy(&bytes);
    let preview: String = preview.chars().take(400).collect();
    let entry = format!(
        "\n## {kind}\n\n{detail}\n\ninput file: `{}` ({} bytes)\n\n```\n{preview}\n```\n",
        bin_path.display(),
        bytes.len()
    );
    let finding = root.join("tools/fuzz/FINDINGS.md");
    if let Ok(mut file) = fs::OpenOptions::new().append(true).open(&finding) {
        let _ = file.write_all(entry.as_bytes());
    }
    eprintln!("fuzz {kind}: {detail}");
    eprintln!("fuzz reproducer: {}", bin_path.display());
}

fn arm_watchdog() {
    thread::spawn(|| {
        let mut previous = 0u64;
        let mut stalls = 0u32;
        loop {
            thread::sleep(Duration::from_secs(1));
            if STOP.load(Ordering::Relaxed) {
                break;
            }
            let tick = TICK.load(Ordering::Relaxed);
            if tick == previous {
                stalls += 1;
                if stalls >= 30 {
                    record_failure("hang", "no input completed for 30 seconds");
                    exit(1);
                }
            } else {
                stalls = 0;
                previous = tick;
            }
        }
    });
}

fn run_one(buf: &[u8], stats: &mut Stats) -> bool {
    {
        let mut slot = CURRENT.lock().unwrap_or_else(|err| err.into_inner());
        slot.clear();
        slot.extend_from_slice(buf);
    }
    let started = Instant::now();
    let ran = panic::catch_unwind(AssertUnwindSafe(|| {
        let mut local = Stats::new();
        exercise(buf, &mut local);
        local
    }));
    let elapsed = started.elapsed().as_micros();
    if elapsed > stats.max_us {
        stats.max_us = elapsed;
    }
    TICK.fetch_add(1, Ordering::Relaxed);
    match ran {
        Ok(local) => {
            stats.inputs += local.inputs;
            stats.lex_ok += local.lex_ok;
            stats.lex_err += local.lex_err;
            stats.parse_ok += local.parse_ok;
            stats.parse_err += local.parse_err;
            stats.typecheck += local.typecheck;
            stats.typecheck_ok += local.typecheck_ok;
            stats.typecheck_err += local.typecheck_err;
            stats.utf8_reject += local.utf8_reject;
            true
        }
        Err(_) => {
            stats.panics += 1;
            let detail = LAST_PANIC.lock().map(|g| g.clone()).unwrap_or_default();
            record_failure("panic", &detail);
            false
        }
    }
}

fn parse_u64(text: &str) -> u64 {
    let text = text.trim();
    if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).unwrap_or_else(|_| {
            eprintln!("fuzz: bad seed {text}");
            exit(2);
        })
    } else {
        text.parse().unwrap_or_else(|_| {
            eprintln!("fuzz: bad seed {text}");
            exit(2);
        })
    }
}

fn arg(args: &[String], name: &str, default: &str) -> String {
    args.windows(2)
        .find(|pair| pair[0] == name)
        .map(|pair| pair[1].clone())
        .unwrap_or_else(|| default.to_string())
}

fn main() {
    panic::set_hook(Box::new(|info| {
        let mut msg = String::new();
        if let Some(loc) = info.location() {
            msg.push_str(&format!("{}:{}:{}: ", loc.file(), loc.line(), loc.column()));
        }
        if let Some(text) = info.payload().downcast_ref::<&str>() {
            msg.push_str(text);
        } else if let Some(text) = info.payload().downcast_ref::<String>() {
            msg.push_str(text);
        } else {
            msg.push_str("panic");
        }
        if let Ok(mut slot) = LAST_PANIC.lock() {
            *slot = msg;
        }
    }));

    let args: Vec<String> = env::args().skip(1).collect();
    let inputs: u64 = parse_u64(&arg(&args, "--inputs", "100000"));
    let seed = parse_u64(&arg(&args, "--seed", "0x5eed0001"));
    let label = arg(&args, "--label", "deterministic");
    if inputs == 0 {
        eprintln!("fuzz: --inputs must be at least 1");
        exit(2);
    }

    let seeds = load_seeds();
    if seeds.is_empty() {
        eprintln!("fuzz: no corpus seeds");
        exit(1);
    }
    arm_watchdog();
    let started = Instant::now();
    let mut stats = Stats::new();
    let mut buf = Vec::with_capacity(MAX_BYTES);

    for seed_bytes in &seeds {
        stats.corpus += 1;
        if !run_one(seed_bytes, &mut stats) {
            exit(1);
        }
    }

    let mut rng = Rng::new(seed);
    let mut n = 0u64;
    while n < inputs {
        if n % 4 == 0 {
            gen_structured(&mut rng, &mut buf);
        } else {
            let pick = &seeds[rng.gen(seeds.len())];
            mutate(pick, &mut rng, &mut buf);
        }
        stats.mutated += 1;
        if !run_one(&buf, &mut stats) {
            exit(1);
        }
        n += 1;
        if n % 20000 == 0 {
            let elapsed = started.elapsed().as_secs_f64();
            eprintln!(
                "fuzz progress={n} elapsed_s={elapsed:.1} rate={:.0}/s",
                n as f64 / elapsed.max(0.001)
            );
        }
    }

    STOP.store(true, Ordering::Relaxed);
    let elapsed = started.elapsed().as_secs_f64();
    if stats.mutated < inputs {
        eprintln!("fuzz: mutated {} < {inputs}", stats.mutated);
        exit(1);
    }
    if stats.lex_ok + stats.lex_err != stats.inputs {
        eprintln!(
            "fuzz: lexer coverage {} + {} != {}",
            stats.lex_ok, stats.lex_err, stats.inputs
        );
        exit(1);
    }
    if stats.parse_ok + stats.parse_err != stats.inputs {
        eprintln!(
            "fuzz: parser coverage {} + {} != {}",
            stats.parse_ok, stats.parse_err, stats.inputs
        );
        exit(1);
    }
    if stats.typecheck_ok + stats.typecheck_err != stats.typecheck {
        eprintln!("fuzz: typecheck accounting mismatch");
        exit(1);
    }
    if stats.typecheck < 1000 || stats.typecheck_ok < 500 {
        eprintln!(
            "fuzz: type checker saw {} calls ({} ok); want a real soak",
            stats.typecheck, stats.typecheck_ok
        );
        exit(1);
    }
    if stats.panics != 0 {
        exit(1);
    }
    println!(
        "fuzz label={label} engine=mutation seed=0x{seed:x} corpus={} mutated={} inputs={} lex_ok={} lex_err={} parse_ok={} parse_err={} typecheck={} typecheck_ok={} typecheck_err={} utf8_reject={} panics=0 hangs=0 max_us={} elapsed_s={elapsed:.2}",
        stats.corpus,
        stats.mutated,
        stats.inputs,
        stats.lex_ok,
        stats.lex_err,
        stats.parse_ok,
        stats.parse_err,
        stats.typecheck,
        stats.typecheck_ok,
        stats.typecheck_err,
        stats.utf8_reject,
        stats.max_us
    );
}
