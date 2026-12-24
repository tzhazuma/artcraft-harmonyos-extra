//! C ABI bridge from the OpenHarmony NAPI module to the vendored upstream PDFCraft crates
//! (storytold/pdfcraft v0.23.2): `pdfcraft-cos` (the `craft-pdf` object layer re-exported:
//! `Document::open` / `new_empty`, `Dict`/`Object`/`Stream`, `write_full`, `reachable_objects`)
//! and `pdfcraft-model` (`pages`, `Page::crop` / `display_size` / `rotation` / `view_matrix`).
//!
//! Every read (page tree, boxes, fonts, outlines, object statistics, text extraction from
//! content streams) and every write (new document, added page, save) goes through those crates;
//! the bridge only carries a small content-stream operator interpreter for text/draw previews.
//! Returned C strings are freed with `pdf_free_string`.

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex};

use pdfcraft_cos::{write_full, Dict, Document, ObjRef, Object, PdfString, SaveOptions, Stream};
use pdfcraft_model::pages;
use serde_json::{json, Value as Json};

pub const UPSTREAM_TAG: &str = "v0.23.2";
pub const UPSTREAM_COMMIT: &str = "1955e5635f37405e001a086eb00f06762d3296a7";

const CRATES: &[&str] = &["pdfcraft-cos", "pdfcraft-model", "craft-pdf"];

static DOC: Mutex<Option<DocState>> = Mutex::new(None);

struct DocState {
    name: String,
    bytes: Vec<u8>,
}

fn cstr_to_string(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

fn to_c(s: String) -> *mut c_char {
    match CString::new(s) {
        Ok(c) => c.into_raw(),
        Err(_) => CString::new("{\"ok\":false,\"error\":\"interior NUL\"}")
            .map(CString::into_raw)
            .unwrap_or(std::ptr::null_mut()),
    }
}

fn guard(f: impl FnOnce() -> Json) -> *mut c_char {
    let result = catch_unwind(AssertUnwindSafe(f))
        .unwrap_or_else(|_| json!({"ok": false, "error": "panic inside PDFCraft object layer"}));
    to_c(result.to_string())
}

fn err(msg: impl Into<String>) -> Json {
    json!({"ok": false, "error": msg.into()})
}

// ---------------------------------------------------------------------------------------------
// Content stream tokenizer + interpreter (text runs and simple geometry for the ArkUI preview)
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Tok {
    Name(String),
    Str(Vec<u8>),
    Num(f64),
    Arr(Vec<Tok>),
    Op(String),
}

fn is_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b'\x0c' | 0)
}

