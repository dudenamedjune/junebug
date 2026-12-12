//! Wasm `name` section and Source Map v3 for `.jb` sources.
//!
//! # Name section
//!
//! `wasm-ld` already writes a custom `name` section. Symbols we emit as
//! `jb.user.<fn>` are rewritten to the Junebug function name (`main`,
//! `main.lam0`, …). Imports and runtime symbols (`jb_entry`, `jb_rt_print`)
//! keep their names.
//!
//! # Source map (`<output>.wasm.map`)
//!
//! The sibling file is a Source Map Revision 3 document. A custom section
//! named `sourceMappingURL` is appended to the module. Its payload is the
//! map's file name (`prog.wasm` → `prog.wasm.map`), a relative URL.
//!
//! `mappings` is a single generated line (Wasm is not line-oriented). Segments
//! are separated by commas. Each segment is four VLQ fields, deltas from the
//! previous segment, which starts at zero:
//!
//! 1. generated column — absolute byte offset in the `.wasm` file
//! 2. source index — index into `sources`
//! 3. original line — 0-based, so `.jb` line 2 is encoded as 1
//! 4. original column — 0-based, so column 1 is encoded as 0
//!
//! There is no fifth (name) field. `names` is an empty array.
//!
//! Two kinds of offsets are recorded:
//!
//! * **Function body.** The offset of the first byte of a Junebug function's
//!   body in the Code section (the locals-count byte, immediately after that
//!   body's size LEB128). It maps to the earliest `.jb` line of that function.
//! * **DWARF row.** Clang emits `.debug_line` from the same `DILocation`s as
//!   the native build. A row's address is an offset from the start of the
//!   Code section payload; the source map stores `payload_file_offset +
//!   address`. Rows whose file does not end in `.jb` are omitted. If those
//!   addresses do not land inside the Code section, the map keeps the
//!   function-body entries only.
//!
//! `sourcesContent` holds the `.jb` text so a consumer can resolve a line
//! without opening the original path. `x_junebug` repeats this contract in
//! the JSON file.

use jb_ir::{Func, Module, Span, Term};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const FORMAT_NOTE: &str = "\
Source Map v3. mappings is one line of comma-separated segments. \
Each segment is four VLQ deltas: wasm file offset, source index, \
0-based .jb line, 0-based .jb column. \
A file offset is either the first byte of a Junebug function body \
(the locals-count byte after the body's size LEB128) or a DWARF line-table \
address plus the Code section payload's file offset. \
The name section lists Junebug functions without the jb.user. prefix. \
sourceMappingURL is the map file name.";

struct Section {
    id: u8,
    payload: Vec<u8>,
}

struct Wasm {
    sections: Vec<Section>,
}

#[derive(Debug)]
struct Row {
    addr: u64,
    file: String,
    line: u32,
    col: u32,
}

pub fn attach(path: &Path, module: &Module, source: &str) -> Result<(), String> {
    let bytes = fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let mut wasm = parse_wasm(&bytes)?;
    wasm.sections
        .retain(|s| custom_name(&s.payload).as_deref() != Some("sourceMappingURL"));
    rewrite_names(&mut wasm)?;
    let mut encoded = encode(&wasm);
    let code = code_payload_range(&encoded)?;
    let bodies = function_bodies(&encoded, code)?;
    let mut points: BTreeMap<u64, (String, u32, u32)> = BTreeMap::new();
    if let Some(line_bytes) = section_body(&wasm, ".debug_line") {
        let line_str = section_body(&wasm, ".debug_line_str").unwrap_or(b"");
        let debug_str = section_body(&wasm, ".debug_str").unwrap_or(b"");
        match parse_debug_lines(line_bytes, line_str, debug_str) {
            Ok(rows) => {
                let base = dwarf_base(&rows, code);
                for row in rows {
                    if !is_jb(&row.file) || row.line == 0 {
                        continue;
                    }
                    let off = base + row.addr;
                    if off >= code.0 && off < code.1 {
                        points.insert(off, (row.file, row.line, norm_col(row.col)));
                    }
                }
            }
            Err(err) => {
                if std::env::var_os("JB_DEBUG_MAP").is_some() {
                    eprintln!("jb-codegen: .debug_line: {err}");
                }
            }
        }
    }
    let funcs = junebug_locs(module);
    for body in &bodies {
        let Some(name) = junebug_name(&body.name) else {
            continue;
        };
        let Some(loc) = funcs.get(name) else {
            continue;
        };
        points.insert(body.offset, (loc.file.clone(), loc.line, loc.col));
    }
    let map_name = match path.file_name().and_then(|s| s.to_str()) {
        Some(name) => format!("{name}.map"),
        None => return Err("wasm output path has no file name".into()),
    };
    let json = render_map(
        path.file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("module.wasm"),
        module,
        source,
        &points,
    );
    let map_path = path.with_file_name(&map_name);
    if let Some(parent) = map_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    fs::write(&map_path, json).map_err(|e| format!("write {}: {e}", map_path.display()))?;
    append_custom(&mut encoded, "sourceMappingURL", map_name.as_bytes());
    fs::write(path, &encoded).map_err(|e| format!("write {}: {e}", path.display()))?;
    Ok(())
}

