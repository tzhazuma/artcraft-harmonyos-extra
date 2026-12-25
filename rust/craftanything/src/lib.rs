//! C ABI bridge to the vendored upstream Craft Anything crates (storytold/craft-anything v0.7.0,
//! commit 147ae6fec8af767c5e90dc190794c2610431d52e):
//!
//! * `craft-anything-formats` — `wasm::inspect` / `wasm::validate` / `wasm::to_wat` /
//!   `wasm::scan_glue` (WebAssembly report, validator, printer, JS-glue scanner) and
//!   `asar::build` / `asar::parse` / `asar::file_bytes` (Electron ASAR archive reader);
//! * `craft-anything-evidence` — `EvidenceBuilder` (operation, subject, environment, confidence,
//!   authority, limitations, target-content flag), canonical `id` hashing, `verify()` and
//!   `summary_view()`.
//!
//! The ArkUI workbench picks one of the built-in targets (a small WebAssembly module authored
//! byte by byte in the bridge, an Electron `.asar` bundle built with the upstream writer, and
//! deliberately broken variants), runs the real parsers over the bytes and shows the full
//! evidence record, the WAT listing, the JS glue scan and the parsed entries. Everything is
//! in-memory: no file system target is read.

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};

use craft_anything_evidence::{
    canonical_json, human_bytes, sha256_hex, Authority, Confidence, Environment, Evidence, EvidenceBuilder, Limitation, Location, Subject,
};
use craft_anything_formats::{asar, wasm};
use serde_json::{json, Value as Json};

pub const UPSTREAM_TAG: &str = "v0.7.0";
pub const UPSTREAM_COMMIT: &str = "147ae6fec8af767c5e90dc190794c2610431d52e";
pub const UPSTREAM_VERSION: &str = "0.7.0";
const CRATES: &[&str] = &["craft-anything-evidence", "craft-anything-formats"];

fn to_c(s: String) -> *mut c_char {
    match CString::new(s) {
        Ok(c) => c.into_raw(),
        Err(_) => CString::new("{\"ok\":false,\"error\":\"interior NUL\"}").map(CString::into_raw).unwrap_or(std::ptr::null_mut()),
    }
}

fn guard(f: impl FnOnce() -> Json) -> *mut c_char {
    let result = catch_unwind(AssertUnwindSafe(f))
        .unwrap_or_else(|_| json!({"ok": false, "error": "panic inside Craft Anything parsers"}));
    to_c(result.to_string())
}

fn err(msg: impl Into<String>) -> Json {
    json!({"ok": false, "error": msg.into()})
}