fn is_delim(b: u8) -> bool {
    matches!(b, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%')
}

fn parse_literal_string(data: &[u8], i: &mut usize) -> Vec<u8> {
    // *i points at '('
    let mut out = Vec::new();
    let mut depth = 0i32;
    *i += 1;
    while *i < data.len() {
        let b = data[*i];
        *i += 1;
        match b {
            b'\\' => {
                if *i >= data.len() {
                    break;
                }
                let e = data[*i];
                *i += 1;
                match e {
                    b'n' => out.push(b'\n'),
                    b'r' => out.push(b'\r'),
                    b't' => out.push(b'\t'),
                    b'b' => out.push(8),
                    b'f' => out.push(12),
                    b'(' | b')' | b'\\' => out.push(e),
                    b'0'..=b'7' => {
                        let mut v = (e - b'0') as u32;
                        for _ in 0..2 {
                            if *i < data.len() && (b'0'..=b'7').contains(&data[*i]) {
                                v = v * 8 + (data[*i] - b'0') as u32;
                                *i += 1;
                            } else {
                                break;
                            }
                        }
                        out.push((v & 0xff) as u8);
                    }
                    b'\r' => {
                        if *i < data.len() && data[*i] == b'\n' {
                            *i += 1;
                        }
                    }
                    b'\n' => {}
                    other => out.push(other),
                }
            }
            b'(' => {
                depth += 1;
                out.push(b);
            }
            b')' => {
                if depth == 0 {
                    break;
                }
                depth -= 1;
                out.push(b);
            }
            other => out.push(other),
        }
    }
    out
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn parse_hex_string(data: &[u8], i: &mut usize) -> Vec<u8> {
    *i += 1;
    let mut nibbles = Vec::new();
    while *i < data.len() && data[*i] != b'>' {
        if let Some(v) = hex_val(data[*i]) {
            nibbles.push(v);
        }
        *i += 1;
    }
    if *i < data.len() {
        *i += 1;
    }
    let mut out = Vec::new();
    for c in nibbles.chunks(2) {
        let hi = c[0];
        let lo = if c.len() > 1 { c[1] } else { 0 };
        out.push((hi << 4) | lo);
    }
    out
}

fn tokenize(data: &[u8]) -> Vec<Tok> {
    let mut toks: Vec<Tok> = Vec::new();
    let mut i = 0usize;
    let mut stack: Vec<Vec<Tok>> = Vec::new();
    while i < data.len() {
        let b = data[i];
        if is_ws(b) {
            i += 1;
            continue;
        }
        if b == b'%' {
            while i < data.len() && data[i] != b'\n' && data[i] != b'\r' {
                i += 1;
            }
            continue;
        }
        if b == b'<' {
            if i + 1 < data.len() && data[i + 1] == b'<' {
                // dictionary: skip balanced <</>>
                let mut depth = 0i32;
                while i < data.len() {
                    if i + 1 < data.len() && data[i] == b'<' && data[i + 1] == b'<' {
                        depth += 1;
                        i += 2;
                        continue;
                    }
                    if i + 1 < data.len() && data[i] == b'>' && data[i + 1] == b'>' {
                        depth -= 1;
                        i += 2;
                        if depth == 0 {
                            break;
                        }
                        continue;
                    }
                    if data[i] == b'(' {
                        let _ = parse_literal_string(data, &mut i);
                        continue;
                    }
                    i += 1;
                }
                continue;
            }
            let s = parse_hex_string(data, &mut i);
            let t = Tok::Str(s);
            match stack.last_mut() {
                Some(a) => a.push(t),
                None => toks.push(t),
            }
            continue;
        }
        if b == b'<' {
            continue;
        }
        if b == b'(' {
            let s = parse_literal_string(data, &mut i);
            let t = Tok::Str(s);
            match stack.last_mut() {
                Some(a) => a.push(t),
                None => toks.push(t),
            }
            continue;
        }
        if b == b'[' {
            stack.push(Vec::new());
            i += 1;
            continue;
        }
        if b == b']' {
            i += 1;
            if let Some(arr) = stack.pop() {
                let t = Tok::Arr(arr);
                match stack.last_mut() {
                    Some(a) => a.push(t),
                    None => toks.push(t),
                }
            }
            continue;
        }
        if b == b'/' {
            i += 1;
            let start = i;
            while i < data.len() && !is_ws(data[i]) && !is_delim(data[i]) {
                i += 1;
            }
            let name = String::from_utf8_lossy(&data[start..i]).into_owned();
            let t = Tok::Name(name);
            match stack.last_mut() {
                Some(a) => a.push(t),
                None => toks.push(t),
            }
            continue;
        }
        if b == b'+' || b == b'-' || b == b'.' || b.is_ascii_digit() {
            let start = i;
            i += 1;
            while i < data.len() && (data[i].is_ascii_digit() || data[i] == b'.' || data[i] == b'-') {
                i += 1;
            }
            let n = std::str::from_utf8(&data[start..i]).ok().and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
            let t = Tok::Num(n);
            match stack.last_mut() {
                Some(a) => a.push(t),
                None => toks.push(t),
            }
            continue;
        }
        // operator / keyword
        let start = i;
        while i < data.len() && !is_ws(data[i]) && !is_delim(data[i]) {
            i += 1;
        }
        let word = String::from_utf8_lossy(&data[start..i]).into_owned();
        if word.is_empty() {
            i += 1;
            continue;
        }
        if stack.is_empty() {
            toks.push(Tok::Op(word));
        } else {
            stack.last_mut().unwrap().push(Tok::Op(word));
        }
    }
    toks
}

fn decode_pdf_text(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == 0xFE && i + 1 < bytes.len() && bytes[i + 1] == 0xFF {
            i += 2;
            while i + 1 < bytes.len() {
                let u = ((bytes[i] as u16) << 8) | bytes[i + 1] as u16;
                if let Some(c) = char::from_u32(u as u32) {
                    out.push(c);
                }
                i += 2;
            }
            break;
        }
        // WinAnsi/Latin-1 range approximation for single-byte fonts
        if b >= 0x20 && b < 0x7f {
            out.push(b as char);
        } else if b >= 0xa0 {
            out.push(b as char);
        } else if b == b'\n' || b == b'\t' {
            out.push(' ');
        }
        i += 1;
    }
    out
}

#[derive(Clone, Debug, Default)]
struct GState {
    ctm: [f64; 6],
    fill: [f64; 3],
    stroke: [f64; 3],
    line_width: f64,
    font: String,
    font_size: f64,
    leading: f64,
}

fn mat_mul(m: [f64; 6], n: [f64; 6]) -> [f64; 6] {
    // m × n (PDF row-vector convention: apply m then n)
    [
        m[0] * n[0] + m[1] * n[2],
        m[0] * n[1] + m[1] * n[3],
        m[2] * n[0] + m[3] * n[2],
        m[2] * n[1] + m[3] * n[3],
        m[4] * n[0] + m[5] * n[2] + n[4],
        m[4] * n[1] + m[5] * n[3] + n[5],
    ]
}

fn apply(m: [f64; 6], x: f64, y: f64) -> (f64, f64) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

fn invert(m: [f64; 6]) -> Option<[f64; 6]> {
    let det = m[0] * m[3] - m[1] * m[2];
    if det.abs() < 1e-12 {
        return None;
    }
    let a = m[3] / det;
    let b = -m[1] / det;
    let c = -m[2] / det;
    let d = m[0] / det;
    Some([a, b, c, d, -(m[4] * a + m[5] * c), -(m[4] * b + m[5] * d)])
}

struct PageDraw {
    texts: Vec<Json>,
    shapes: Vec<Json>,
    plain: String,
    line_count: usize,
}

struct ToDisplay {
    inv: [f64; 6],
    disp_h: f64,
}

impl ToDisplay {
    fn pt(&self, x: f64, y: f64) -> (f64, f64) {
        let (dx, dy) = apply(self.inv, x, y);
        (dx, self.disp_h - dy)
    }
}

fn interpret(data: &[u8], td: &ToDisplay) -> PageDraw {
    let toks = tokenize(data);
    let mut gs = GState { ctm: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], fill: [0.0, 0.0, 0.0], stroke: [0.0, 0.0, 0.0], line_width: 1.0, font: String::new(), font_size: 12.0, leading: 0.0 };
    let mut stack: Vec<GState> = Vec::new();
    let mut tm = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mut tlm = tm;
    let mut operands: Vec<Tok> = Vec::new();
    let mut texts: Vec<Json> = Vec::new();
    let mut shapes: Vec<Json> = Vec::new();
    let mut plain = String::new();
    let mut line_count = 0usize;
    // current path
    let mut rects: Vec<(f64, f64, f64, f64)> = Vec::new(); // x,y,w,h in device user coords
    let mut points: Vec<(f64, f64)> = Vec::new();

    let num_arg = |ops: &[Tok], back: usize| -> f64 {
        match ops.len().checked_sub(back).and_then(|i| ops.get(i)) {
            Some(Tok::Num(n)) => *n,
            _ => 0.0,
        }
    };
    let name_arg = |ops: &[Tok], back: usize| -> String {
        match ops.len().checked_sub(back).and_then(|i| ops.get(i)) {
            Some(Tok::Name(n)) => n.clone(),
            _ => String::new(),
        }
    };

    let mut flush_rects = |gs: &GState, rects: &mut Vec<(f64, f64, f64, f64)>, fill: bool, shapes: &mut Vec<Json>| {
        for (x, y, w, h) in rects.drain(..) {
            let (p0x, p0y) = apply(gs.ctm, x, y);
            let (p1x, p1y) = apply(gs.ctm, x + w, y + h);
            let (ux, uy) = apply(gs.ctm, x + w, y);
            let (vx, vy) = apply(gs.ctm, x, y + h);
            let minx = p0x.min(p1x).min(ux).min(vx);
            let maxx = p0x.max(p1x).max(ux).max(vx);
            let miny = p0y.min(p1y).min(uy).min(vy);
            let maxy = p0y.max(p1y).max(uy).max(vy);
            let (ax, ay) = td.pt(minx, maxy);
            let (bx, by) = td.pt(maxx, miny);
            let col = if fill { gs.fill } else { gs.stroke };
            shapes.push(json!({
                "kind": if fill { "rect-fill" } else { "rect-stroke" },
                "x": ax,
                "y": ay,
                "w": (bx - ax).abs(),
                "h": (by - ay).abs(),
                "color": [col[0], col[1], col[2]],
                "line_width": gs.line_width,
            }));
        }
    };

    let mut flush_lines = |gs: &GState, points: &mut Vec<(f64, f64)>, shapes: &mut Vec<Json>| {
        for w in points.windows(2) {
            let (x1, y1) = apply(gs.ctm, w[0].0, w[0].1);
            let (x2, y2) = apply(gs.ctm, w[1].0, w[1].1);
            let (ax, ay) = td.pt(x1, y1);
            let (bx, by) = td.pt(x2, y2);
            shapes.push(json!({
                "kind": "line",
                "x": ax,
                "y": ay,
                "x2": bx,
                "y2": by,
                "color": [gs.stroke[0], gs.stroke[1], gs.stroke[2]],
                "line_width": gs.line_width,
            }));
        }
        points.clear();
    };

    for tok in toks {
        match tok {
            Tok::Op(op) => {
                match op.as_str() {
                    "q" => stack.push(gs.clone()),
                    "Q" => {
                        if let Some(s) = stack.pop() {
                            gs = s;
                        }
                    }
                    "cm" => {
                        if operands.len() >= 6 {
                            let n = operands.len();
                            let m = [
                                num_arg(&operands, n - 5),
                                num_arg(&operands, n - 4),
                                num_arg(&operands, n - 3),
                                num_arg(&operands, n - 2),
                                num_arg(&operands, n - 1),
                                num_arg(&operands, n),
                            ];
                            gs.ctm = mat_mul(m, gs.ctm);
                        }
                    }
                    "BT" => {
                        tm = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
                        tlm = tm;
                    }
                    "ET" => {}
                    "Tf" => {
                        gs.font = name_arg(&operands, 2);
                        gs.font_size = num_arg(&operands, 1);
                    }
                    "TL" => gs.leading = num_arg(&operands, 1),
                    "Tm" => {
                        if operands.len() >= 6 {
                            let n = operands.len();
                            tm = [num_arg(&operands, n - 5), num_arg(&operands, n - 4), num_arg(&operands, n - 3), num_arg(&operands, n - 2), num_arg(&operands, n - 1), num_arg(&operands, n)];
                            tlm = tm;
                        }
                    }
                    "Td" | "TD" => {
                        let tx = num_arg(&operands, 2);
                        let ty = num_arg(&operands, 1);
                        if op == "TD" {
                            gs.leading = -ty;
                        }
                        tlm = mat_mul([1.0, 0.0, 0.0, 1.0, tx, ty], tlm);
                        tm = tlm;
                    }
                    "T*" => {
                        tlm = mat_mul([1.0, 0.0, 0.0, 1.0, 0.0, -gs.leading], tlm);
                        tm = tlm;
                    }
                    "Tj" | "'" | "\"" => {
                        if op == "'" || op == "\"" {
                            tlm = mat_mul([1.0, 0.0, 0.0, 1.0, 0.0, -gs.leading], tlm);
                            tm = tlm;
                        }
                        if let Some(Tok::Str(s)) = operands.last() {
                            let text = decode_pdf_text(s);
                            if !text.trim().is_empty() {
                                let m = mat_mul(tm, gs.ctm);
                                let (ux, uy) = (m[4], m[5]);
                                let (dx, dy) = td.pt(ux, uy);
                                let scale = (m[0] * m[0] + m[1] * m[1]).sqrt().max(0.01);
                                texts.push(json!({
                                    "x": dx,
                                    "y": dy,
                                    "size": gs.font_size * scale,
                                    "font": gs.font,
                                    "text": text,
                                    "color": [gs.fill[0], gs.fill[1], gs.fill[2]],
                                }));
                                if !plain.is_empty() {
                                    plain.push('\n');
                                }
                                plain.push_str(text.trim_end());
                                line_count += 1;
                            }
                        }
                    }
                    "TJ" => {
                        if let Some(Tok::Arr(arr)) = operands.last() {
                            let mut buf: Vec<u8> = Vec::new();
                            for it in arr {
                                if let Tok::Str(s) = it {
                                    buf.extend_from_slice(s);
                                } else if let Tok::Num(n) = it {
                                    if *n < -180.0 {
                                        buf.push(b' ');
                                    }
                                }
                            }
                            let text = decode_pdf_text(&buf);
                            if !text.trim().is_empty() {
                                let m = mat_mul(tm, gs.ctm);
                                let (dx, dy) = td.pt(m[4], m[5]);
                                let scale = (m[0] * m[0] + m[1] * m[1]).sqrt().max(0.01);
                                texts.push(json!({
                                    "x": dx,
                                    "y": dy,
                                    "size": gs.font_size * scale,
                                    "font": gs.font,
                                    "text": text,
                                    "color": [gs.fill[0], gs.fill[1], gs.fill[2]],
                                }));
                                if !plain.is_empty() {
                                    plain.push('\n');
                                }
                                plain.push_str(text.trim_end());
                                line_count += 1;
                            }
                        }
                    }
                    "rg" => gs.fill = [num_arg(&operands, 3), num_arg(&operands, 2), num_arg(&operands, 1)],
                    "RG" => gs.stroke = [num_arg(&operands, 3), num_arg(&operands, 2), num_arg(&operands, 1)],
                    "g" => {
                        let g = num_arg(&operands, 1);
                        gs.fill = [g, g, g];
                    }
                    "G" => {
                        let g = num_arg(&operands, 1);
                        gs.stroke = [g, g, g];
                    }
                    "k" => {
                        let (c, m, y, k) = (num_arg(&operands, 4), num_arg(&operands, 3), num_arg(&operands, 2), num_arg(&operands, 1));
                        gs.fill = [(1.0 - c) * (1.0 - k), (1.0 - m) * (1.0 - k), (1.0 - y) * (1.0 - k)];
                    }
                    "K" => {
                        let (c, m, y, k) = (num_arg(&operands, 4), num_arg(&operands, 3), num_arg(&operands, 2), num_arg(&operands, 1));
                        gs.stroke = [(1.0 - c) * (1.0 - k), (1.0 - m) * (1.0 - k), (1.0 - y) * (1.0 - k)];
                    }
                    "w" => gs.line_width = num_arg(&operands, 1).max(0.1),
                    "re" => {
                        let x = num_arg(&operands, 4);
                        let y = num_arg(&operands, 3);
                        let w = num_arg(&operands, 2);
                        let h = num_arg(&operands, 1);
                        rects.push((x, y, w, h));
                    }
                    "m" | "l" => points.push((num_arg(&operands, 2), num_arg(&operands, 1))),
                    "h" => {
                        if let Some(first) = points.first().copied() {
                            points.push(first);
                        }
                    }
                    "S" | "s" => {
                        if op == "s" {
                            if let Some(first) = points.first().copied() {
                                points.push(first);
                            }
                        }
                        flush_lines(&gs, &mut points, &mut shapes);
                        flush_rects(&gs, &mut rects, false, &mut shapes);
                    }
                    "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" => {
                        flush_rects(&gs, &mut rects, true, &mut shapes);
                        if op.starts_with('B') || op.starts_with('b') {
                            flush_lines(&gs, &mut points, &mut shapes);
                        } else {
                            points.clear();
                        }
                    }
                    "n" => {
                        rects.clear();
                        points.clear();
                    }
                    _ => {}
                }
                operands.clear();
            }
            other => operands.push(other),
        }
    }
    PageDraw { texts, shapes, plain, line_count }
}

