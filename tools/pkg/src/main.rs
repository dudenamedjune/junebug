#![forbid(unsafe_code)]

fn main() {
    let code = jb_pkg::cli::entry();
    std::process::exit(code);
}
