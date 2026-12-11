//! Bounded parser fuzz. Nightly cargo-fuzz is not installed; this is proptest.
use jb_check::parse;
use proptest::prelude::*;
use proptest::test_runner::{Config, FileFailurePersistence, TestError, TestRunner};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::{Duration, Instant};

fn main() {
    let seconds: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(20);
    let deadline = Instant::now() + Duration::from_secs(seconds);
    let mut execs = 0u64;
    let mut crashes = 0u64;
    let mut sample = String::new();
    let strategy = prop::collection::vec(any::<u8>(), 0..400);
    while Instant::now() < deadline {
        let mut runner = TestRunner::new(Config {
            cases: 2000,
            failure_persistence: Some(Box::new(FileFailurePersistence::Off)),
            ..Config::default()
        });
        let result = runner.run(&strategy, |bytes| {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let held = text.clone();
            let ran = catch_unwind(AssertUnwindSafe(|| {
                let _ = parse(&held);
            }));
            if ran.is_err() {
                prop_assert!(false, "panic");
            }
            Ok(())
        });
        match result {
            Ok(()) => execs += 2000,
            Err(TestError::Fail(_, value)) => {
                crashes += 1;
                sample = format!("{value:?}");
                execs += 1;
                break;
            }
            Err(_) => {
                crashes += 1;
                break;
            }
        }
        if crashes > 0 {
            break;
        }
    }
    println!("fuzz engine=proptest seconds={seconds} execs={execs} crashes={crashes}");
    if crashes > 0 {
        println!("sample={sample}");
        std::process::exit(1);
    }
}