// ---------------------------------------------------------------------------------------------
// Document inspection through pdfcraft-cos / pdfcraft-model
// ---------------------------------------------------------------------------------------------

fn resolve_dict(doc: &Document, o: &Object) -> Option<Dict> {
    let r = doc.resolve(o);
    r.as_dict().cloned()
}

fn stream_bytes(doc: &Document, o: &Object, out: &mut Vec<u8>) {
    let r = doc.resolve(o);
    match &*r {
        Object::Stream(s) => {
            if let Ok(d) = s.decoded() {
                out.extend_from_slice(&d);
                out.push(b'\n');
            }
        }
        Object::Array(arr) => {
            for it in arr {
                stream_bytes(doc, it, out);
            }
        }
        _ => {}
    }
}

fn page_content(doc: &Document, dict: &Dict) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(c) = dict.get(b"Contents") {
        stream_bytes(doc, c, &mut out);
    }
    out
}

fn page_fonts(doc: &Document, dict: &Dict) -> Vec<Json> {
    let mut out = Vec::new();
    let Some(res) = dict.get(b"Resources") else { return out };
    let res = doc.resolve(res);
    let Some(resd) = res.as_dict() else { return out };
    let Some(font) = resd.get(b"Font") else { return out };
    let font = doc.resolve(font);
    let Some(fd) = font.as_dict() else { return out };
    for (k, v) in fd.iter() {
        let fo = doc.resolve(v);
        let Some(fdict) = fo.as_dict() else { continue };
        let s = |key: &[u8]| -> String {
            match fdict.get(key) {
                Some(Object::Name(n)) => String::from_utf8_lossy(n).into_owned(),
                _ => String::new(),
            }
        };
        out.push(json!({
            "resource": String::from_utf8_lossy(k).into_owned(),
            "subtype": s(b"Subtype"),
            "base_font": s(b"BaseFont"),
            "encoding": match fdict.get(b"Encoding") {
                Some(Object::Name(n)) => String::from_utf8_lossy(n).into_owned(),
                Some(Object::Dict(d)) => d.name(b"BaseEncoding").map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_else(|| "dictionary".into()),
                _ => String::new(),
            },
            "to_unicode": fdict.contains(b"ToUnicode"),
        }));
    }
    out
}

