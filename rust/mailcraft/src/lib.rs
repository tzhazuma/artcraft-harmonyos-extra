//! C ABI bridge from the OpenHarmony NAPI module to the vendored upstream `mailcraft-mime`
//! crate (upstream UCSLabs/mailcraft v0.19.0): RFC 5322 + MIME parsing and writing of `.eml`
//! messages, including headers, body parts, attachments, search matching and composing.
//!
//! The ArkUI page holds raw RFC 822 messages (strings) and calls these functions for every
//! parse, attachment decode, compose and search. Every string returned across the ABI is a heap
//! C string owned by the caller and released with `mc_free_string`.

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;

use mailcraft_mime::{
    new_message_id, parse, write, Address, Attachment, Body, FlagStatus, Importance, Message, WriteOptions,
};
use serde_json::{json, Value as Json};

pub const UPSTREAM_TAG: &str = "v0.19.0";
pub const UPSTREAM_COMMIT: &str = "04be4d35179ec6f015729dfd952b5d5ad43f08c3";

const CRATES: &[&str] = &["mailcraft-mime", "mailcraft-time", "mailcraft-ber", "mailcraft-html", "mailcraft-charset", "mailcraft-tnef"];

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
        .unwrap_or_else(|_| json!({"ok": false, "error": "panic inside MailCraft MIME core"}));
    to_c(result.to_string())
}

fn err(msg: impl Into<String>) -> Json {
    json!({"ok": false, "error": msg.into()})
}

fn opts() -> WriteOptions {
    WriteOptions { include_bcc: false, offset_minutes: 480 }
}