struct FuncLoc {
    file: String,
    line: u32,
    col: u32,
}

fn junebug_locs(module: &Module) -> BTreeMap<String, FuncLoc> {
    let mut out = BTreeMap::new();
    for func in &module.funcs {
        let (file, line, col) = first_loc(module, func);
        out.insert(func.name.clone(), FuncLoc { file, line, col });
    }
    out
}

fn first_loc(module: &Module, func: &Func) -> (String, u32, u32) {
    let mut best: Option<Span> = None;
    for block in &func.blocks {
        for inst in &block.insts {
            best = earlier(best, &inst.span);
        }
        if let Term::Panic { span, .. } = &block.term {
            best = earlier(best, span);
        }
    }
    best = earlier(best, &func.span);
    let span = best.unwrap_or_else(|| func.span.clone());
    let file = if span.file.is_empty() {
        module.name.clone()
    } else {
        span.file.clone()
    };
    let line = if span.line == 0 { 1 } else { span.line };
    (file, line, norm_col(span.col))
}

fn earlier(best: Option<Span>, span: &Span) -> Option<Span> {
    if span.line == 0 {
        return best;
    }
    let replace = match &best {
        None => true,
        Some(cur) => {
            span.line < cur.line
                || (span.line == cur.line && norm_col(span.col) < norm_col(cur.col))
        }
    };
    if replace {
        Some(span.clone())
    } else {
        best
    }
}

fn norm_col(col: u32) -> u32 {
    if col == 0 {
        1
    } else {
        col
    }
}

fn junebug_name(symbol: &str) -> Option<&str> {
    let name = symbol.strip_prefix("jb.user.").unwrap_or(symbol);
    if name.is_empty() || name.starts_with("jb_") {
        None
    } else {
        Some(name)
    }
}

fn is_jb(path: &str) -> bool {
    Path::new(path).extension().and_then(|e| e.to_str()) == Some("jb")
}

struct Body {
    offset: u64,
    name: String,
}

fn function_bodies(bytes: &[u8], code: (u64, u64)) -> Result<Vec<Body>, String> {
    let import_funcs = count_imported_funcs(bytes)?;
    let names = function_names(bytes)?;
    let mut i = code.0 as usize;
    let end = code.1 as usize;
    let (count, mut p) = read_uleb(bytes, i)?;
    i = p;
    let mut bodies = Vec::new();
    for n in 0..count {
        let (size, next) = read_uleb(bytes, i)?;
        p = next;
        let size = size as usize;
        if p + size > end {
            return Err("code body truncated".into());
        }
        let index = import_funcs + n as u32;
        let name = names.get(&index).cloned().unwrap_or_default();
        bodies.push(Body {
            offset: p as u64,
            name,
        });
        i = p + size;
    }
    Ok(bodies)
}

fn function_names(bytes: &[u8]) -> Result<BTreeMap<u32, String>, String> {
    let Some(payload) = find_custom(bytes, "name")? else {
        return Ok(BTreeMap::new());
    };
    let mut map = BTreeMap::new();
    for (id, data) in parse_subsections(payload)? {
        if id == 1 {
            map = parse_func_names(&data)?;
        }
    }
    Ok(map)
}

fn dwarf_base(rows: &[Row], code: (u64, u64)) -> u64 {
    let jb: Vec<&Row> = rows
        .iter()
        .filter(|r| is_jb(&r.file) && r.line > 0)
        .collect();
    if jb.is_empty() {
        return code.0;
    }
    let inside = |base: u64| {
        jb.iter()
            .any(|r| base + r.addr >= code.0 && base + r.addr < code.1)
    };
    if inside(code.0) {
        code.0
    } else if inside(0) {
        0
    } else {
        code.0
    }
}

fn render_map(
    file_name: &str,
    module: &Module,
    source: &str,
    points: &BTreeMap<u64, (String, u32, u32)>,
) -> String {
    let mut sources: Vec<String> = Vec::new();
    let mut mappings = String::new();
    let mut prev_col = 0i64;
    let mut prev_src = 0i64;
    let mut prev_line = 0i64;
    let mut prev_ocol = 0i64;
    let mut first = true;
    for (offset, (path, line, col)) in points {
        let src = match sources.iter().position(|s| s == path) {
            Some(i) => i,
            None => {
                sources.push(path.clone());
                sources.len() - 1
            }
        };
        let line0 = i64::from(line.saturating_sub(1));
        let col0 = i64::from(col.saturating_sub(1));
        let seg = format!(
            "{}{}{}{}",
            vlq(*offset as i64 - prev_col),
            vlq(src as i64 - prev_src),
            vlq(line0 - prev_line),
            vlq(col0 - prev_ocol),
        );
        if !first {
            mappings.push(',');
        }
        first = false;
        mappings.push_str(&seg);
        prev_col = *offset as i64;
        prev_src = src as i64;
        prev_line = line0;
        prev_ocol = col0;
    }
    let mut contents = String::from("[");
    for (i, path) in sources.iter().enumerate() {
        if i > 0 {
            contents.push(',');
        }
        contents.push_str(&json_str(&content_for(path, &module.name, source)));
    }
    contents.push(']');
    let mut srcs = String::from("[");
    for (i, path) in sources.iter().enumerate() {
        if i > 0 {
            srcs.push(',');
        }
        srcs.push_str(&json_str(path));
    }
    srcs.push(']');
    format!(
        "{{\n  \"version\": 3,\n  \"file\": {},\n  \"sources\": {},\n  \"sourcesContent\": {},\n  \"names\": [],\n  \"mappings\": {},\n  \"x_junebug\": {}\n}}\n",
        json_str(file_name),
        srcs,
        contents,
        json_str(&mappings),
        json_str(FORMAT_NOTE),
    )
}