fn name_of(doc: &Document, d: &Dict, key: &[u8]) -> String {
    match d.get(key).map(|o| doc.resolve(o)) {
        Some(a) => match &*a {
            Object::Name(n) => String::from_utf8_lossy(n).into_owned(),
            _ => String::new(),
        },
        None => String::new(),
    }
}

fn pdf_info(doc: &Document) -> (String, String, String) {
    let mut title = String::new();
    let mut author = String::new();
    let mut producer = String::new();
    if let Some(info_ref) = doc.trailer().get(b"Info") {
        let io = doc.resolve(info_ref);
        if let Some(d) = io.as_dict() {
            let get = |k: &[u8]| -> String {
                match d.get(k).map(|o| doc.resolve(o)) {
                    Some(a) => match &*a {
                        Object::String(s) => s.to_text(),
                        _ => String::new(),
                    },
                    None => String::new(),
                }
            };
            title = get(b"Title");
            author = get(b"Author");
            producer = get(b"Producer");
        }
    }
    (title, author, producer)
}

fn outline_entries(doc: &Document, page_refs: &[ObjRef]) -> Vec<Json> {
    let mut out = Vec::new();
    let (Some(root_ref), true) = (doc.trailer().reference(b"Root"), true) else { return out };
    let cat = doc.get(root_ref);
    let Some(catd) = cat.as_dict() else { return out };
    let Some(outlines_ref) = catd.reference(b"Outlines") else { return out };
    let outlines = doc.get(outlines_ref);
    let Some(od) = outlines.as_dict() else { return out };
    let mut cur = od.reference(b"First");
    let mut guard = 0;
    while let Some(r) = cur {
        guard += 1;
        if guard > 200 {
            break;
        }
        let item = doc.get(r);
        let Some(d) = item.as_dict() else { break };
        let title = match d.get(b"Title").map(|o| doc.resolve(o)) {
            Some(a) => match &*a {
                Object::String(s) => s.to_text(),
                _ => String::new(),
            },
            None => String::new(),
        };
        let mut page: i64 = -1;
        let dest_obj = d.get(b"Dest").cloned().or_else(|| {
            d.get(b"A").map(|a| doc.resolve(a)).and_then(|a| a.as_dict().and_then(|ad| ad.get(b"D").cloned()))
        });
        if let Some(dest) = dest_obj {
            let dd = doc.resolve(&dest);
            let first = match &*dd {
                Object::Array(arr) => arr.first().cloned(),
                _ => None,
            };
            if let Some(f) = first {
                let fr = doc.resolve(&f);
                if let Object::Ref(rr) = &*fr {
                    if let Some(idx) = page_refs.iter().position(|p| p.num == rr.num) {
                        page = idx as i64;
                    }
                }
            }
        }
        out.push(json!({"title": title, "page": page, "depth": 0, "has_children": d.contains(b"First")}));
        // children first
        if let Some(child) = d.reference(b"First") {
            let mut cc = Some(child);
            let mut cg = 0;
            while let Some(cr) = cc {
                cg += 1;
                if cg > 100 {
                    break;
                }
                let ci = doc.get(cr);
                if let Some(cd) = ci.as_dict() {
                    let ctitle = match cd.get(b"Title").map(|o| doc.resolve(o)) {
                        Some(a) => match &*a {
                            Object::String(s) => s.to_text(),
                            _ => String::new(),
                        },
                        None => String::new(),
                    };
                    out.push(json!({"title": ctitle, "page": page, "depth": 1, "has_children": cd.contains(b"First")}));
                    cc = cd.reference(b"Next");
                } else {
                    break;
                }
            }
        }
        cur = d.reference(b"Next");
    }
    out
}

fn analyze(doc: &Document, bytes_len: usize, name: &str) -> Result<Json, String> {
    let page_list = pages(doc);
    let mut page_json = Vec::new();
    let mut all_text = String::new();
    let mut font_set: Vec<Json> = Vec::new();
    let mut total_text_runs = 0usize;
    let page_refs: Vec<ObjRef> = page_list.iter().map(|p| p.obj).collect();
    let mut total_draw_ops = 0usize;
    for (i, p) in page_list.iter().enumerate() {
        let crop = p.crop(doc);
        let (dw, dh) = p.display_size(doc);
        let rot = p.rotation(doc);
        let content = page_content(doc, &p.dict);
        let vm = p.view_matrix(doc);
        let inv = invert(vm).unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        let td = ToDisplay { inv, disp_h: dh };
        let pd = interpret(&content, &td);
        total_text_runs += pd.texts.len();
        total_draw_ops += pd.shapes.len();
        for f in page_fonts(doc, &p.dict) {
            let mut fj = f.clone();
            fj["page"] = json!(i);
            font_set.push(fj);
        }
        if !all_text.is_empty() {
            all_text.push('\n');
        }
        all_text.push_str(&format!("--- Page {} ---\n", i + 1));
        all_text.push_str(&pd.plain);
        page_json.push(json!({
            "index": i,
            "label": (i + 1).to_string(),
            "width": dw,
            "height": dh,
            "crop": crop,
            "rotation": rot,
            "content_bytes": content.len(),
            "text_runs": pd.texts.len(),
            "draw_ops": pd.shapes.len(),
            "text": pd.plain,
            "text_chars": pd.plain.chars().count(),
        }));
    }
    let outline = outline_entries(doc, &page_refs);
    let (title, author, producer) = pdf_info(doc);
    let reachable = pdfcraft_cos::reachable_objects(doc).map(|s| s.len()).unwrap_or(0);
    let (trailer_keys, version): (Vec<String>, String) = (
        doc.trailer().iter().map(|(k, _)| String::from_utf8_lossy(k).into_owned()).collect(),
        format!("{:?}", doc),
    );
    let _ = version;
    Ok(json!({
        "ok": true,
        "name": name,
        "bytes": bytes_len,
        "pages": page_json,
        "page_count": page_list.len(),
        "outline": outline,
        "outline_count": outline.len(),
        "fonts": font_set,
        "font_count": font_set.len(),
        "text_total_chars": all_text.chars().count(),
        "text_runs": total_text_runs,
        "draw_ops": total_draw_ops,
        "info": {"title": title, "author": author, "producer": producer},
        "objects": {"reachable": reachable, "trailer_keys": trailer_keys},
    }))
}

