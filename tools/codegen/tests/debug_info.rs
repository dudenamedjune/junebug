//! Source-level debug info.
//!
//! Native binaries carry a DWARF line table whose file is the `.jb` source.
//! Wasm binaries keep a `name` section and a sibling `.wasm.map`. The map is
//! Source Map v3: one generated line, four VLQ fields per segment
//! (file offset, source index, 0-based line, 0-based column). See
//! `wasm_map.rs` for the full contract.

use jb_codegen::{
    build_source, debug_source_line, emit_llvm, emit_llvm_with, BuildOpts, EmitOpts, Target,
};
use jb_ir::{compile, Func, Module, Span, Term};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("jb-dbg-{}-{}", std::process::id(), name));
    fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn build(file: &Path, target: Target, opt: u8) -> PathBuf {
    let ext = match target {
        Target::X86_64PcLinuxGnu => "bin",
        Target::Wasm32Wasip1 | Target::Wasm32Unknown => "wasm",
    };
    let out = scratch(&format!("o{opt}.{ext}"));
    build_source(
        file,
        &BuildOpts {
            target,
            opt,
            debug: true,
            emit_ll: None,
            link_unused_crypto: false,
        },
        &out,
    )
    .unwrap_or_else(|e| panic!("build {}: {e}", file.display()));
    out
}

fn load(rel: &str) -> (PathBuf, String, Module) {
    let path = repo().join(rel);
    let src = fs::read_to_string(&path).unwrap();
    let compiled = compile(&src, &path.display().to_string()).unwrap();
    (path, src, compiled.module)
}

fn span_lines(module: &Module) -> BTreeSet<u32> {
    let mut lines = BTreeSet::new();
    for func in &module.funcs {
        note(&func.span, &mut lines);
        for block in &func.blocks {
            for inst in &block.insts {
                note(&inst.span, &mut lines);
            }
            if let Term::Panic { span, .. } = &block.term {
                note(span, &mut lines);
            }
        }
    }
    lines
}

fn span_cols(module: &Module) -> BTreeSet<u32> {
    let mut cols = BTreeSet::new();
    for func in &module.funcs {
        if func.span.col > 0 {
            cols.insert(func.span.col);
        }
        for block in &func.blocks {
            for inst in &block.insts {
                if inst.span.col > 0 {
                    cols.insert(inst.span.col);
                }
            }
        }
    }
    cols
}

fn note(span: &Span, lines: &mut BTreeSet<u32>) {
    if span.line > 0 {
        lines.insert(span.line);
    }
}

fn first_line(func: &Func) -> u32 {
    let mut best = if func.span.line == 0 {
        1
    } else {
        func.span.line
    };
    for block in &func.blocks {
        for inst in &block.insts {
            if inst.span.line > 0 && inst.span.line < best {
                best = inst.span.line;
            }
        }
    }
    best
}

#[test]
fn debug_ir_names_the_jb_file_and_plain_ir_does_not() {
    let (path, _, module) = load("examples/01-hello/main.jb");
    let ll = emit_llvm_with(
        &module,
        EmitOpts {
            target: Target::X86_64PcLinuxGnu,
            debug: true,
            optimized: false,
        },
    )
    .unwrap();
    assert!(ll.contains("!DICompileUnit("), "{ll}");
    assert!(ll.contains("distinct !DISubprogram("), "{ll}");
    assert!(ll.contains("!DIFile(filename: \"main.jb\""), "{ll}");
    assert!(ll.contains("!DILocation(line: "), "{ll}");
    assert!(ll.contains(&format!(
        "directory: \"{}\"",
        path.parent().unwrap().display()
    )));
    for line in span_lines(&module) {
        assert!(
            ll.contains(&format!("line: {line},")),
            "missing DILocation for line {line}\n{ll}"
        );
    }
    assert!(!ll.contains("@jb_rt_crypto_prove"));
    assert!(!ll.contains("@jb_crypto_"));
    let plain = emit_llvm(&module, Target::X86_64PcLinuxGnu).unwrap();
    assert!(!plain.contains("!DICompileUnit"));
    assert!(!plain.contains("!DILocation"));
}