fn content_for(path: &str, module_name: &str, source: &str) -> String {
    let same =
        path == module_name || Path::new(path).file_name() == Path::new(module_name).file_name();
    if same {
        source.to_string()
    } else {
        String::new()
    }
}

fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn vlq(value: i64) -> String {
    let mut n = if value < 0 {
        ((-value) << 1) | 1
    } else {
        value << 1
    };
    let mut out = String::new();
    loop {
        let mut digit = (n & 31) as usize;
        n >>= 5;
        if n != 0 {
            digit |= 32;
        }
        out.push(B64[digit] as char);
        if n == 0 {
            break;
        }
    }
    out
}

const B64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn rewrite_names(wasm: &mut Wasm) -> Result<(), String> {
    for section in &mut wasm.sections {
        if section.id != 0 || custom_name(&section.payload).as_deref() != Some("name") {
            continue;
        }
        let body = custom_body(&section.payload)?;
        let mut subs = parse_subsections(body)?;
        for (id, data) in &mut subs {
            if *id != 1 {
                continue;
            }
            let map = parse_func_names(data)?;
            let mut renamed = BTreeMap::new();
            for (idx, name) in map {
                let name = name.strip_prefix("jb.user.").unwrap_or(&name).to_string();
                renamed.insert(idx, name);
            }
            *data = encode_func_names(&renamed);
        }
        section.payload = custom_payload("name", &encode_subsections(&subs));
    }
    Ok(())
}

fn encode_func_names(map: &BTreeMap<u32, String>) -> Vec<u8> {
    let mut out = Vec::new();
    write_uleb(&mut out, map.len() as u64);
    for (idx, name) in map {
        write_uleb(&mut out, u64::from(*idx));
        let bytes = name.as_bytes();
        write_uleb(&mut out, bytes.len() as u64);
        out.extend_from_slice(bytes);
    }
    out
}

fn encode_subsections(subs: &[(u8, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (id, data) in subs {
        out.push(*id);
        write_uleb(&mut out, data.len() as u64);
        out.extend_from_slice(data);
    }
    out
}

fn parse_func_names(data: &[u8]) -> Result<BTreeMap<u32, String>, String> {
    let (count, mut i) = read_uleb(data, 0)?;
    let mut map = BTreeMap::new();
    for _ in 0..count {
        let (idx, j) = read_uleb(data, i)?;
        let (nlen, j) = read_uleb(data, j)?;
        let nlen = nlen as usize;
        if j + nlen > data.len() {
            return Err("function name truncated".into());
        }
        let name = String::from_utf8_lossy(&data[j..j + nlen]).into_owned();
        map.insert(idx as u32, name);
        i = j + nlen;
    }
    Ok(map)
}

fn parse_subsections(body: &[u8]) -> Result<Vec<(u8, Vec<u8>)>, String> {
    let mut i = 0;
    let mut out = Vec::new();
    while i < body.len() {
        let id = body[i];
        i += 1;
        let (size, j) = read_uleb(body, i)?;
        i = j;
        let size = size as usize;
        if i + size > body.len() {
            return Err("name subsection truncated".into());
        }
        out.push((id, body[i..i + size].to_vec()));
        i += size;
    }
    Ok(out)
}

fn section_body<'a>(wasm: &'a Wasm, name: &str) -> Option<&'a [u8]> {
    for section in &wasm.sections {
        if section.id == 0 && custom_name(&section.payload).as_deref() == Some(name) {
            return custom_body(&section.payload).ok();
        }
    }
    None
}

fn find_custom<'a>(bytes: &'a [u8], name: &str) -> Result<Option<&'a [u8]>, String> {
    let mut i = 8;
    while i < bytes.len() {
        let id = bytes[i];
        i += 1;
        let (size, j) = read_uleb(bytes, i)?;
        i = j;
        let size = size as usize;
        if i + size > bytes.len() {
            return Err("section truncated".into());
        }
        let payload = &bytes[i..i + size];
        i += size;
        if id == 0 && custom_name(payload).as_deref() == Some(name) {
            return Ok(Some(custom_body(payload)?));
        }
    }
    Ok(None)
}