fn page_detail(doc: &Document, index: usize) -> Result<Json, String> {
    let page_list = pages(doc);
    let p = page_list.get(index).ok_or_else(|| format!("page {index} out of range (document has {})", page_list.len()))?;
    let (dw, dh) = p.display_size(doc);
    let rot = p.rotation(doc);
    let crop = p.crop(doc);
    let content = page_content(doc, &p.dict);
    let vm = p.view_matrix(doc);
    let inv = invert(vm).unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    let td = ToDisplay { inv, disp_h: dh };
    let pd = interpret(&content, &td);
    Ok(json!({
        "ok": true,
        "index": index,
        "width": dw,
        "height": dh,
        "rotation": rot,
        "crop": crop,
        "texts": pd.texts,
        "shapes": pd.shapes,
        "text_lines": pd.line_count,
        "content_bytes": content.len(),
    }))
}

fn search_doc(doc: &Document, query: &str) -> Json {
    let q = query.trim().to_lowercase();
    let mut hits: Vec<Json> = Vec::new();
    if q.is_empty() {
        return json!({"ok": true, "query": query, "hits": hits, "count": 0});
    }
    let page_list = pages(doc);
    for (i, p) in page_list.iter().enumerate() {
        let (dw, dh) = p.display_size(doc);
        let content = page_content(doc, &p.dict);
        let vm = p.view_matrix(doc);
        let inv = invert(vm).unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        let td = ToDisplay { inv, disp_h: dh };
        let pd = interpret(&content, &td);
        let text = pd.plain;
        let lower = text.to_lowercase();
        let bytes = lower.as_bytes();
        let qb = q.as_bytes();
        let mut from = 0usize;
        let mut guard = 0;
        while from + qb.len() <= bytes.len() && guard < 40 {
            guard += 1;
            let Some(pos) = lower[from..].find(&q) else { break };
            let at = from + pos;
            // context: whole line containing the match
            let line_start = text[..at].rfind('\n').map(|x| x + 1).unwrap_or(0);
            let line_end = text[at..].find('\n').map(|x| at + x).unwrap_or(text.len());
            hits.push(json!({
                "page": i,
                "offset": at,
                "line": text[line_start..line_end].chars().take(120).collect::<String>(),
                "match_start": at - line_start,
                "match_len": q.len(),
            }));
            from = at + qb.len().max(1);
        }
    }
    let count = hits.len();
    json!({"ok": true, "query": query, "hits": hits, "count": count})
}

// ---------------------------------------------------------------------------------------------
// Authoring with the real cos writer
// ---------------------------------------------------------------------------------------------

fn pdf_escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            c if (c as u32) < 0x7f => out.push(c),
            _ => out.push('?'),
        }
    }
    out
}

fn wrap_line(s: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for raw in s.split('\n') {
        let mut cur = String::new();
        for word in raw.split_whitespace() {
            if cur.len() + word.len() + 1 > max_chars && !cur.is_empty() {
                lines.push(cur.clone());
                cur.clear();
            }
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.push_str(word);
        }
        lines.push(cur);
    }
    lines
}

struct PageSpec {
    title: String,
    paragraphs: Vec<String>,
    accent: [f64; 3],
}

fn page_content_for(spec: &PageSpec, page_num: usize) -> Vec<u8> {
    let mut s = String::new();
    // accent bar: filled rect
    s.push_str("q\n");
    s.push_str(&format!("{:.3} {:.3} {:.3} rg\n", spec.accent[0], spec.accent[1], spec.accent[2]));
    s.push_str("0 0 612 14 re f\n");
    s.push_str("0.94 0.95 0.97 rg\n");
    s.push_str("56 706 500 2 re f\n");
    s.push_str("Q\n");
    // title
    s.push_str("BT\n/F2 24 Tf\n0.09 0.11 0.16 rg\n56 742 Td\n");
    s.push_str(&format!("({}) Tj\nET\n", pdf_escape(&spec.title)));
    // body lines
    let mut y = 676.0;
    s.push_str("BT\n/F1 11 Tf\n0.15 0.18 0.24 rg\n14 TL\n56 ");
    s.push_str(&format!("{y} Td\n"));
    for p in &spec.paragraphs {
        for line in wrap_line(p, 88) {
            if y < 70.0 {
                break;
            }
            s.push_str(&format!("({}) Tj\nT*\n", pdf_escape(&line)));
            y -= 14.0;
        }
        s.push_str("T*\n");
        y -= 14.0;
    }
    s.push_str("ET\n");
    // footer
    s.push_str("BT\n/F1 9 Tf\n0.45 0.5 0.58 rg\n56 40 Td\n");
    s.push_str(&format!("(PDFCraft core bridge - page {} - written with craft-pdf cos::write_full) Tj\nET\n", page_num));
    s.bytes().collect()
}