fn cstr(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

// ---------------------------------------------------------------------------------------------
// Built-in sample targets
// ---------------------------------------------------------------------------------------------

fn uleb(mut v: u32, out: &mut Vec<u8>) {
    loop {
        let mut b = (v & 0x7f) as u8;
        v >>= 7;
        if v != 0 {
            b |= 0x80;
        }
        out.push(b);
        if v == 0 {
            break;
        }
    }
}

fn wasm_name(s: &str, out: &mut Vec<u8>) {
    uleb(s.len() as u32, out);
    out.extend_from_slice(s.as_bytes());
}

fn wasm_section(id: u8, payload: &[u8], out: &mut Vec<u8>) {
    out.push(id);
    uleb(payload.len() as u32, out);
    out.extend_from_slice(payload);
}

/// A small, valid WebAssembly module:
///   (import "env" "log" (func (param i32 i32)))      ;; func 0
///   (func (export "add") (param i32 i32) (result i32) (i32.add ...))  ;; func 1
///   (memory (export "memory") 1)
///   (func (export "compute") (param i32) (result i32) (call 1 (i32.mul x 3) 7))  ;; func 2
///   (data (i32.const 0) "Hello from Craft Anything")
fn wasm_sample() -> Vec<u8> {
    let mut m: Vec<u8> = vec![0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];

    // type section: 1 × (i32, i32) -> i32
    let ty = vec![0x60, 0x02, 0x7f, 0x7f, 0x01, 0x7f];
    let mut p = Vec::new();
    uleb(1, &mut p);
    p.extend_from_slice(&ty);
    wasm_section(1, &p, &mut m);

    // import section: env.log : func type 0
    p.clear();
    uleb(1, &mut p);
    wasm_name("env", &mut p);
    wasm_name("log", &mut p);
    p.push(0x00);
    uleb(0, &mut p);
    wasm_section(2, &p, &mut m);

    // function section: 2 functions of type 0
    p.clear();
    uleb(2, &mut p);
    uleb(0, &mut p);
    uleb(0, &mut p);
    wasm_section(3, &p, &mut m);

    // memory section: 1 memory, min 1 page
    p.clear();
    uleb(1, &mut p);
    p.push(0x00);
    uleb(1, &mut p);
    wasm_section(5, &p, &mut m);

    // export section: add=func 1, memory=mem 0, compute=func 2
    p.clear();
    uleb(3, &mut p);
    wasm_name("add", &mut p);
    p.push(0x00);
    uleb(1, &mut p);
    wasm_name("memory", &mut p);
    p.push(0x02);
    uleb(0, &mut p);
    wasm_name("compute", &mut p);
    p.push(0x00);
    uleb(2, &mut p);
    wasm_section(7, &p, &mut m);

    // code section: add = a+b ; compute = add(x*3, 7)
    let add_body: Vec<u8> = vec![0x00, 0x20, 0x00, 0x20, 0x01, 0x6a, 0x0b];
    let compute_body: Vec<u8> = vec![0x00, 0x20, 0x00, 0x41, 0x03, 0x6c, 0x41, 0x07, 0x10, 0x01, 0x0b];
    p.clear();
    uleb(2, &mut p);
    uleb(add_body.len() as u32, &mut p);
    p.extend_from_slice(&add_body);
    uleb(compute_body.len() as u32, &mut p);
    p.extend_from_slice(&compute_body);
    wasm_section(10, &p, &mut m);

    // data section: active segment at offset 0
    let msg = b"Hello from Craft Anything";
    p.clear();
    uleb(1, &mut p);
    uleb(0, &mut p);
    p.push(0x41);
    uleb(0, &mut p);
    p.push(0x0b);
    uleb(msg.len() as u32, &mut p);
    p.extend_from_slice(msg);
    wasm_section(11, &p, &mut m);

    m
}

const GLUE_JS: &str = "import init from './demo.js';\n\
const wasmUrl = 'demo.wasm';\n\
fetch(wasmUrl).then(r => r.arrayBuffer()).then(bytes => init(bytes));\n\
// bridge calls into the module's imports: env.log, env.trace\n";

fn asar_sample() -> Vec<u8> {
    let files: [(&str, &[u8]); 4] = [
        ("package.json", br#"{"name":"craft-anything-demo","version":"0.7.0","main":"main.js"}"#),
        ("main.js", b"const util = require('./lib/util');\nconst audio = require('./lib/audio');\nconsole.log(util.greet('Craft Anything'), audio.mix(0.4, 0.6));\n"),
        ("lib/util.js", b"exports.greet = (name) => `Hello, ${name}!`;\n"),
        ("lib/audio.js", b"exports.mix = (a, b) => Math.min(1, Math.max(-1, a + b));\n"),
    ];
    asar::build(&files)
}

fn build_evidence(op: &str, kind: &str, name: &str, bytes: &[u8], result: Json, summary: String, limit: Option<Limitation>) -> Evidence {
    let subject = Subject { kind: kind.into(), sha256: Some(sha256_hex(bytes)), name: Some(name.into()) };
    let mut b = EvidenceBuilder::new(op, subject, Environment::builtin(true))
        .result(result)
        .summary(summary)
        .confidence(Confidence::Observed)
        .authority(Authority::OriginalFiles)
        .location(Location::new("file", name))
        .target_content(true);
    if let Some(l) = limit {
        b = b.limitation(l);
    }
    b.build().unwrap_or_else(|e| {
        EvidenceBuilder::new(op, Subject::default(), Environment::builtin(true))
            .result(json!({"error": e.to_string()}))
            .summary("evidence build failed")
            .confidence(Confidence::Inferred)
            .build()
            .expect("fallback evidence record hashes")
    })
}

fn wasm_target(name: &str, bytes: Vec<u8>, broken: bool) -> Json {
    let sha = sha256_hex(&bytes);
    let size = bytes.len();
    let parsed = wasm::inspect(&bytes);
    let validation = serde_json::to_value(wasm::validate(&bytes)).unwrap_or(Json::Null);
    let mut report_json = Json::Null;
    let mut wat = String::new();
    let mut wat_truncated = false;
    let mut glue_json = Json::Null;
    let mut summary = String::new();
    let mut lim: Option<Limitation> = None;
    match &parsed {
        Ok(rep) => {
            let n_sections = rep.sections.len();
            let n_funcs = rep.functions.len();
            let n_exports = rep.exports.len();
            let n_imports = rep.imports.len();
            summary = format!(
                "WebAssembly module {}: {} bytes, {} sections, {} functions, {} exports, {} imports, {}",
                name,
                human_bytes(size as u64),
                n_sections,
                n_funcs,
                n_exports,
                n_imports,
                if rep.validation.valid { "validation passed" } else { "validation failed" }
            );
            let wat_res = wasm::to_wat(&bytes, 16_384);
            match wat_res {
                Ok((text, trunc)) => {
                    wat = text;
                    wat_truncated = trunc;
                }
                Err(e) => {
                    wat = format!("(wat unavailable: {e})");
                    wat_truncated = true;
                }
            }
            let scan = wasm::scan_glue(GLUE_JS, &rep.imports);
            glue_json = serde_json::to_value(&scan).unwrap_or(Json::Null);
            report_json = serde_json::to_value(rep).unwrap_or(Json::Null);
            if wat_truncated {
                lim = Some(Limitation::new("wat_truncated", "The WAT printer hit the 16 KiB cap; the listing shown is partial."));
            }
        }
        Err(e) => {
            summary = format!("WebAssembly module {} was rejected by the parser: {e}", name);
            lim = Some(Limitation::new("parse_failed", format!("craft-anything-formats could not parse the module: {e}")));
        }
    }
    let ev_result = json!({
        "target": "wasm",
        "broken": broken,
        "size": size,
        "parse_ok": parsed.is_ok(),
        "valid": validation.get("valid").and_then(|v| v.as_bool()).unwrap_or(false),
        "sections": report_json.get("sections").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0),
        "functions": report_json.get("functions").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0),
        "exports": report_json.get("exports").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0),
    });
    let ev = build_evidence("wasm.inspect", "wasm", name, &bytes, ev_result, summary, lim);
    let verified = ev.verify();
    let summary_view = ev.summary_view();
    let ev_json = serde_json::to_value(&ev).unwrap_or(Json::Null);
    json!({
        "ok": true,
        "target": "wasm",
        "name": name,
        "broken": broken,
        "size": size,
        "human_size": human_bytes(size as u64),
        "sha256": sha,
        "parse_ok": parsed.is_ok(),
        "report": report_json,
        "validation": validation,
        "wat": wat,
        "wat_truncated": wat_truncated,
        "glue": glue_json,
        "glue_source": GLUE_JS,
        "evidence": ev_json,
        "evidence_verified": verified,
        "summary_view": summary_view,
    })
}