#[test]
fn native_dwarf_line_table_matches_jb_source() {
    for rel in ["examples/01-hello/main.jb", "examples/06-words/main.jb"] {
        let (path, src, module) = load(rel);
        let bin = build(&path, Target::X86_64PcLinuxGnu, 0);
        let decoded = dwarf_tool(&bin, "objdump", &["--dwarf=decodedline"]);
        let raw = dwarf_tool(&bin, "readelf", &["--debug-dump=rawline"]);
        let found = jb_line_rows(&decoded);
        let expect = mapped_lines(&src, &module);
        assert!(
            found.is_superset(&expect),
            "{rel}\nexpected {expect:?}\nfound {found:?}\n{decoded}"
        );
        let cols = columns(&raw);
        for col in span_cols(&module) {
            assert!(
                cols.contains(&col),
                "{rel} missing column {col} in {cols:?}"
            );
        }
        let file_lines = src.lines().count();
        for line in &found {
            assert!(
                *line >= 1 && (*line as usize) <= file_lines,
                "{rel} dwarf line {line} is outside {}",
                path.display()
            );
        }
        for (idx, line) in src.lines().enumerate() {
            if line.contains("Say ") || line.contains("Remember ") || line.contains("Count each") {
                let n = (idx + 1) as u32;
                assert!(found.contains(&n), "{rel} missing source line {n}: {line}");
            }
        }
        assert!(
            decoded.contains("main.jb"),
            "{rel} line table has no main.jb\n{decoded}"
        );
        assert!(
            decoded.contains(path.parent().unwrap().to_str().unwrap()),
            "{rel} line table lost the source directory\n{decoded}"
        );
        let _ = fs::remove_file(&bin);
    }
}

#[test]
fn native_optimized_binary_keeps_the_say_line() {
    let (path, src, _) = load("examples/01-hello/main.jb");
    let bin = build(&path, Target::X86_64PcLinuxGnu, 2);
    let decoded = dwarf_tool(&bin, "objdump", &["--dwarf=decodedline"]);
    let say = src.lines().position(|l| l.contains("Say")).unwrap() as u32 + 1;
    let found = jb_line_rows(&decoded);
    assert!(found.contains(&say), "opt 2 dropped line {say}\n{decoded}");
    assert!(decoded.contains("main.jb"));
    let _ = fs::remove_file(&bin);
}

#[test]
fn wasm_name_section_and_source_map_match_jb_lines() {
    for target in [Target::Wasm32Wasip1, Target::Wasm32Unknown] {
        for rel in ["examples/01-hello/main.jb", "examples/06-words/main.jb"] {
            check_wasm(target, rel);
        }
    }
}