fn build_pdf(name: &str, doc_title: &str, author: &str, specs: &[PageSpec]) -> Result<(Vec<u8>, Document, Vec<ObjRef>), String> {
    let mut doc = Document::new_empty();
    let root_ref = doc.trailer().reference(b"Root").ok_or("new_empty has no Root")?;
    let cat = doc.get(root_ref);
    let pages_ref = cat.as_dict().and_then(|d| d.reference(b"Pages")).ok_or("catalog has no Pages")?;

    let helv = doc.add(font_obj("Helvetica"));
    let bold = doc.add(font_obj("Helvetica-Bold"));
    let mut kids: Vec<Object> = Vec::new();
    let mut page_refs: Vec<ObjRef> = Vec::new();
    for (i, spec) in specs.iter().enumerate() {
        let content = page_content_for(spec, i + 1);
        let content_ref = doc.add(Stream::from_raw(Dict::new(), content));
        let mut fonts = Dict::new();
        fonts.set(b"F1".to_vec(), Object::Ref(helv));
        fonts.set(b"F2".to_vec(), Object::Ref(bold));
        let mut res = Dict::new();
        res.set(b"Font".to_vec(), Object::Dict(fonts));
        let mut pd = Dict::new();
        pd.set(b"Type".to_vec(), Object::name("Page"));
        pd.set(b"Parent".to_vec(), Object::Ref(pages_ref));
        pd.set(b"MediaBox".to_vec(), Object::Array(vec![0.0.into(), 0.0.into(), 612.0.into(), 792.0.into()]));
        pd.set(b"Resources".to_vec(), Object::Dict(res));
        pd.set(b"Contents".to_vec(), Object::Ref(content_ref));
        let pr = doc.add(pd);
        kids.push(Object::Ref(pr));
        page_refs.push(pr);
    }
    let pages_obj = doc.get(pages_ref);
    let mut pages_dict = pages_obj.as_dict().cloned().ok_or("pages object is not a dict")?;
    let old_count = pages_dict.int(b"Count").unwrap_or(0);
    pages_dict.set(b"Kids".to_vec(), Object::Array(kids));
    pages_dict.set(b"Count".to_vec(), Object::Int(old_count + specs.len() as i64));
    doc.set(pages_ref, pages_dict);

    // outlines (bookmarks): Page 1, Page 2, ...
    if !page_refs.is_empty() {
        let outlines_ref = doc.add(Dict::new());
        let mut item_refs: Vec<ObjRef> = Vec::new();
        for (i, pr) in page_refs.iter().enumerate() {
            let mut item = Dict::new();
            item.set(b"Title".to_vec(), PdfString::text(&format!("Page {}: {}", i + 1, specs[i].title)));
            item.set(b"Parent".to_vec(), Object::Ref(outlines_ref));
            item.set(b"Dest".to_vec(), Object::Array(vec![Object::Ref(*pr), Object::name("Fit")]));
            let ir = doc.add(item);
            item_refs.push(ir);
        }
        for (i, ir) in item_refs.iter().enumerate() {
            let obj = doc.get(*ir);
            let mut d = obj.as_dict().cloned().unwrap_or_default();
            if i > 0 {
                d.set(b"Prev".to_vec(), Object::Ref(item_refs[i - 1]));
            }
            if i + 1 < item_refs.len() {
                d.set(b"Next".to_vec(), Object::Ref(item_refs[i + 1]));
            }
            doc.set(*ir, d);
        }
        let mut od = Dict::new();
        od.set(b"Type".to_vec(), Object::name("Outlines"));
        od.set(b"First".to_vec(), Object::Ref(item_refs[0]));
        od.set(b"Last".to_vec(), Object::Ref(item_refs[item_refs.len() - 1]));
        od.set(b"Count".to_vec(), Object::Int(item_refs.len() as i64));
        doc.set(outlines_ref, od);

        let cat_obj = doc.get(root_ref);
        let mut catd = cat_obj.as_dict().cloned().ok_or("catalog not a dict")?;
        catd.set(b"Outlines".to_vec(), Object::Ref(outlines_ref));
        doc.set(root_ref, catd);
    }

    // Info dictionary
    let mut info = Dict::new();
    info.set(b"Title".to_vec(), PdfString::text(doc_title));
    info.set(b"Author".to_vec(), PdfString::text(author));
    info.set(b"Producer".to_vec(), PdfString::text("PDFCraft core bridge (craft-pdf cos writer)"));
    info.set(b"Creator".to_vec(), PdfString::text("ArtCraft OpenHarmony PDFCraft workbench"));
    let info_ref = doc.add(info);
    doc.trailer_mut().set(b"Info".to_vec(), Object::Ref(info_ref));

    let opts = SaveOptions { object_streams: false, ..Default::default() };
    let bytes = write_full(&doc, &opts).map_err(|e| format!("write_full failed: {e:?}"))?;
    // parse the written bytes back with Document::open to prove they are a real PDF
    let reparsed = Document::open(Arc::new(bytes.clone())).map_err(|e| format!("written PDF failed to reopen: {e:?}"))?;
    let _ = name;
    Ok((bytes, reparsed, page_refs))
}

fn font_obj(base: &str) -> Dict {
    let mut f = Dict::new();
    f.set(b"Type".to_vec(), Object::name("Font"));
    f.set(b"Subtype".to_vec(), Object::name("Type1"));
    f.set(b"BaseFont".to_vec(), Object::name(base));
    f.set(b"Encoding".to_vec(), Object::name("WinAnsiEncoding"));
    f
}

fn demo_specs(kind: i32) -> (String, String, String, Vec<PageSpec>) {
    if kind == 1 {
        (
            "report".into(),
            "Quarterly Report".into(),
            "ArtCraft".into(),
            vec![
                PageSpec {
                    title: "Quarterly Report".into(),
                    paragraphs: vec![
                        "This two-page report was authored with the upstream PDFCraft object layer: Document::new_empty, added page dictionaries, font resources (Helvetica / Helvetica-Bold), Flate-free content streams and cos::write_full.".into(),
                        "Open the Outline tab to see the /Outlines bookmark tree and the Fonts tab to see the page /Resources /Font entries read back from the file.".into(),
                        "Use search to find words such as 'write_full', 'Helvetica' or 'report' across pages; hits are shown with the page and line.".into(),
                    ],
                    accent: [0.27, 0.45, 0.77],
                },
                PageSpec {
                    title: "Findings & Numbers".into(),
                    paragraphs: vec![
                        "Rendering, text extraction and object statistics are computed from the parsed PDF bytes, never from the in-memory authoring model.".into(),
                        "Pages carry their own MediaBox (612 x 792 points, US Letter). The bridge converts user-space coordinates to display space with Page::view_matrix and draws them on the ArkUI Canvas.".into(),
                    ],
                    accent: [0.15, 0.6, 0.45],
                },
            ],
        )
    } else {
        (
            "field-guide".into(),
            "PDFCraft Field Guide".into(),
            "ArtCraft".into(),
            vec![
                PageSpec {
                    title: "PDFCraft Field Guide".into(),
                    paragraphs: vec![
                        "Welcome to the PDFCraft workbench on OpenHarmony. This document was generated by the Rust bridge using the real pdfcraft-cos object layer and then parsed back with Document::open before any page was shown.".into(),
                        "The pages list shows page boxes, rotation and extracted character counts. The Outline tab lists the /Outlines bookmarks written by the bridge. The Fonts tab lists /Resources /Font entries.".into(),
                        "Search across the document for text such as 'PDFCraft', 'object layer' or 'OpenHarmony'. Matches report the page and the surrounding line.".into(),
                    ],
                    accent: [0.84, 0.27, 0.27],
                },
                PageSpec {
                    title: "Pages & Object Graph".into(),
                    paragraphs: vec![
                        "Each page is a dictionary with /Type /Page, /MediaBox, /Resources and /Contents. Related pages are linked through the /Pages tree, which pdfcraft-model walks in document order (pages::pages).".into(),
                        "Object statistics in the summary are computed by craft-pdf's reachable_objects walk over the parsed document, so adding a page or saving the file changes them.".into(),
                    ],
                    accent: [0.84, 0.27, 0.27],
                },
                PageSpec {
                    title: "Authoring & Editing".into(),
                    paragraphs: vec![
                        "Use Create to author a brand new PDF from a title and body text. The bridge lays out wrapped lines, writes font objects and content streams, then reopens the bytes with Document::open.".into(),
                        "Add page appends a new page dictionary and content stream to the currently loaded document, updates the /Pages /Kids and /Count entries and rewrites the file with write_full.".into(),
                        "Save writes the current bytes to the ability filesDir as a .pdf; Load parses a .pdf back with Document::open.".into(),
                    ],
                    accent: [0.84, 0.27, 0.27],
                },
            ],
        )
    }
}

fn store(state: DocState) -> DocState {
    let mut g = DOC.lock().unwrap_or_else(|e| e.into_inner());
    *g = Some(state);
    g.as_ref().unwrap().clone_for_return()
}

impl DocState {
    fn clone_for_return(&self) -> DocState {
        DocState { name: self.name.clone(), bytes: self.bytes.clone() }
    }
}

fn analyze_state(st: &DocState) -> Json {
    match Document::open(Arc::new(st.bytes.clone())) {
        Ok(doc) => match analyze(&doc, st.bytes.len(), &st.name) {
            Ok(v) => v,
            Err(e) => err(e),
        },
        Err(e) => err(format!("Document::open failed: {e:?}")),
    }
}