fn code_payload_range(bytes: &[u8]) -> Result<(u64, u64), String> {
    let mut i = 8;
    while i < bytes.len() {
        let id = bytes[i];
        i += 1;
        let (size, j) = read_uleb(bytes, i)?;
        i = j;
        let size = size as usize;
        if i + size > bytes.len() {
            return Err("section truncated".into());
        }
        if id == 10 {
            return Ok((i as u64, (i + size) as u64));
        }
        i += size;
    }
    Err("wasm module has no code section".into())
}

fn count_imported_funcs(bytes: &[u8]) -> Result<u32, String> {
    let mut i = 8;
    while i < bytes.len() {
        let id = bytes[i];
        i += 1;
        let (size, j) = read_uleb(bytes, i)?;
        i = j;
        let size = size as usize;
        if i + size > bytes.len() {
            return Err("section truncated".into());
        }
        let payload = &bytes[i..i + size];
        i += size;
        if id == 2 {
            return count_func_imports(payload);
        }
        if id == 10 {
            break;
        }
    }
    Ok(0)
}

fn count_func_imports(payload: &[u8]) -> Result<u32, String> {
    let (count, mut i) = read_uleb(payload, 0)?;
    let mut funcs = 0u32;
    for _ in 0..count {
        let (mlen, j) = read_uleb(payload, i)?;
        i = j + mlen as usize;
        let (nlen, j) = read_uleb(payload, i)?;
        i = j + nlen as usize;
        if i >= payload.len() {
            return Err("import truncated".into());
        }
        let kind = payload[i];
        i += 1;
        match kind {
            0 => {
                let (_, j) = read_uleb(payload, i)?;
                i = j;
                funcs += 1;
            }
            1 => {
                if i >= payload.len() {
                    return Err("table import truncated".into());
                }
                i += 1;
                i = skip_limits(payload, i)?;
            }
            2 => {
                i = skip_limits(payload, i)?;
            }
            3 => {
                if i + 2 > payload.len() {
                    return Err("global import truncated".into());
                }
                i += 2;
            }
            other => return Err(format!("unknown import kind {other}")),
        }
    }
    Ok(funcs)
}

fn skip_limits(payload: &[u8], i: usize) -> Result<usize, String> {
    if i >= payload.len() {
        return Err("limits truncated".into());
    }
    let flags = payload[i];
    let (_, mut j) = read_uleb(payload, i + 1)?;
    if flags & 0x01 != 0 {
        let (_, k) = read_uleb(payload, j)?;
        j = k;
    }
    Ok(j)
}

fn parse_wasm(bytes: &[u8]) -> Result<Wasm, String> {
    if bytes.len() < 8 || &bytes[0..4] != b"\0asm" {
        return Err("not a wasm module".into());
    }
    let mut i = 8;
    let mut sections = Vec::new();
    while i < bytes.len() {
        let id = bytes[i];
        i += 1;
        let (size, j) = read_uleb(bytes, i)?;
        i = j;
        let size = size as usize;
        if i + size > bytes.len() {
            return Err("section truncated".into());
        }
        sections.push(Section {
            id,
            payload: bytes[i..i + size].to_vec(),
        });
        i += size;
    }
    Ok(Wasm { sections })
}

fn encode(wasm: &Wasm) -> Vec<u8> {
    let mut out = b"\0asm\x01\0\0\0".to_vec();
    for section in &wasm.sections {
        out.push(section.id);
        write_uleb(&mut out, section.payload.len() as u64);
        out.extend_from_slice(&section.payload);
    }
    out
}

fn append_custom(bytes: &mut Vec<u8>, name: &str, content: &[u8]) {
    let payload = custom_payload(name, content);
    bytes.push(0);
    write_uleb(bytes, payload.len() as u64);
    bytes.extend_from_slice(&payload);
}

fn custom_payload(name: &str, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    write_uleb(&mut out, name.len() as u64);
    out.extend_from_slice(name.as_bytes());
    out.extend_from_slice(body);
    out
}

fn custom_name(payload: &[u8]) -> Option<String> {
    let (nlen, i) = read_uleb(payload, 0).ok()?;
    let nlen = nlen as usize;
    if i + nlen > payload.len() {
        return None;
    }
    Some(String::from_utf8_lossy(&payload[i..i + nlen]).into_owned())
}

fn custom_body(payload: &[u8]) -> Result<&[u8], String> {
    let (nlen, i) = read_uleb(payload, 0)?;
    let nlen = nlen as usize;
    if i + nlen > payload.len() {
        return Err("custom section name truncated".into());
    }
    Ok(&payload[i + nlen..])
}

fn read_uleb(bytes: &[u8], mut i: usize) -> Result<(u64, usize), String> {
    let mut n = 0u64;
    let mut shift = 0;
    loop {
        if i >= bytes.len() {
            return Err("truncated leb128".into());
        }
        let c = bytes[i];
        i += 1;
        n |= u64::from(c & 0x7f) << shift;
        if c & 0x80 == 0 {
            return Ok((n, i));
        }
        shift += 7;
        if shift > 63 {
            return Err("leb128 overflow".into());
        }
    }
}