fn check_wasm(target: Target, rel: &str) {
    let (path, src, module) = load(rel);
    let wasm_path = build(&path, target, 0);
    let bytes = fs::read(&wasm_path).unwrap();
    if Command::new("wasm-validate")
        .arg(&wasm_path)
        .status()
        .is_ok()
    {
        let status = Command::new("wasm-validate")
            .arg(&wasm_path)
            .output()
            .unwrap();
        assert!(
            status.status.success(),
            "{}",
            String::from_utf8_lossy(&status.stderr)
        );
    }
    let names = wasm_func_names(&bytes);
    assert!(
        names.values().any(|n| n == "main"),
        "{rel} {target:?} names {names:?}"
    );
    assert!(
        names.values().all(|n| !n.starts_with("jb.user.")),
        "{rel} still has mangled names {names:?}"
    );
    for func in &module.funcs {
        assert!(
            names.values().any(|n| n == &func.name),
            "{rel} missing readable name {}\n{names:?}",
            func.name
        );
    }
    let url = custom_section(&bytes, "sourceMappingURL").expect("sourceMappingURL");
    let url = String::from_utf8(url).unwrap();
    let map_path = wasm_path.with_file_name(&url);
    let map = fs::read_to_string(&map_path).unwrap_or_else(|e| panic!("read {url}: {e}"));
    assert!(map.contains("\"version\": 3"), "{map}");
    assert!(map.contains("\"names\": []"), "{map}");
    let sources = json_string_array(&map, "sources");
    assert!(
        sources.iter().any(|s| s.ends_with("main.jb")),
        "{sources:?}"
    );
    let contents = json_string_array(&map, "sourcesContent");
    assert_eq!(sources.len(), contents.len());
    let hello_src = contents
        .iter()
        .find(|c| c.contains("Say") || c.contains("Remember") || c.contains("words"))
        .cloned()
        .unwrap_or_default();
    assert_eq!(hello_src, src, "sourcesContent is not the .jb file");
    let mappings = json_string_field(&map, "mappings");
    let segs = decode_segments(&mappings);
    assert!(!segs.is_empty(), "{rel} empty mappings");
    let file_lines: Vec<&str> = src.lines().collect();
    let mut seen_lines = BTreeSet::new();
    let code = code_range(&bytes);
    for (off, src_i, line0, col0) in &segs {
        assert!(
            *off >= code.0 as i64 && *off < code.1 as i64,
            "{rel} offset {off} outside code section {code:?}"
        );
        assert!(*src_i >= 0 && (*src_i as usize) < sources.len());
        assert!(sources[*src_i as usize].ends_with(".jb"));
        let line = (line0 + 1) as u32;
        assert!(
            line >= 1 && (line as usize) <= file_lines.len(),
            "{rel} mapped line {line} is outside the .jb file"
        );
        assert!(*col0 >= 0);
        seen_lines.insert(line);
        let text = file_lines[(line - 1) as usize];
        assert_eq!(
            contents[*src_i as usize]
                .lines()
                .nth((line - 1) as usize)
                .unwrap(),
            text
        );
    }
    let bodies = func_bodies(&bytes, &names);
    for func in &module.funcs {
        let body = *bodies
            .get(&func.name)
            .unwrap_or_else(|| panic!("{rel} no body for {}\n{names:?}\n{bodies:?}", func.name))
            as i64;
        let want = i64::from(debug_source_line(&src, first_line(func)));
        assert!(
            segs.iter()
                .any(|(off, _, line0, _)| *off == body && *line0 + 1 == want),
            "{rel} {} body {body} did not map to line {want}\nsegs {segs:?}",
            func.name
        );
    }
    let expect = mapped_lines(&src, &module);
    assert!(
        seen_lines.is_superset(&expect),
        "{rel} {target:?}\nmap lines {seen_lines:?}\nspan lines {expect:?}"
    );
    let _ = fs::remove_file(&wasm_path);
    let _ = fs::remove_file(&map_path);
}

fn dwarf_tool(bin: &Path, tool: &str, args: &[&str]) -> String {
    let out = Command::new(tool)
        .args(args)
        .arg(bin)
        .output()
        .unwrap_or_else(|e| panic!("{tool}: {e}"));
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success(),
        "{tool} failed\n{text}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    text
}

fn jb_line_rows(dump: &str) -> BTreeSet<u32> {
    let mut lines = BTreeSet::new();
    for row in dump.lines() {
        let t = row.trim();
        let Some(idx) = t.find(".jb") else { continue };
        let start = t[..idx]
            .rfind(|c: char| c.is_whitespace())
            .map(|i| i + 1)
            .unwrap_or(0);
        let rest = t[idx + 3..]
            .trim_start()
            .trim_start_matches(':')
            .trim_start();
        if let Some(num) = rest.split_whitespace().next() {
            if let Ok(n) = num.parse::<u32>() {
                if n > 0 && t[start..].contains(".jb") {
                    lines.insert(n);
                }
            }
        }
    }
    lines
}