fn with_doc(f: impl FnOnce(&DocState) -> Result<Json, String>) -> Json {
    let g = DOC.lock().unwrap_or_else(|e| e.into_inner());
    match g.as_ref() {
        Some(st) => match f(st) {
            Ok(v) => v,
            Err(e) => err(e),
        },
        None => err("no document loaded"),
    }
}

#[no_mangle]
pub extern "C" fn pdf_version() -> *mut c_char {
    to_c(
        json!({
            "ok": true,
            "bridge": "pdfcraft-ohos-bridge",
            "version": "0.23.2",
            "upstream_tag": UPSTREAM_TAG,
            "upstream_commit": UPSTREAM_COMMIT,
            "crates": CRATES,
        })
        .to_string(),
    )
}

#[no_mangle]
pub extern "C" fn pdf_demo(kind: i32) -> *mut c_char {
    guard(move || {
        let (name, title, author, specs) = demo_specs(kind);
        match build_pdf(&name, &title, &author, &specs) {
            Ok((bytes, doc, _)) => {
                let st = store(DocState { name: name.clone(), bytes });
                match analyze(&doc, st.bytes.len(), &st.name) {
                    Ok(v) => v,
                    Err(e) => err(e),
                }
            }
            Err(e) => err(e),
        }
    })
}

#[no_mangle]
pub extern "C" fn pdf_analyze() -> *mut c_char {
    guard(|| with_doc(|st| Ok(analyze_state(st))))
}

#[no_mangle]
pub extern "C" fn pdf_page(page_index: i32) -> *mut c_char {
    guard(move || {
        with_doc(|st| {
            let doc = Document::open(Arc::new(st.bytes.clone())).map_err(|e| format!("open failed: {e:?}"))?;
            page_detail(&doc, page_index.max(0) as usize)
        })
    })
}

#[no_mangle]
pub extern "C" fn pdf_search(query: *const c_char) -> *mut c_char {
    let query = cstr_to_string(query);
    guard(move || {
        with_doc(|st| {
            let doc = Document::open(Arc::new(st.bytes.clone())).map_err(|e| format!("open failed: {e:?}"))?;
            Ok(search_doc(&doc, &query))
        })
    })
}

#[no_mangle]
pub extern "C" fn pdf_create(title: *const c_char, author: *const c_char, body: *const c_char) -> *mut c_char {
    let title = cstr_to_string(title);
    let author = cstr_to_string(author);
    let body = cstr_to_string(body);
    guard(move || {
        let t = if title.trim().is_empty() { "Untitled PDF".to_string() } else { title.trim().to_string() };
        let mut paras: Vec<String> = Vec::new();
        for chunk in body.split("\n\n") {
            if !chunk.trim().is_empty() {
                paras.push(chunk.trim().to_string());
            }
        }
        if paras.is_empty() {
            paras.push("Created in the PDFCraft ArkUI workbench.".into());
        }
        // split paragraphs across pages of at most 5 paragraphs
        let mut specs: Vec<PageSpec> = Vec::new();
        for (ci, chunk) in paras.chunks(5).enumerate() {
            specs.push(PageSpec {
                title: if ci == 0 { t.clone() } else { format!("{} (continued {})", t, ci + 1) },
                paragraphs: chunk.to_vec(),
                accent: [0.25, 0.32, 0.72],
            });
        }
        match build_pdf("created", &t, if author.trim().is_empty() { "ArtCraft user" } else { author.trim() }, &specs) {
            Ok((bytes, doc, _)) => {
                let st = store(DocState { name: "created".into(), bytes });
                match analyze(&doc, st.bytes.len(), &st.name) {
                    Ok(mut v) => {
                        v["created_from_form"] = json!(true);
                        v
                    }
                    Err(e) => err(e),
                }
            }
            Err(e) => err(e),
        }
    })
}

#[no_mangle]
pub extern "C" fn pdf_add_page(text: *const c_char) -> *mut c_char {
    let text = cstr_to_string(text);
    guard(move || {
        let st = {
            let g = DOC.lock().unwrap_or_else(|e| e.into_inner());
            match g.as_ref() {
                Some(s) => s.clone_for_return(),
                None => return err("no document loaded"),
            }
        };
        let doc = match Document::open(Arc::new(st.bytes.clone())) {
            Ok(d) => d,
            Err(e) => return err(format!("open failed: {e:?}")),
        };
        let page_list = pages(&doc);
        let n = page_list.len();
        let title = if text.trim().is_empty() { format!("Added Page {}", n + 1) } else { text.trim().lines().next().unwrap_or("Added Page").to_string() };
        let spec = PageSpec { title, paragraphs: vec![if text.trim().is_empty() { "This page was appended by Document::add + /Pages Kids/Count update + write_full.".to_string() } else { text.trim().to_string() }], accent: [0.55, 0.35, 0.78] };
        // append page objects to the loaded document
        let mut doc = doc;
        let root_ref = match doc.trailer().reference(b"Root") {
            Some(r) => r,
            None => return err("catalog missing"),
        };
        let cat = doc.get(root_ref);
        let pages_ref = match cat.as_dict().and_then(|d| d.reference(b"Pages")) {
            Some(r) => r,
            None => return err("/Pages missing"),
        };
        let content_ref = doc.add(Stream::from_raw(Dict::new(), page_content_for(&spec, n + 1)));
        let mut font_dict = Dict::new();
        // reuse an existing font object when the document has one
        let mut reused = false;
        if let Some(first) = page_list.first() {
            if let Some(res) = first.dict.get(b"Resources").map(|o| doc.resolve(o)) {
                if let Some(rd) = res.as_dict() {
                    if let Some(fo) = rd.get(b"Font").map(|o| doc.resolve(o)) {
                        if let Some(fd) = fo.as_dict() {
                            for (k, v) in fd.iter().take(2) {
                                font_dict.set(k.clone(), doc.resolve(v).as_ref().clone());
                                reused = true;
                            }
                        }
                    }
                }
            }
        }
        if !reused {
            font_dict.set(b"F1".to_vec(), Object::Ref(doc.add(font_obj("Helvetica"))));
            font_dict.set(b"F2".to_vec(), Object::Ref(doc.add(font_obj("Helvetica-Bold"))));
        }
        let mut res = Dict::new();
        res.set(b"Font".to_vec(), Object::Dict(font_dict));
        let mut pd = Dict::new();
        pd.set(b"Type".to_vec(), Object::name("Page"));
        pd.set(b"Parent".to_vec(), Object::Ref(pages_ref));
        pd.set(b"MediaBox".to_vec(), Object::Array(vec![0.0.into(), 0.0.into(), 612.0.into(), 792.0.into()]));
        pd.set(b"Resources".to_vec(), Object::Dict(res));
        pd.set(b"Contents".to_vec(), Object::Ref(content_ref));
        let new_page_ref = doc.add(pd);
        let pages_obj = doc.get(pages_ref);
        let mut pages_dict = match pages_obj.as_dict().cloned() {
            Some(d) => d,
            None => return err("/Pages is not a dictionary"),
        };
        let mut kids: Vec<Object> = match pages_dict.get(b"Kids") {
            Some(Object::Array(a)) => a.clone(),
            _ => Vec::new(),
        };
        kids.push(Object::Ref(new_page_ref));
        let count = pages_dict.int(b"Count").unwrap_or(0) + 1;
        pages_dict.set(b"Kids".to_vec(), Object::Array(kids));
        pages_dict.set(b"Count".to_vec(), Object::Int(count));
        doc.set(pages_ref, pages_dict);
        let opts = SaveOptions { object_streams: false, ..Default::default() };
        let bytes = match write_full(&doc, &opts) {
            Ok(b) => b,
            Err(e) => return err(format!("write_full failed: {e:?}")),
        };
        let st = store(DocState { name: st.name.clone(), bytes });
        let mut v = analyze_state(&st);
        v["added_page"] = json!(n);
        v
    })
}