fn asar_target(name: &str, bytes: Vec<u8>, broken: bool) -> Json {
    let sha = sha256_hex(&bytes);
    let size = bytes.len();
    let parsed = asar::parse(&bytes, 128);
    let mut report_json = Json::Null;
    let mut files: Vec<Json> = Vec::new();
    let mut summary;
    let mut lim: Option<Limitation> = None;
    match &parsed {
        Ok(arc) => {
            let mut total = 0u64;
            for e in &arc.entries {
                if e.kind == asar::AsarKind::File {
                    total += e.size;
                    let content = asar::file_bytes(&bytes, arc, e).map(|b| String::from_utf8_lossy(b).chars().take(240).collect::<String>()).unwrap_or_default();
                    files.push(json!({
                        "path": e.path,
                        "size": e.size,
                        "unpacked": e.unpacked,
                        "executable": e.executable,
                        "integrity": e.integrity.as_ref().map(|i| json!({"algorithm": i.algorithm, "hash": i.hash, "blocks": i.blocks})),
                        "preview": content,
                    }));
                }
            }
            summary = format!(
                "Electron ASAR {}: {} bytes, {} entries ({} files, {} bytes of file data), header {} bytes",
                name,
                human_bytes(size as u64),
                arc.entries.len(),
                files.len(),
                total,
                arc.json_bytes
            );
            report_json = serde_json::to_value(arc).unwrap_or(Json::Null);
            if arc.truncated {
                lim = Some(Limitation::new("entries_truncated", "The ASAR header lists more entries than the 128-entry cap."));
            }
        }
        Err(e) => {
            summary = format!("ASAR {} was rejected by the parser: {e}", name);
            lim = Some(Limitation::new("parse_failed", format!("craft-anything-formats could not parse the archive: {e}")));
        }
    }
    let ev_result = json!({
        "target": "asar",
        "broken": broken,
        "size": size,
        "parse_ok": parsed.is_ok(),
        "entries": files.len(),
        "files": files.iter().map(|f| f.get("path").cloned().unwrap_or(Json::Null)).collect::<Vec<_>>(),
    });
    let ev = build_evidence("asar.inspect", "electron", name, &bytes, ev_result, summary, lim);
    let verified = ev.verify();
    let summary_view = ev.summary_view();
    let ev_json = serde_json::to_value(&ev).unwrap_or(Json::Null);
    json!({
        "ok": true,
        "target": "asar",
        "name": name,
        "broken": broken,
        "size": size,
        "human_size": human_bytes(size as u64),
        "sha256": sha,
        "parse_ok": parsed.is_ok(),
        "report": report_json,
        "files": files,
        "evidence": ev_json,
        "evidence_verified": verified,
        "summary_view": summary_view,
    })
}