fn mapped_lines(src: &str, module: &Module) -> BTreeSet<u32> {
    span_lines(module)
        .into_iter()
        .map(|line| debug_source_line(src, line))
        .collect()
}

fn columns(raw: &str) -> BTreeSet<u32> {
    let mut cols = BTreeSet::new();
    for row in raw.lines() {
        let Some(at) = row.find("Set column to ") else {
            continue;
        };
        let rest = &row[at + "Set column to ".len()..];
        if let Some(num) = rest.split_whitespace().next() {
            if let Ok(n) = num.parse::<u32>() {
                cols.insert(n);
            }
        }
    }
    cols
}

fn wasm_func_names(bytes: &[u8]) -> BTreeMap<u32, String> {
    use std::collections::BTreeMap;
    let Some(body) = custom_section(bytes, "name") else {
        return BTreeMap::new();
    };
    let mut i = 0;
    let mut names = BTreeMap::new();
    while i < body.len() {
        let id = body[i];
        i += 1;
        let (size, j) = uleb(&body, i);
        i = j + size as usize;
        if id != 1 {
            continue;
        }
        let data = &body[j..j + size as usize];
        let (count, mut p) = uleb(data, 0);
        for _ in 0..count {
            let (idx, p1) = uleb(data, p);
            let (nlen, p2) = uleb(data, p1);
            let name = String::from_utf8_lossy(&data[p2..p2 + nlen as usize]).into_owned();
            names.insert(idx as u32, name);
            p = p2 + nlen as usize;
        }
    }
    names
}

fn func_bodies(bytes: &[u8], names: &BTreeMap<u32, String>) -> BTreeMap<String, u64> {
    use std::collections::BTreeMap;
    let imports = imported_funcs(bytes);
    let (lo, hi) = code_range(bytes);
    let mut i = lo as usize;
    let (count, mut p) = uleb(bytes, i);
    i = p;
    let mut out = BTreeMap::new();
    for n in 0..count {
        let (size, next) = uleb(bytes, i);
        let index = imports + n as u32;
        if let Some(name) = names.get(&index) {
            out.insert(name.clone(), next as u64);
        }
        i = next + size as usize;
        p = i;
        if i > hi as usize {
            break;
        }
    }
    let _ = p;
    out
}

fn code_range(bytes: &[u8]) -> (u64, u64) {
    for (id, payload_at, size) in sections(bytes) {
        if id == 10 {
            return (payload_at, payload_at + size);
        }
    }
    panic!("no code section");
}

fn imported_funcs(bytes: &[u8]) -> u32 {
    for (id, at, size) in sections(bytes) {
        if id != 2 {
            continue;
        }
        let payload = &bytes[at as usize..(at + size) as usize];
        let (count, mut i) = uleb(payload, 0);
        let mut funcs = 0u32;
        for _ in 0..count {
            let (mlen, j) = uleb(payload, i);
            i = j + mlen as usize;
            let (nlen, j) = uleb(payload, i);
            i = j + nlen as usize;
            let kind = payload[i];
            i += 1;
            if kind == 0 {
                let (_, j) = uleb(payload, i);
                i = j;
                funcs += 1;
            } else if kind == 1 || kind == 2 {
                i += 1;
                let flags = payload[i - 1];
                if kind == 1 {
                    // reftype already... wait I consumed one byte as flags incorrectly
                }
                let _ = flags;
                // Re-parse properly below if this path is hit. The compiler's
                // WASI and browser modules import functions only, which this
                // loop handles. A non-function import fails the test loudly.
                panic!("non-function import in {bytes:?} at {i}");
            } else {
                panic!("import kind {kind}");
            }
        }
        return funcs;
    }
    0
}

