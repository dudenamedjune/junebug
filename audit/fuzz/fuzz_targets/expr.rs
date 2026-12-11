#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    junebug_eval::fuzz::fuzz_expr(data);
});