fn inspect_impl(target: &str) -> Json {
    match target {
        "wasm" => wasm_target("demo.wasm", wasm_sample(), false),
        "wasm_broken" => {
            let mut b = wasm_sample();
            // header version 2 is malformed for the validator
            b[4] = 0x02;
            wasm_target("broken.wasm", b, true)
        }
        "asar" => asar_target("app.asar", asar_sample(), false),
        "asar_broken" => asar_target("broken.asar", b"definitely not an asar archive".to_vec(), true),
        other => err(format!("unknown target {other:?}; choose wasm, wasm_broken, asar or asar_broken")),
    }
}

#[no_mangle]
pub extern "C" fn ca_version() -> *mut c_char {
    guard(|| {
        json!({
            "ok": true,
            "bridge": "craftanything-ohos-bridge",
            "version": UPSTREAM_VERSION,
            "upstream_tag": UPSTREAM_TAG,
            "upstream_commit": UPSTREAM_COMMIT,
            "crates": CRATES,
        })
    })
}

#[no_mangle]
pub extern "C" fn ca_targets() -> *mut c_char {
    guard(|| {
        let wasm_bytes = wasm_sample();
        let asar_bytes = asar_sample();
        json!({
            "ok": true,
            "targets": [
                {"id": "wasm", "label": "WebAssembly demo module", "size": wasm_bytes.len(), "sha256": sha256_hex(&wasm_bytes)},
                {"id": "asar", "label": "Electron app.asar bundle", "size": asar_bytes.len(), "sha256": sha256_hex(&asar_bytes)},
                {"id": "wasm_broken", "label": "Malformed WebAssembly (version 2)", "size": wasm_bytes.len()},
                {"id": "asar_broken", "label": "Malformed ASAR header", "size": 29},
            ],
            "wasm_canonical": canonical_json(&json!({"b": 1, "a": [2, 3]})),
        })
    })
}

#[no_mangle]
pub extern "C" fn ca_inspect(body: *const c_char) -> *mut c_char {
    guard(|| {
        let raw = cstr(body);
        let req: Json = if raw.trim().is_empty() {
            json!({})
        } else {
            match serde_json::from_str(&raw) {
                Ok(v) => v,
                Err(e) => return err(format!("bad request JSON: {e}")),
            }
        };
        let target = req.get("target").and_then(|v| v.as_str()).unwrap_or("wasm");
        inspect_impl(target)
    })
}