fn read_sleb(bytes: &[u8], mut i: usize) -> Result<(i64, usize), String> {
    let mut n = 0i64;
    let mut shift = 0;
    loop {
        if i >= bytes.len() {
            return Err("truncated sleb128".into());
        }
        let c = bytes[i];
        i += 1;
        n |= i64::from(c & 0x7f) << shift;
        shift += 7;
        if c & 0x80 == 0 {
            if shift < 64 && c & 0x40 != 0 {
                n |= !0i64 << shift;
            }
            return Ok((n, i));
        }
        if shift > 63 {
            return Err("sleb128 overflow".into());
        }
    }
}

fn write_uleb(out: &mut Vec<u8>, mut n: u64) {
    loop {
        let mut b = (n & 0x7f) as u8;
        n >>= 7;
        if n != 0 {
            b |= 0x80;
        }
        out.push(b);
        if n == 0 {
            break;
        }
    }
}

fn parse_debug_lines(line: &[u8], line_str: &[u8], debug_str: &[u8]) -> Result<Vec<Row>, String> {
    let mut i = 0;
    let mut rows = Vec::new();
    while i + 4 <= line.len() {
        let unit_len = u32::from_le_bytes(line[i..i + 4].try_into().unwrap());
        if unit_len == 0xffff_ffff {
            return Err("DWARF64 line table is not supported".into());
        }
        let unit_end = i + 4 + unit_len as usize;
        if unit_end > line.len() {
            return Err("debug_line unit truncated".into());
        }
        rows.extend(parse_line_unit(&line[i..unit_end], line_str, debug_str)?);
        i = unit_end;
    }
    Ok(rows)
}

fn parse_line_unit(unit: &[u8], line_str: &[u8], debug_str: &[u8]) -> Result<Vec<Row>, String> {
    if unit.len() < 12 {
        return Err("debug_line unit is short".into());
    }
    let mut p = 4;
    let version = u16::from_le_bytes(unit[p..p + 2].try_into().unwrap());
    p += 2;
    let addr_size = if version >= 5 {
        let size = unit[p];
        p += 1;
        let _seg = unit[p];
        p += 1;
        size
    } else {
        4
    };
    if version != 4 && version != 5 {
        return Err(format!("DWARF line version {version} is not supported"));
    }
    let header_len = u32::from_le_bytes(unit[p..p + 4].try_into().unwrap()) as usize;
    p += 4;
    let header_end = p + header_len;
    if header_end > unit.len() {
        return Err("debug_line header truncated".into());
    }
    let min_inst = unit[p];
    p += 1;
    let _max_ops = unit[p];
    p += 1;
    let default_stmt = unit[p] != 0;
    p += 1;
    let line_base = unit[p] as i8 as i64;
    p += 1;
    let line_range = unit[p] as u64;
    p += 1;
    let opcode_base = unit[p] as usize;
    p += 1;
    if opcode_base == 0 || p + opcode_base - 1 > header_end {
        return Err("opcode base past the line header".into());
    }
    let mut std_len = vec![0u8; opcode_base];
    for op in 1..opcode_base {
        std_len[op] = unit[p];
        p += 1;
    }
    let (files, p) = if version >= 5 {
        read_v5_files(unit, p, line_str, debug_str)?
    } else {
        read_v4_files(unit, p)?
    };
    if p > header_end {
        return Err("file table ran past the line header".into());
    }
    let mut state = LineState {
        addr: 0,
        file: 1,
        line: 1,
        col: 0,
        is_stmt: default_stmt,
    };
    let mut rows = Vec::new();
    let mut pc = header_end;
    let end = unit.len();
    while pc < end {
        let op = unit[pc];
        pc += 1;
        if op == 0 {
            let (len, next) = read_uleb(unit, pc)?;
            pc = next;
            let ext_end = pc + len as usize;
            if ext_end > end {
                return Err("extended opcode truncated".into());
            }
            if len == 0 {
                continue;
            }
            let sub = unit[pc];
            match sub {
                1 => {
                    state = LineState {
                        addr: 0,
                        file: 1,
                        line: 1,
                        col: 0,
                        is_stmt: default_stmt,
                    };
                }
                2 => {
                    let start = pc + 1;
                    let nbytes = addr_size as usize;
                    if start + nbytes > ext_end {
                        return Err("set_address truncated".into());
                    }
                    let mut addr = 0u64;
                    for b in 0..nbytes {
                        addr |= u64::from(unit[start + b]) << (8 * b);
                    }
                    state.addr = addr;
                }
                _ => {}
            }
            pc = ext_end;
            continue;
        }
        if op < opcode_base as u8 {
            match op {
                1 => rows.push(emit_row(&state, &files)),
                2 => {
                    let (adv, next) = read_uleb(unit, pc)?;
                    pc = next;
                    state.addr += adv * u64::from(min_inst);
                }
                3 => {
                    let (adv, next) = read_sleb(unit, pc)?;
                    pc = next;
                    state.line += adv;
                }
                4 => {
                    let (file, next) = read_uleb(unit, pc)?;
                    pc = next;
                    state.file = file;
                }
                5 => {
                    let (col, next) = read_uleb(unit, pc)?;
                    pc = next;
                    state.col = col;
                }
                6 => state.is_stmt = !state.is_stmt,
                8 => {
                    let adjusted = 255u64.saturating_sub(opcode_base as u64);
                    state.addr += (adjusted / line_range.max(1)) * u64::from(min_inst);
                }
                9 => {
                    if pc + 2 > end {
                        return Err("fixed_advance_pc truncated".into());
                    }
                    let adv = u16::from_le_bytes(unit[pc..pc + 2].try_into().unwrap());
                    pc += 2;
                    state.addr += u64::from(adv);
                }
                _ => {
                    let n = std_len.get(op as usize).copied().unwrap_or(0);
                    for _ in 0..n {
                        let (_, next) = read_uleb(unit, pc)?;
                        pc = next;
                    }
                }
            }
            continue;
        }
        let adjusted = u64::from(op) - opcode_base as u64;
        let range = line_range.max(1);
        state.addr += (adjusted / range) * u64::from(min_inst);
        state.line += line_base + (adjusted % range) as i64;
        rows.push(emit_row(&state, &files));
    }
    Ok(rows)
}