#[no_mangle]
pub extern "C" fn pdf_save(path: *const c_char) -> *mut c_char {
    let path = cstr_to_string(path);
    guard(move || {
        let g = DOC.lock().unwrap_or_else(|e| e.into_inner());
        let Some(st) = g.as_ref() else { return err("no document loaded") };
        if path.trim().is_empty() {
            return err("filesDir path unavailable");
        }
        match std::fs::write(&path, &st.bytes) {
            Ok(()) => json!({"ok": true, "path": path, "bytes": st.bytes.len(), "name": st.name}),
            Err(e) => err(format!("write failed: {e}")),
        }
    })
}

#[no_mangle]
pub extern "C" fn pdf_load(path: *const c_char) -> *mut c_char {
    let path = cstr_to_string(path);
    guard(move || {
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) => return err(format!("read failed: {e}")),
        };
        match Document::open(Arc::new(bytes.clone())) {
            Ok(doc) => {
                let st = store(DocState { name: "loaded".into(), bytes });
                match analyze(&doc, st.bytes.len(), &st.name) {
                    Ok(v) => v,
                    Err(e) => err(e),
                }
            }
            Err(e) => err(format!("Document::open failed: {e:?}")),
        }
    })
}

#[no_mangle]
pub extern "C" fn pdf_free_string(s: *mut c_char) {
    if !s.is_null() {
        unsafe {
            drop(CString::from_raw(s));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(f: impl FnOnce() -> *mut c_char) -> Json {
        let p = f();
        let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
        pdf_free_string(p);
        serde_json::from_str(&s).unwrap()
    }

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn lock() -> std::sync::MutexGuard<'static, ()> {
        TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn cs(s: &str) -> CString {
        CString::new(s).unwrap()
    }

    #[test]
    fn version_reports_upstream() {
        let _g = lock();
        let v = call(pdf_version);
        assert_eq!(v["upstream_tag"], "v0.23.2");
        assert_eq!(v["crates"][0], "pdfcraft-cos");
    }

    #[test]
    fn demo_document_authors_parses_and_analyzes() {
        let _g = lock();
        let a = call(|| pdf_demo(0));
        assert_eq!(a["ok"], true, "{a}");
        assert_eq!(a["page_count"], 3);
        assert_eq!(a["outline_count"], 3);
        assert_eq!(a["outline"][0]["title"], "Page 1: PDFCraft Field Guide");
        assert_eq!(a["outline"][1]["page"], 1);
        assert_eq!(a["info"]["title"], "PDFCraft Field Guide");
        assert!(a["font_count"].as_i64().unwrap() >= 2);
        let fonts = a["fonts"].as_array().unwrap();
        assert!(fonts.iter().any(|f| f["base_font"] == "Helvetica-Bold"));
        assert!(a["text_total_chars"].as_i64().unwrap() > 400);
        assert!(a["objects"]["reachable"].as_i64().unwrap() > 10);
        let p0 = &a["pages"][0];
        assert!((p0["width"].as_f64().unwrap() - 612.0).abs() < 0.01);
        assert!((p0["height"].as_f64().unwrap() - 792.0).abs() < 0.01);
        assert_eq!(p0["rotation"], 0);
        assert!(p0["text"].as_str().unwrap().contains("PDFCraft Field Guide"));
    }

    #[test]
    fn page_preview_has_text_runs_and_shapes() {
        let _g = lock();
        call(|| pdf_demo(1));
        let p = call(|| pdf_page(1));
        assert_eq!(p["ok"], true, "{p}");
        let texts = p["texts"].as_array().unwrap();
        assert!(texts.len() >= 3, "expected text runs, got {}", texts.len());
        let title = &texts[0];
        assert_eq!(title["text"], "Findings & Numbers");
        assert!(title["size"].as_f64().unwrap() > 20.0);
        // display space: title baseline near the top (y ~ 792-742)
        let ty = title["y"].as_f64().unwrap();
        assert!(ty > 20.0 && ty < 100.0, "title y = {ty}");
        let shapes = p["shapes"].as_array().unwrap();
        assert!(shapes.len() >= 3, "expected accent bar + rule rects, got {}", shapes.len());
        let bad = call(|| pdf_page(9));
        assert_eq!(bad["ok"], false);
    }

    #[test]
    fn search_reports_pages_and_lines() {
        let _g = lock();
        call(|| pdf_demo(0));
        let s = call(|| pdf_search(cs("OpenHarmony").as_ptr()));
        assert_eq!(s["ok"], true);
        assert!(s["count"].as_i64().unwrap() >= 2, "hits: {s}");
        let hits = s["hits"].as_array().unwrap();
        assert!(hits[0]["line"].as_str().unwrap().contains("OpenHarmony"));
        let none = call(|| pdf_search(cs("zzz-nothing-here").as_ptr()));
        assert_eq!(none["count"], 0);
    }

    #[test]
    fn create_add_page_save_load_roundtrip() {
        let _g = lock();
        let a = call(|| pdf_create(cs("Workbench Note").as_ptr(), cs("Azuma").as_ptr(), cs("First paragraph of the note.\n\nSecond paragraph with details about OpenHarmony.").as_ptr()));
        assert_eq!(a["ok"], true, "{a}");
        assert!(a["page_count"].as_i64().unwrap() >= 1);
        let before = a["page_count"].as_i64().unwrap();
        let b = call(|| pdf_add_page(cs("Appended Page\nBody of the appended page.").as_ptr()));
        assert_eq!(b["ok"], true, "{b}");
        assert_eq!(b["page_count"].as_i64().unwrap(), before + 1);
        let p = call(|| pdf_page((before) as i32));
        assert_eq!(p["ok"], true, "{p}");
        assert!(p["text_lines"].as_i64().unwrap() >= 2);
        let f = std::env::temp_dir().join("ac3b-pdfcraft-test.pdf");
        let fp = f.to_string_lossy().to_string();
        let s = call(|| pdf_save(cs(&fp).as_ptr()));
        assert_eq!(s["ok"], true);
        assert!(f.metadata().unwrap().len() > 500);
        assert_eq!(&std::fs::read(&f).unwrap()[..5], b"%PDF-");
        let l = call(|| pdf_load(cs(&fp).as_ptr()));
        assert_eq!(l["ok"], true, "{l}");
        assert_eq!(l["page_count"], before + 1);
        let _ = std::fs::remove_file(&f);
    }
}