#[no_mangle]
pub extern "C" fn ca_free_string(p: *mut c_char) {
    if !p.is_null() {
        unsafe {
            drop(CString::from_raw(p));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(f: impl FnOnce() -> *mut c_char) -> Json {
        let p = f();
        let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
        ca_free_string(p);
        serde_json::from_str(&s).unwrap()
    }

    fn inspect(target: &str) -> Json {
        let body = format!(r#"{{"target":"{target}"}}"#);
        let c = CString::new(body).unwrap();
        call(|| ca_inspect(c.as_ptr()))
    }

    #[test]
    fn version_reports_pinned_commit() {
        let v = call(ca_version);
        assert_eq!(v["upstream_tag"], "v0.7.0");
        assert_eq!(v["upstream_commit"], "147ae6fec8af767c5e90dc190794c2610431d52e");
        assert_eq!(v["crates"][0], "craft-anything-evidence");
    }

    #[test]
    fn wasm_sample_parses_validates_and_lifts_evidence() {
        let v = inspect("wasm");
        assert_eq!(v["ok"], true, "{v}");
        assert_eq!(v["parse_ok"], true, "{v}");
        assert_eq!(v["validation"]["valid"], true, "{v}");
        assert_eq!(v["report"]["exports"].as_array().unwrap().len(), 3);
        assert_eq!(v["report"]["functions"].as_array().unwrap().len(), 2);
        assert_eq!(v["report"]["imports"].as_array().unwrap().len(), 1);
        assert!(v["wat"].as_str().unwrap().contains("(module"), "{v}");
        assert_eq!(v["glue"]["mentions_instantiate"], false);
        assert!(v["glue"]["wasm_references"].as_array().unwrap().iter().any(|r| r == "demo.wasm"));
        assert_eq!(v["evidence_verified"], true);
        assert!(v["evidence"]["id"].as_str().unwrap().starts_with("ev_"));
        assert_eq!(v["evidence"]["confidence"], "observed");
        assert_eq!(v["evidence"]["authority"], "original-files");
        assert_eq!(v["evidence"]["carries_target_content"], true);
    }

    #[test]
    fn broken_wasm_reports_error_without_panicking() {
        let v = inspect("wasm_broken");
        assert_eq!(v["ok"], true, "{v}");
        assert_eq!(v["parse_ok"], false);
        assert_eq!(v["validation"]["valid"], false);
        assert_eq!(v["evidence_verified"], true);
        assert!(v["evidence"]["result"]["error"].is_null() || v["evidence"]["result"]["parse_ok"] == false);
    }

    #[test]
    fn asar_sample_lists_and_extracts_files() {
        let v = inspect("asar");
        assert_eq!(v["ok"], true, "{v}");
        assert_eq!(v["parse_ok"], true, "{v}");
        let files = v["files"].as_array().unwrap();
        assert!(files.len() >= 4, "{v}");
        let pkg = files.iter().find(|f| f["path"] == "package.json").unwrap();
        assert!(pkg["preview"].as_str().unwrap().contains("craft-anything-demo"));
        let main = files.iter().find(|f| f["path"] == "main.js").unwrap();
        assert!(main["preview"].as_str().unwrap().contains("require('./lib/util')"));
        assert_eq!(v["evidence_verified"], true);
        assert_eq!(v["evidence"]["result"]["parse_ok"], true);
    }

    #[test]
    fn broken_asar_is_rejected_by_the_parser_but_evidence_builds() {
        let v = inspect("asar_broken");
        assert_eq!(v["ok"], true, "{v}");
        assert_eq!(v["parse_ok"], false);
        assert_eq!(v["evidence_verified"], true);
        let targets = call(ca_targets);
        assert_eq!(targets["targets"].as_array().unwrap().len(), 4);
        assert_eq!(targets["wasm_canonical"], r#"{"a":[2,3],"b":1}"#);
    }
}