struct LineState {
    addr: u64,
    file: u64,
    line: i64,
    col: u64,
    #[allow(dead_code)]
    is_stmt: bool,
}

fn emit_row(state: &LineState, files: &[String]) -> Row {
    let file = files.get(state.file as usize).cloned().unwrap_or_default();
    let line = if state.line <= 0 {
        0
    } else {
        state.line as u32
    };
    let col = if state.col > u64::from(u32::MAX) {
        u32::MAX
    } else {
        state.col as u32
    };
    Row {
        addr: state.addr,
        file,
        line,
        col,
    }
}

fn read_v5_files(
    unit: &[u8],
    mut p: usize,
    line_str: &[u8],
    debug_str: &[u8],
) -> Result<(Vec<String>, usize), String> {
    let (dir_fmt, p1) = read_formats(unit, p)?;
    p = p1;
    let (dir_count, p1) = read_uleb(unit, p)?;
    p = p1;
    let mut dirs = Vec::new();
    for _ in 0..dir_count {
        let (entry, p1) = read_entry(unit, p, &dir_fmt, line_str, debug_str)?;
        p = p1;
        dirs.push(entry);
    }
    let (file_fmt, p1) = read_formats(unit, p)?;
    p = p1;
    let (file_count, p1) = read_uleb(unit, p)?;
    p = p1;
    let mut files = Vec::new();
    for _ in 0..file_count {
        let (entry, p1) = read_entry(unit, p, &file_fmt, line_str, debug_str)?;
        p = p1;
        let dir = dirs
            .get(entry.dir as usize)
            .map(|d| d.path.as_str())
            .unwrap_or("");
        files.push(join_path(dir, &entry.path));
    }
    Ok((files, p))
}

fn read_v4_files(unit: &[u8], mut p: usize) -> Result<(Vec<String>, usize), String> {
    let mut dirs = vec![String::new()];
    loop {
        if p >= unit.len() {
            return Err("directory table truncated".into());
        }
        let end = unit[p..]
            .iter()
            .position(|b| *b == 0)
            .ok_or("directory string")?;
        let s = String::from_utf8_lossy(&unit[p..p + end]).into_owned();
        p += end + 1;
        if s.is_empty() {
            break;
        }
        dirs.push(s);
    }
    let mut files = vec![String::new()];
    loop {
        if p >= unit.len() {
            return Err("file table truncated".into());
        }
        let end = unit[p..]
            .iter()
            .position(|b| *b == 0)
            .ok_or("file string")?;
        let name = String::from_utf8_lossy(&unit[p..p + end]).into_owned();
        p += end + 1;
        if name.is_empty() {
            break;
        }
        let (dir, p1) = read_uleb(unit, p)?;
        let (_, p1) = read_uleb(unit, p1)?;
        let (_, p1) = read_uleb(unit, p1)?;
        p = p1;
        let directory = dirs.get(dir as usize).map(String::as_str).unwrap_or("");
        files.push(join_path(directory, &name));
    }
    Ok((files, p))
}

struct Entry {
    path: String,
    dir: u64,
}

fn read_formats(unit: &[u8], p: usize) -> Result<(Vec<(u64, u64)>, usize), String> {
    if p >= unit.len() {
        return Err("format count missing".into());
    }
    let count = unit[p] as usize;
    let mut p = p + 1;
    let mut fmt = Vec::new();
    for _ in 0..count {
        let (ct, p1) = read_uleb(unit, p)?;
        let (form, p1) = read_uleb(unit, p1)?;
        p = p1;
        fmt.push((ct, form));
    }
    Ok((fmt, p))
}

