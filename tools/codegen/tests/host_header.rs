use jb_codegen::{host_c_header, host_dts};

#[test]
fn committed_headers_match_the_boundary() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("proof");
    let c = std::fs::read_to_string(dir.join("junebug-host.h")).unwrap();
    let ts = std::fs::read_to_string(dir.join("junebug-host.d.ts")).unwrap();
    assert_eq!(c, host_c_header());
    assert_eq!(ts, host_dts());
}