fn custom_section(bytes: &[u8], name: &str) -> Option<Vec<u8>> {
    for (id, at, size) in sections(bytes) {
        if id != 0 {
            continue;
        }
        let payload = &bytes[at as usize..(at + size) as usize];
        let (nlen, i) = uleb(payload, 0);
        let nlen = nlen as usize;
        if &payload[i..i + nlen] == name.as_bytes() {
            return Some(payload[i + nlen..].to_vec());
        }
    }
    None
}

fn sections(bytes: &[u8]) -> Vec<(u8, u64, u64)> {
    assert_eq!(&bytes[0..4], b"\0asm");
    let mut i = 8;
    let mut out = Vec::new();
    while i < bytes.len() {
        let id = bytes[i];
        i += 1;
        let (size, j) = uleb(bytes, i);
        out.push((id, j as u64, size));
        i = j + size as usize;
    }
    out
}

fn uleb(bytes: &[u8], mut i: usize) -> (u64, usize) {
    let mut n = 0u64;
    let mut shift = 0;
    loop {
        let c = bytes[i];
        i += 1;
        n |= u64::from(c & 0x7f) << shift;
        if c & 0x80 == 0 {
            return (n, i);
        }
        shift += 7;
    }
}

fn json_string_field(json: &str, key: &str) -> String {
    let pat = format!("\"{key}\": \"");
    let start = json.find(&pat).expect(key) + pat.len();
    unescape(&json[start..])
}

fn json_string_array(json: &str, key: &str) -> Vec<String> {
    let pat = format!("\"{key}\": [");
    let start = json.find(&pat).expect(key) + pat.len();
    let rest = &json[start..];
    let end = rest.find(']').unwrap();
    let body = &rest[..end];
    let mut out = Vec::new();
    let mut i = 0;
    let b = body.as_bytes();
    while i < b.len() {
        if b[i] == b'"' {
            let (s, n) = unescape_at(&body[i + 1..]);
            out.push(s);
            i += 1 + n;
        } else {
            i += 1;
        }
    }
    out
}

fn unescape(s: &str) -> String {
    unescape_at(s).0
}

fn unescape_at(s: &str) -> (String, usize) {
    let mut out = String::new();
    let mut chars = s.chars();
    let mut used = 0;
    while let Some(c) = chars.next() {
        used += c.len_utf8();
        if c == '\\' {
            let n = chars.next().unwrap();
            used += n.len_utf8();
            out.push(match n {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                other => other,
            });
        } else if c == '"' {
            break;
        } else {
            out.push(c);
        }
    }
    (out, used)
}

fn decode_segments(s: &str) -> Vec<(i64, i64, i64, i64)> {
    let mut out = Vec::new();
    let mut col = 0i64;
    let mut src = 0i64;
    let mut line = 0i64;
    let mut ocol = 0i64;
    if s.is_empty() {
        return out;
    }
    for seg in s.split(',') {
        let vals = decode_vlq_values(seg);
        assert_eq!(vals.len(), 4, "{seg} in {s}");
        col += vals[0];
        src += vals[1];
        line += vals[2];
        ocol += vals[3];
        out.push((col, src, line, ocol));
    }
    out
}

fn decode_vlq_values(s: &str) -> Vec<i64> {
    let bytes = s.as_bytes();
    let mut i = 0;
    let mut vals = Vec::new();
    while i < bytes.len() {
        let (v, n) = decode_one(&bytes[i..]);
        vals.push(v);
        i += n;
    }
    vals
}

fn decode_one(bytes: &[u8]) -> (i64, usize) {
    let mut n = 0i64;
    let mut shift = 0;
    let mut i = 0;
    loop {
        let c = bytes[i];
        i += 1;
        let digit = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => panic!("bad vlq {}", c as char),
        };
        n |= i64::from(digit & 31) << shift;
        shift += 5;
        if digit & 32 == 0 {
            break;
        }
    }
    let value = if n & 1 == 1 { -(n >> 1) } else { n >> 1 };
    (value, i)
}

use std::collections::BTreeMap;