fn read_entry(
    unit: &[u8],
    mut p: usize,
    fmt: &[(u64, u64)],
    line_str: &[u8],
    debug_str: &[u8],
) -> Result<(Entry, usize), String> {
    let mut entry = Entry {
        path: String::new(),
        dir: 0,
    };
    for &(ct, form) in fmt {
        let (value, text, p1) = read_form(unit, p, form, line_str, debug_str)?;
        p = p1;
        if ct == 1 {
            entry.path = text;
        } else if ct == 2 {
            entry.dir = value;
        }
    }
    Ok((entry, p))
}

fn read_form(
    unit: &[u8],
    p: usize,
    form: u64,
    line_str: &[u8],
    debug_str: &[u8],
) -> Result<(u64, String, usize), String> {
    match form {
        0x08 => {
            let end = unit[p..]
                .iter()
                .position(|b| *b == 0)
                .ok_or("unterminated dwarf string")?;
            let text = String::from_utf8_lossy(&unit[p..p + end]).into_owned();
            Ok((0, text, p + end + 1))
        }
        0x0e => {
            let (off, text, n) = read_offset_str(unit, p, debug_str)?;
            Ok((off, text, n))
        }
        0x1f => {
            let (off, text, n) = read_offset_str(unit, p, line_str)?;
            Ok((off, text, n))
        }
        0x0f => {
            let (n, i) = read_uleb(unit, p)?;
            Ok((n, String::new(), i))
        }
        0x0b | 0x0c => {
            if p >= unit.len() {
                return Err("form data1 truncated".into());
            }
            Ok((u64::from(unit[p]), String::new(), p + 1))
        }
        0x05 => {
            if p + 2 > unit.len() {
                return Err("form data2 truncated".into());
            }
            let n = u64::from(u16::from_le_bytes(unit[p..p + 2].try_into().unwrap()));
            Ok((n, String::new(), p + 2))
        }
        0x06 => {
            if p + 4 > unit.len() {
                return Err("form data4 truncated".into());
            }
            let n = u64::from(u32::from_le_bytes(unit[p..p + 4].try_into().unwrap()));
            Ok((n, String::new(), p + 4))
        }
        0x07 => {
            if p + 8 > unit.len() {
                return Err("form data8 truncated".into());
            }
            let n = u64::from_le_bytes(unit[p..p + 8].try_into().unwrap());
            Ok((n, String::new(), p + 8))
        }
        other => Err(format!("unsupported DWARF form {other:#x}")),
    }
}

fn read_offset_str(unit: &[u8], p: usize, strings: &[u8]) -> Result<(u64, String, usize), String> {
    if p + 4 > unit.len() {
        return Err("string offset truncated".into());
    }
    let off = u32::from_le_bytes(unit[p..p + 4].try_into().unwrap()) as usize;
    if off > strings.len() {
        return Err("string offset past the string section".into());
    }
    let end = strings[off..]
        .iter()
        .position(|b| *b == 0)
        .map(|n| off + n)
        .unwrap_or(strings.len());
    let text = String::from_utf8_lossy(&strings[off..end]).into_owned();
    Ok((off as u64, text, p + 4))
}