// ---- minimal base64 (RFC 4648) so attachment bytes cross the C ABI as JSON text ----
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        out.push(B64[(b[0] >> 2) as usize] as char);
        out.push(B64[(((b[0] & 3) << 4) | (b[1] >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 { B64[(((b[1] & 15) << 2) | (b[2] >> 6)) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { B64[(b[2] & 63) as usize] as char } else { '=' });
    }
    out
}

fn b64_decode(s: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut buf: u32 = 0;
    let mut bits = 0u32;
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        buf = (buf << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    out
}

fn addr_json(a: &Address) -> Json {
    json!({"name": a.name, "email": a.email})
}

fn addrs_json(v: &[Address]) -> Json {
    Json::Array(v.iter().map(addr_json).collect())
}

fn flag_name(f: FlagStatus) -> &'static str {
    match f {
        FlagStatus::None => "none",
        FlagStatus::Flagged => "flagged",
        FlagStatus::Complete => "complete",
    }
}

fn importance_name(i: Importance) -> &'static str {
    match i {
        Importance::Low => "low",
        Importance::Normal => "normal",
        Importance::High => "high",
    }
}

fn sample_subjects() -> Vec<(&'static str, &'static str, &'static str, &'static str, i64, bool, &'static str)> {
    // (from name, from email, subject, body text, date, read, attachment name or "")
    vec![
        ("Mira Chen", "mira.chen@example.org", "Welcome to MailCraft Core", "Hello,\n\nThis message was composed with the upstream MailCraft RFC 5322 writer and parsed back by the same crate.\n\nRegards,\nMira", 1766000000, false, ""),
        ("ArtCraft CI", "ci@artcraft.example", "Nightly build report: 4/4 green", "All four OpenHarmony packages built on the runner.\n- pdfcraft\n- figcraft\n- deckcraft\n- mailcraft\n\nSee the release page for SHA256SUMS.txt.", 1766100000, true, "build-report.txt"),
        ("Design Review", "review@example.org", "Re: FigCraft artboard notes", "The artboard layout looks good. Please check the auto-layout gap before handoff.\n\n> Original message:\n> Can you review the spacing?", 1766200000, true, ""),
        ("Raise Cafe", "receipts@raise.example", "Your order #4821", "Thanks for your order!\n\n1 x Flat white\n1 x Almond croissant\nTotal: 9.80 EUR", 1766300000, false, ""),
        ("Security Notice", "noreply@example.net", "Action required: verify your account", "We noticed a new sign-in from an OpenHarmony device. If this was you, no action is needed.", 1766400000, false, ""),
        ("Mira Chen", "mira.chen@example.org", "Re: Release checklist for MailCraft", "Checklist is done: parser, composer, attachments and search all run through mailcraft-mime.\nOne PDF attached.", 1766500000, true, "checklist.pdf"),
    ]
}

fn build_samples() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (i, (name, email, subject, text, date, read, att)) in sample_subjects().into_iter().enumerate() {
        let mut m = Message {
            from: Address::new(name, email),
            to: vec![Address::new("Azuma", "azuma@example.org")],
            subject: subject.to_string(),
            date,
            read,
            flag: if i == 1 { FlagStatus::Flagged } else { FlagStatus::None },
            importance: if i == 4 { Importance::High } else { Importance::Normal },
            body: Body { text: text.to_string(), html: None },
            ..Default::default()
        };
        m.message_id = format!("sample-{}@mailcraft.example", i + 1);
        if !att.is_empty() {
            let data = format!("Attachment generated for sample {} ({})\n", i + 1, att).into_bytes();
            m.attachments.push(Attachment {
                name: att.to_string(),
                mime: if att.ends_with(".pdf") { "application/pdf".to_string() } else { "text/plain".to_string() },
                content_id: String::new(),
                inline: false,
                data: Arc::new(data),
            });
        }
        let raw = String::from_utf8_lossy(&write(&m, &opts())).into_owned();
        // canonical round trip: the writer's bytes parsed back by the reader
        let reparsed = parse(raw.as_bytes());
        let raw2 = String::from_utf8_lossy(&write(&reparsed, &opts())).into_owned();
        out.push((raw2, subject.to_string()));
    }
    out
}

fn message_summary(raw: &str, id: usize) -> Json {
    let m = parse(raw.as_bytes());
    json!({
        "id": id,
        "from": addr_json(&m.from),
        "to": addrs_json(&m.to),
        "subject": m.subject,
        "date": m.date,
        "read": m.read,
        "flag": flag_name(m.flag),
        "importance": importance_name(m.importance),
        "preview": m.body.text.chars().take(90).collect::<String>(),
        "attachments": m.attachments.len(),
    })
}

fn do_inspect(raw: &str) -> Json {
    let m = parse(raw.as_bytes());
    let headers: Vec<Json> = m.headers.iter().map(|(k, v)| json!({"name": k, "value": v})).collect();
    let atts: Vec<Json> = m
        .attachments
        .iter()
        .enumerate()
        .map(|(i, a)| {
            json!({
                "index": i,
                "name": a.name,
                "mime": a.mime,
                "size": a.data.len(),
                "inline": a.inline,
                "content_id": a.content_id,
                "preview": String::from_utf8_lossy(&a.data[..a.data.len().min(64)]),
            })
        })
        .collect();
    json!({
        "ok": true,
        "from": addr_json(&m.from),
        "to": addrs_json(&m.to),
        "cc": addrs_json(&m.cc),
        "bcc": addrs_json(&m.bcc),
        "reply_to": addrs_json(&m.reply_to),
        "subject": m.subject,
        "date": m.date,
        "message_id": m.message_id,
        "in_reply_to": m.in_reply_to,
        "references": m.references,
        "read": m.read,
        "flag": flag_name(m.flag),
        "importance": importance_name(m.importance),
        "draft": m.draft,
        "answered": m.answered,
        "headers": headers,
        "body_text": m.body.text,
        "body_html": m.body.html,
        "hidden_text": m.hidden_text,
        "attachments": atts,
        "parse_headers": m.read_header,
    })
}

fn do_compose(to: &str, cc: &str, subject: &str, body: &str, att_name: &str, att_b64: &str) -> Json {
    let parse_list = |s: &str| -> Vec<Address> {
        s.split([',', ';'])
            .map(|x| x.trim())
            .filter(|x| !x.is_empty())
            .map(|x| {
                if let (Some(a), Some(b)) = (x.find('<'), x.rfind('>')) {
                    Address::new(x[..a].trim().trim_matches('"'), x[a + 1..b].trim())
                } else if x.contains('@') {
                    Address::new("", x)
                } else {
                    Address::new("", x)
                }
            })
            .collect()
    };
    if !to.contains('@') {
        return err("To must contain an email address");
    }
    let now = mailcraft_time::now();
    let entropy = (now as u64).wrapping_mul(6364136223846793005).rotate_left(17) ^ 0x9e3779b97f4a7c15;
    let mut m = Message {
        from: Address::new("Azuma", "azuma@mailcraft.example"),
        to: parse_list(to),
        cc: parse_list(cc),
        subject: subject.to_string(),
        date: now,
        body: Body { text: body.to_string(), html: None },
        draft: true,
        ..Default::default()
    };
    m.message_id = new_message_id("mailcraft.example", now, entropy);
    if !att_name.trim().is_empty() {
        let data = if att_b64.trim().is_empty() {
            format!("Attachment {} created by the MailCraft compose form.\n", att_name.trim()).into_bytes()
        } else {
            b64_decode(att_b64)
        };
        let mime = if att_name.ends_with(".pdf") {
            "application/pdf"
        } else if att_name.ends_with(".html") {
            "text/html"
        } else {
            "text/plain"
        };
        m.attachments.push(Attachment {
            name: att_name.trim().to_string(),
            mime: mime.to_string(),
            content_id: String::new(),
            inline: false,
            data: Arc::new(data),
        });
    }
    let bytes = write(&m, &opts());
    let eml = String::from_utf8_lossy(&bytes).into_owned();
    let reparsed = parse(&bytes);
    json!({
        "ok": true,
        "eml": eml,
        "size": bytes.len(),
        "message_id": m.message_id,
        "subject": m.subject,
        "to": addrs_json(&m.to),
        "attachments": m.attachments.len(),
        "roundtrip_subject": reparsed.subject,
        "roundtrip_attachments": reparsed.attachments.len(),
        "roundtrip_body_chars": reparsed.body.text.chars().count(),
    })
}

fn field_of(m: &Message, scope: &str) -> String {
    match scope {
        "from" => format!("{} <{}>", m.from.name, m.from.email),
        "to" => m.to.iter().map(|a| format!("{} <{}>", a.name, a.email)).collect::<Vec<_>>().join(", "),
        "subject" => m.subject.clone(),
        "body" => m.body.text.clone(),
        "attachment" => m.attachments.iter().map(|a| a.name.clone()).collect::<Vec<_>>().join("\n"),
        _ => format!(
            "{} {} {} {} {}",
            m.subject,
            m.from.name,
            m.from.email,
            m.body.text,
            m.attachments.iter().map(|a| a.name.clone()).collect::<Vec<_>>().join(" ")
        ),
    }
}

#[no_mangle]
pub extern "C" fn mc_version() -> *mut c_char {
    to_c(
        json!({
            "ok": true,
            "bridge": "mailcraft-ohos-bridge",
            "version": "0.19.0",
            "upstream_tag": UPSTREAM_TAG,
            "upstream_commit": UPSTREAM_COMMIT,
            "crates": CRATES,
        })
        .to_string(),
    )
}

#[no_mangle]
pub extern "C" fn mc_samples() -> *mut c_char {
    guard(|| {
        let samples = build_samples();
        let mut msgs = Vec::new();
        for (i, (raw, _subj)) in samples.iter().enumerate() {
            let mut s = message_summary(raw, i);
            s["raw"] = json!(raw);
            msgs.push(s);
        }
        json!({"ok": true, "messages": msgs, "count": msgs.len()})
    })
}

#[no_mangle]
pub extern "C" fn mc_inspect(raw: *const c_char) -> *mut c_char {
    let raw = cstr_to_string(raw);
    guard(move || {
        if raw.trim().is_empty() {
            return err("empty message");
        }
        do_inspect(&raw)
    })
}

#[no_mangle]
pub extern "C" fn mc_attachment(raw: *const c_char, index: i32, path: *const c_char) -> *mut c_char {
    let raw = cstr_to_string(raw);
    let path = cstr_to_string(path);
    guard(move || {
        let m = parse(raw.as_bytes());
        let idx = index.max(0) as usize;
        let Some(a) = m.attachments.get(idx) else {
            return err(format!("no attachment at index {idx} (message has {})", m.attachments.len()));
        };
        if path.trim().is_empty() {
            return err("filesDir path unavailable");
        }
        match std::fs::write(&path, a.data.as_slice()) {
            Ok(()) => json!({
                "ok": true,
                "path": path,
                "name": a.name,
                "mime": a.mime,
                "size": a.data.len(),
                "sha256_len": a.data.len(),
            }),
            Err(e) => err(format!("write failed: {e}")),
        }
    })
}

#[no_mangle]
pub extern "C" fn mc_compose(
    to: *const c_char,
    cc: *const c_char,
    subject: *const c_char,
    body: *const c_char,
    att_name: *const c_char,
    att_b64: *const c_char,
) -> *mut c_char {
    let to = cstr_to_string(to);
    let cc = cstr_to_string(cc);
    let subject = cstr_to_string(subject);
    let body = cstr_to_string(body);
    let att_name = cstr_to_string(att_name);
    let att_b64 = cstr_to_string(att_b64);
    guard(move || do_compose(&to, &cc, &subject, &body, &att_name, &att_b64))
}

#[no_mangle]
pub extern "C" fn mc_match(raw: *const c_char, query: *const c_char, scope: *const c_char) -> *mut c_char {
    let raw = cstr_to_string(raw);
    let query = cstr_to_string(query);
    let scope = cstr_to_string(scope);
    guard(move || {
        let m = parse(raw.as_bytes());
        let q = query.trim().to_lowercase();
        let sc = if scope.trim().is_empty() { "all" } else { scope.trim() };
        if sc == "unread" {
            let hit = !m.read;
            return json!({"ok": true, "hit": hit, "scope": sc, "detail": if hit { "unread" } else { "read" }});
        }
        if q.is_empty() {
            return json!({"ok": true, "hit": true, "scope": sc, "detail": "empty query matches"});
        }
        let hay = field_of(&m, sc);
        let hit = hay.to_lowercase().contains(&q);
        let pos = hay.to_lowercase().find(&q).unwrap_or(0);
        let start = pos.saturating_sub(24);
        let end = (pos + q.len() + 40).min(hay.len());
        let snip: String = hay.chars().skip(start.min(hay.len())).take(end.saturating_sub(start)).collect();
        json!({"ok": true, "hit": hit, "scope": sc, "offset": pos, "snippet": snip})
    })
}

#[no_mangle]
pub extern "C" fn mc_save_text(path: *const c_char, content: *const c_char) -> *mut c_char {
    let path = cstr_to_string(path);
    let content = cstr_to_string(content);
    guard(move || {
        if path.trim().is_empty() {
            return err("filesDir path unavailable");
        }
        match std::fs::write(&path, content.as_bytes()) {
            Ok(()) => json!({"ok": true, "path": path, "bytes": content.len()}),
            Err(e) => err(format!("write failed: {e}")),
        }
    })
}

#[no_mangle]
pub extern "C" fn mc_free_string(s: *mut c_char) {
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
        mc_free_string(p);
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
        let v = call(mc_version);
        assert_eq!(v["ok"], true);
        assert_eq!(v["upstream_tag"], "v0.19.0");
        assert_eq!(v["crates"][0], "mailcraft-mime");
    }

    #[test]
    fn samples_roundtrip_through_upstream_parse() {
        let _g = lock();
        let s = call(mc_samples);
        assert_eq!(s["ok"], true);
        let msgs = s["messages"].as_array().unwrap();
        assert_eq!(msgs.len(), 6);
        assert!(msgs[0]["raw"].as_str().unwrap().contains("Subject:"));
        let ins = call(|| mc_inspect(cs(msgs[1]["raw"].as_str().unwrap()).as_ptr()));
        assert_eq!(ins["ok"], true);
        assert_eq!(ins["subject"], "Nightly build report: 4/4 green");
        assert_eq!(ins["attachments"].as_array().unwrap().len(), 1);
        assert_eq!(ins["attachments"][0]["name"], "build-report.txt");
        assert_eq!(ins["flag"], "flagged");
    }

    #[test]
    fn compose_builds_real_mime_with_attachment() {
        let _g = lock();
        let r = call(|| {
            mc_compose(
                cs("bob@example.org, carol <carol@example.org>").as_ptr(),
                cs("dave@example.org").as_ptr(),
                cs("Hello from MailCraft").as_ptr(),
                cs("Body line one\nBody line two").as_ptr(),
                cs("note.txt").as_ptr(),
                cs("").as_ptr(),
            )
        });
        assert_eq!(r["ok"], true);
        let eml = r["eml"].as_str().unwrap();
        assert!(eml.contains("Subject:"));
        assert!(eml.contains("MIME-Version: 1.0"));
        assert_eq!(r["roundtrip_subject"], "Hello from MailCraft");
        assert_eq!(r["roundtrip_attachments"], 1);
        let ins = call(|| mc_inspect(cs(eml).as_ptr()));
        assert_eq!(ins["to"].as_array().unwrap().len(), 2);
        assert_eq!(ins["attachments"][0]["mime"], "text/plain");
    }

    #[test]
    fn compose_rejects_missing_address() {
        let _g = lock();
        let r = call(|| mc_compose(cs("nobody").as_ptr(), cs("").as_ptr(), cs("s").as_ptr(), cs("b").as_ptr(), cs("").as_ptr(), cs("").as_ptr()));
        assert_eq!(r["ok"], false);
    }

    #[test]
    fn search_matches_from_subject_body_and_unread() {
        let _g = lock();
        let s = call(mc_samples);
        let raw = s["messages"][0]["raw"].as_str().unwrap().to_string();
        assert_eq!(call(|| mc_match(cs(&raw).as_ptr(), cs("mira").as_ptr(), cs("from").as_ptr()))["hit"], true);
        assert_eq!(call(|| mc_match(cs(&raw).as_ptr(), cs("mailcraft core").as_ptr(), cs("subject").as_ptr()))["hit"], true);
        assert_eq!(call(|| mc_match(cs(&raw).as_ptr(), cs("rfc 5322").as_ptr(), cs("body").as_ptr()))["hit"], true);
        assert_eq!(call(|| mc_match(cs(&raw).as_ptr(), cs("zzz-not-there").as_ptr(), cs("all").as_ptr()))["hit"], false);
        assert_eq!(call(|| mc_match(cs(&raw).as_ptr(), cs("").as_ptr(), cs("unread").as_ptr()))["hit"], true);
    }

    #[test]
    fn attachment_written_to_disk() {
        let _g = lock();
        let s = call(mc_samples);
        let raw = s["messages"][1]["raw"].as_str().unwrap().to_string();
        let p = std::env::temp_dir().join("ac3b-mc-att-test.txt");
        let pp = p.to_string_lossy().to_string();
        let r = call(|| mc_attachment(cs(&raw).as_ptr(), 0, cs(&pp).as_ptr()));
        assert_eq!(r["ok"], true);
        assert_eq!(r["name"], "build-report.txt");
        let on_disk = std::fs::read(&p).unwrap();
        assert_eq!(on_disk.len(), r["size"].as_u64().unwrap() as usize);
        let _ = std::fs::remove_file(&p);
    }
}