fn join_path(dir: &str, file: &str) -> String {
    if file.starts_with('/') || dir.is_empty() || dir == "." {
        file.to_string()
    } else {
        format!("{}/{}", dir.trim_end_matches('/'), file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jb_ir::{Block, Func, Inst, Op, Span, Term, Ty, Value};
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn vlq_roundtrip_matches_the_spec_digits() {
        assert_eq!(vlq(0), "A");
        assert_eq!(vlq(1), "C");
        assert_eq!(vlq(-1), "D");
        assert_eq!(decode_vlq_all(&vlq(16)), vec![16]);
        assert_eq!(decode_vlq_all("AAAA"), vec![0, 0, 0, 0]);
    }

    #[test]
    fn dwarf_line_fixture_maps_main_jb() {
        let line = hex("430000000500040025000000010101fb0e0d00010101010000000100000101011f010000000002011f020f011700000000040005010a0005020500000013050506e40204000101");
        let line_str = b"/tmp/examples/01-hello\0main.jb\0";
        let rows = parse_debug_lines(&line, line_str, b"").unwrap();
        let jb: Vec<_> = rows.iter().filter(|r| r.file.ends_with(".jb")).collect();
        assert!(jb.len() >= 2, "{rows:?}");
        assert_eq!(jb[0].file, "/tmp/examples/01-hello/main.jb");
        assert_eq!(jb[0].line, 2);
        assert_eq!(jb[0].col, 1);
        assert_eq!(jb[0].addr, 5);
        assert_eq!(jb[1].line, 2);
        assert_eq!(jb[1].col, 5);
        assert_eq!(jb[1].addr, 20);
    }

    #[test]
    fn attach_rewrites_names_and_writes_a_v3_map() {
        let wasm = sample_wasm();
        let n = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("jb-map-{n}.wasm"));
        fs::write(&path, &wasm).unwrap();
        let module = main_module("examples/01-hello/main.jb", 2);
        let source = "-- the smallest program\nSay \"hello, world\".\n";
        attach(&path, &module, source).unwrap();
        let out = fs::read(&path).unwrap();
        let names = function_names(&out).unwrap();
        assert!(names.values().any(|n| n == "main"), "{names:?}");
        assert!(
            names.values().all(|n| !n.starts_with("jb.user.")),
            "{names:?}"
        );
        let url = find_custom(&out, "sourceMappingURL").unwrap().unwrap();
        let map_name = path.file_name().unwrap().to_string_lossy();
        let expect = format!("{map_name}.map");
        assert_eq!(std::str::from_utf8(url).unwrap(), expect);
        let map = fs::read_to_string(path.with_file_name(&expect)).unwrap();
        assert!(map.contains("\"version\": 3"));
        assert!(map.contains("examples/01-hello/main.jb"));
        assert!(map.contains("Say \\\"hello, world\\\"."));
        let mappings = json_string_field(&map, "mappings");
        let segs = decode_segments(&mappings);
        assert!(!segs.is_empty(), "{mappings}");
        let (col, src, line, ocol) = segs[0];
        assert_eq!(src, 0);
        assert_eq!(line, 1, "0-based line for .jb line 2");
        assert_eq!(ocol, 0, "0-based column for column 1");
        let code = code_payload_range(&out).unwrap();
        assert!(
            col >= code.0 as i64 && col < code.1 as i64,
            "offset {col} not in code {code:?}"
        );
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_file_name(&expect));
    }

    fn main_module(file: &str, line: u32) -> Module {
        Module {
            name: file.into(),
            adapters: vec![],
            types: vec![],
            funcs: vec![Func {
                name: "main".into(),
                type_params: vec![],
                params: vec![],
                ret: Ty::Nothing,
                value_tys: vec![Ty::Nothing],
                blocks: vec![Block {
                    params: vec![],
                    insts: vec![Inst {
                        dst: Value(0),
                        op: Op::ConstNothing,
                        args: vec![],
                        span: Span::new(file, line),
                    }],
                    term: Term::Return(Value(0)),
                }],
                span: Span::new(file, line),
            }],
        }
    }

    fn sample_wasm() -> Vec<u8> {
        let mut import = Vec::new();
        write_uleb(&mut import, 1);
        write_name(&mut import, "env");
        write_name(&mut import, "jb_print");
        import.push(0);
        write_uleb(&mut import, 0);
        let mut funcs = Vec::new();
        write_uleb(&mut funcs, 1);
        write_uleb(&mut funcs, 0);
        let mut code = Vec::new();
        write_uleb(&mut code, 1);
        write_uleb(&mut code, 2);
        code.extend_from_slice(&[0x00, 0x0b]);
        let mut names = BTreeMap::new();
        names.insert(0, "jb_print".into());
        names.insert(1, "jb.user.main".into());
        let func_names = encode_func_names(&names);
        let mut name_body = Vec::new();
        name_body.push(1);
        write_uleb(&mut name_body, func_names.len() as u64);
        name_body.extend_from_slice(&func_names);
        let mut wasm = Wasm {
            sections: vec![
                Section {
                    id: 2,
                    payload: import,
                },
                Section {
                    id: 3,
                    payload: funcs,
                },
                Section {
                    id: 10,
                    payload: code,
                },
                Section {
                    id: 0,
                    payload: custom_payload("name", &name_body),
                },
            ],
        };
        let _ = &mut wasm;
        encode(&wasm)
    }

    fn write_name(out: &mut Vec<u8>, name: &str) {
        write_uleb(out, name.len() as u64);
        out.extend_from_slice(name.as_bytes());
    }

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    fn decode_vlq_all(s: &str) -> Vec<i64> {
        let bytes = s.as_bytes();
        let mut i = 0;
        let mut vals = Vec::new();
        while i < bytes.len() {
            if bytes[i] == b',' || bytes[i] == b';' {
                i += 1;
                continue;
            }
            let (v, n) = decode_one(&bytes[i..]);
            vals.push(v);
            i += n;
        }
        vals
    }

    fn decode_segments(s: &str) -> Vec<(i64, i64, i64, i64)> {
        let mut out = Vec::new();
        let mut col = 0i64;
        let mut src = 0i64;
        let mut line = 0i64;
        let mut ocol = 0i64;
        for seg in s.split(',') {
            if seg.is_empty() {
                continue;
            }
            let vals = decode_vlq_all(seg);
            assert_eq!(vals.len(), 4, "{seg}");
            col += vals[0];
            src += vals[1];
            line += vals[2];
            ocol += vals[3];
            out.push((col, src, line, ocol));
        }
        out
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
                _ => panic!("bad vlq"),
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

    fn json_string_field(json: &str, key: &str) -> String {
        let pat = format!("\"{key}\": \"");
        let start = json.find(&pat).unwrap() + pat.len();
        let mut out = String::new();
        let b = json[start..].chars();
        let mut chars = b.peekable();
        while let Some(c) = chars.next() {
            if c == '\\' {
                out.push(chars.next().unwrap());
            } else if c == '"' {
                break;
            } else {
                out.push(c);
            }
        }
        out
    }
}
