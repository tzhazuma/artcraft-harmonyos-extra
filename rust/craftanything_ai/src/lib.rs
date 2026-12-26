//! C ABI bridge to the vendored upstream Craft Anything AI pipeline (storytold/craft-anything
//! v0.7.0, commit 147ae6fec8af767c5e90dc190794c2610431d52e):
//!
//! * `craft-anything-ai::config` — `AiConfig` / `BackendEntry` / `BackendConfig` (`[[ai.backends]]`
//!   in `config.toml`, saved through `AiHub::save_config`);
//! * `craft-anything-ai::keys` — `KeyStore` (file fallback `ai-keys.toml` in the app `filesDir`);
//! * `craft-anything-ai::http` / `openai` / `anthropic` — real HTTPS calls through `ureq 3`
//!   (rustls + embedded webpki-roots), JSON POST with streamed SSE responses;
//! * `craft-anything-ai::AiHub` — blocking `test_backend`, `list_models`, `check_reachability`
//!   helpers (run on a worker thread from NAPI);
//! * `craft-anything-ai::agent` — the upstream `Conversation` agent loop started with
//!   `AiHub::start(Some(name), false)`: `send` posts a turn to the upstream worker thread and the
//!   bridge drains `AgentEvent`s (`TextDelta`, `Status`, `ToolStarted`, `ToolFinished`, `TurnDone`,
//!   `Error`, `ConsentNeeded`) through `caai_prompt_poll`, accumulating the real assistant reply.
//!
//! No network call is made from host unit tests: they exercise config round-trips, the private key
//! file, request validation and error contracts only.

use craft_anything_ai::{
    AgentEvent, AiHub, BackendConfig, BackendEntry, BackendKind, BackendOptions, Conversation, KeyStore, Role,
};
use craft_anything_engine::{Engine, Session, Settings};
use craft_anything_evidence::ToolError;
use serde_json::{json, Value as Json};
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

pub const UPSTREAM_TAG: &str = "v0.7.0";
pub const UPSTREAM_COMMIT: &str = "147ae6fec8af767c5e90dc190794c2610431d52e";
pub const UPSTREAM_VERSION: &str = "0.7.0";
const CRATES: &[&str] = &[
    "craft-anything-ai",
    "craft-anything-engine",
    "craft-anything-engines",
    "craft-anything-platform",
    "craft-anything-evidence",
    "craft-anything-formats",
];
const TRANSPORT: &str = "ureq 3 + rustls (ring) + embedded webpki-roots; SSE streaming";
const CONSENT_POLICY: &str = "The OpenHarmony app refuses tools that need interactive consent; answer without running that tool.";

fn to_c(s: String) -> *mut c_char {
    match CString::new(s) {
        Ok(c) => c.into_raw(),
        Err(_) => CString::new("{\"ok\":false,\"error\":\"interior NUL\"}").map(CString::into_raw).unwrap_or(std::ptr::null_mut()),
    }
}

fn guard(f: impl FnOnce() -> Json) -> *mut c_char {
    let result = catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| json!({"ok": false, "error": "panic inside Craft Anything AI bridge"}));
    to_c(result.to_string())
}

fn err(msg: impl Into<String>) -> Json {
    json!({"ok": false, "error": msg.into()})
}

fn tool_err(e: ToolError) -> Json {
    json!({
        "ok": false,
        "error": e.message,
        "code": e.code,
        "category": e.category,
        "retryable": e.retryable,
        "remediation": e.remediation,
        "details": e.details,
    })
}

fn cstr(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

fn req_json(p: *const c_char) -> Result<Json, Json> {
    let raw = cstr(p);
    if raw.trim().is_empty() {
        return Err(err("empty request body"));
    }
    serde_json::from_str(&raw).map_err(|e| err(format!("bad request JSON: {e}")))
}

fn sfield(v: &Json, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("").trim().to_string()
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn dir_of(req: &Json) -> Result<PathBuf, Json> {
    let raw = sfield(req, "dir");
    if raw.is_empty() {
        return Err(err("dir (the app filesDir) is required"));
    }
    let dir = PathBuf::from(&raw);
    std::fs::create_dir_all(dir.join("tmp")).map_err(|e| err(format!("cannot create app dir {}: {e}", dir.display())))?;
    Ok(dir)
}

fn kind_of(raw: &str) -> Result<BackendKind, Json> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "openai" => Ok(BackendKind::Openai),
        "openai_compatible" | "openai-compatible" | "compatible" | "custom" | "local" => Ok(BackendKind::OpenaiCompatible),
        "openrouter" => Ok(BackendKind::Openrouter),
        "anthropic" | "claude" => Ok(BackendKind::Anthropic),
        "gemini" => Ok(BackendKind::Gemini),
        "agent_cli" | "agent-cli" | "cli" => Err(err("agent CLI backends (claude-code, codex, ...) are not available in this OpenHarmony app; choose openai, openai_compatible, openrouter, anthropic or gemini")),
        other => Err(err(format!("unknown backend kind {other:?}; use openai, openai_compatible, openrouter, anthropic or gemini"))),
    }
}

fn kind_name(k: BackendKind) -> &'static str {
    match k {
        BackendKind::Anthropic => "anthropic",
        BackendKind::Openai => "openai",
        BackendKind::Openrouter => "openrouter",
        BackendKind::Gemini => "gemini",
        BackendKind::OpenaiCompatible => "openai_compatible",
        BackendKind::AgentCli => "agent_cli",
    }
}

/// Build an upstream `AiHub` rooted in the app's private `filesDir`: settings in
/// `filesDir/config.toml`, fallback keys in `filesDir/ai-keys.toml` (file-only `KeyStore`, no OS
/// keychain on OpenHarmony), temporary engine/project folders under `filesDir`. The process-wide
/// `config_dir` override is pointed at the app folder so upstream helpers never touch `/etc` or a
/// host home directory.
fn build_hub(dir: &Path) -> Result<AiHub, String> {
    let tmp = dir.join("tmp");
    std::fs::create_dir_all(&tmp).map_err(|e| format!("cannot create {}: {e}", tmp.display()))?;
    let _ = craft_anything_engine::settings::set_config_dir_override(dir.to_path_buf());
    std::env::set_var("TMPDIR", &tmp);
    let settings_path = dir.join("config.toml");
    let mut settings = Settings::load_from(&settings_path);
    settings.deep_mode = true;
    settings.engines.only_configured = true;
    settings.engines.store_dir = Some(dir.join("engines"));
    settings.projects_dir = Some(dir.join("projects"));
    let session = Session::new(settings);
    let engine = Engine::shared(session, craft_anything_ai::tools());
    let keys = KeyStore::file_only(dir.join("ai-keys.toml"));
    Ok(AiHub::with_stores(engine, settings_path, keys))
}

// ---------------------------------------------------------------------------------------------
// Config + key persistence
// ---------------------------------------------------------------------------------------------

fn save_config_impl(req: &Json) -> Json {
    let dir = match dir_of(req) {
        Ok(d) => d,
        Err(e) => return e,
    };
    let raw_name = sfield(req, "name");
    let name = if raw_name.is_empty() { "My AI".to_string() } else { raw_name };
    let raw_kind = sfield(req, "kind");
    let kind_text = if raw_kind.is_empty() { "openai".to_string() } else { raw_kind };
    let kind = match kind_of(&kind_text) {
        Ok(k) => k,
        Err(e) => return e,
    };
    let model = sfield(req, "model");
    let base_url = sfield(req, "base_url");
    let api_key = sfield(req, "api_key");

    let hub = match build_hub(&dir) {
        Ok(h) => h,
        Err(e) => return err(e),
    };
    let mut cfg = hub.config();
    cfg.upsert(BackendEntry {
        config: BackendConfig {
            name: name.clone(),
            kind,
            model: model.clone(),
            base_url: if base_url.is_empty() { None } else { Some(base_url.clone()) },
            ssh_host: None,
            enabled: true,
        },
        options: BackendOptions::default(),
    });
    cfg.roles.insert("lead".to_string(), name.clone());
    cfg.fallback_chain = vec![name.clone()];
    if let Err(e) = hub.save_config(&cfg) {
        return tool_err(e);
    }
    let key_path = dir.join("ai-keys.toml");
    let keys = KeyStore::file_only(key_path.clone());
    let mut key_store = String::new();
    if !api_key.is_empty() {
        match keys.set(&name, &api_key) {
            Ok(dest) => key_store = dest.to_string(),
            Err(e) => return tool_err(e),
        }
    }
    reset_chat_state();
    let settings_path = dir.join("config.toml");
    let text = std::fs::read_to_string(&settings_path).unwrap_or_default();
    let excerpt: String = text.chars().take(1200).collect();
    let key_saved = keys.get(&name).is_some();
    let key_hint: String = match keys.get(&name) {
        Some(k) if k.len() > 8 => format!("{}…{}", &k[..3], &k[k.len() - 4..]),
        Some(_) => "set".to_string(),
        None => String::new(),
    };
    json!({
        "ok": true,
        "name": name,
        "kind": kind_name(kind),
        "model": model,
        "base_url": base_url,
        "key_store": key_store,
        "key_saved": key_saved,
        "key_hint": key_hint,
        "settings_path": settings_path.to_string_lossy(),
        "keys_path": key_path.to_string_lossy(),
        "config_excerpt": excerpt,
    })
}

fn list_models_impl(req: &Json) -> Json {
    let dir = match dir_of(req) {
        Ok(d) => d,
        Err(e) => return e,
    };
    let name = sfield(req, "name");
    if name.is_empty() {
        return err("backend name is required");
    }
    let hub = match build_hub(&dir) {
        Ok(h) => h,
        Err(e) => return err(e),
    };
    match hub.list_models(&name) {
        Ok(models) => {
            let count = models.len();
            json!({"ok": true, "name": name, "count": count, "models": models})
        }
        Err(e) => tool_err(e),
    }
}

fn test_backend_impl(req: &Json) -> Json {
    let dir = match dir_of(req) {
        Ok(d) => d,
        Err(e) => return e,
    };
    let name = sfield(req, "name");
    if name.is_empty() {
        return err("backend name is required");
    }
    let hub = match build_hub(&dir) {
        Ok(h) => h,
        Err(e) => return err(e),
    };
    match hub.test_backend(&name) {
        Ok(report) => {
            let value = serde_json::to_value(&report).unwrap_or(Json::Null);
            json!({
                "ok": true,
                "backend": report.backend,
                "model": report.model,
                "latency_ms": report.latency_ms,
                "reply": report.reply,
                "version_only": report.version_only,
                "billing": report.billing,
                "report": value,
            })
        }
        Err(e) => tool_err(e),
    }
}

fn check_reachability_impl(req: &Json) -> Json {
    let dir = match dir_of(req) {
        Ok(d) => d,
        Err(e) => return e,
    };
    let hub = match build_hub(&dir) {
        Ok(h) => h,
        Err(e) => return err(e),
    };
    let results = hub.check_reachability();
    let entries: Vec<Json> = results
        .into_iter()
        .map(|(name, r)| match r {
            Ok(ms) => json!({"name": name, "ok": true, "latency_ms": ms, "error": ""}),
            Err(why) => json!({"name": name, "ok": false, "latency_ms": null, "error": why}),
        })
        .collect();
    json!({"ok": true, "count": entries.len(), "entries": entries})
}

// ---------------------------------------------------------------------------------------------
// Agent conversation (upstream AiHub + ApiConversation worker thread)
// ---------------------------------------------------------------------------------------------

#[derive(Default)]
struct ChatAcc {
    active: bool,
    busy: bool,
    backend: String,
    model: String,
    prompt: String,
    reply: String,
    statuses: Vec<String>,
    tools: Vec<Json>,
    turn_done: Option<Json>,
    error: Option<String>,
    remediation: Option<String>,
    log_path: Option<String>,
    started_ms: u64,
    elapsed_ms: u64,
    turns: u32,
    input_tokens: u64,
    output_tokens: u64,
    consent_refused: u32,
    event_count: u32,
}

impl ChatAcc {
    fn begin(&mut self, backend: &str, model: &str, prompt: &str) {
        self.active = true;
        self.busy = true;
        self.backend = backend.to_string();
        self.model = model.to_string();
        self.prompt = prompt.to_string();
        self.reply.clear();
        self.statuses.clear();
        self.tools.clear();
        self.turn_done = None;
        self.error = None;
        self.remediation = None;
        self.log_path = None;
        self.started_ms = now_ms();
        self.elapsed_ms = 0;
        self.consent_refused = 0;
        self.event_count = 0;
    }
}

struct ChatState {
    dir: String,
    name: String,
    _hub: AiHub,
    conv: Option<Box<dyn Conversation>>,
    acc: ChatAcc,
}

static CHAT: Mutex<Option<ChatState>> = Mutex::new(None);

fn chat_lock() -> MutexGuard<'static, Option<ChatState>> {
    CHAT.lock().unwrap_or_else(PoisonError::into_inner)
}

fn reset_chat_state() {
    if let Some(mut old) = chat_lock().take() {
        if let Some(conv) = old.conv.as_mut() {
            conv.stop();
        }
    }
}

fn handle_event(acc: &mut ChatAcc, conv: &mut Box<dyn Conversation>, ev: AgentEvent) {
    acc.event_count = acc.event_count.saturating_add(1);
    match ev {
        AgentEvent::TextDelta { text } => acc.reply.push_str(&text),
        AgentEvent::Status { text } => acc.statuses.push(text),
        AgentEvent::Output { text } => acc.statuses.push(format!("output: {text}")),
        AgentEvent::Raw { .. } => {}
        AgentEvent::ToolStarted { call_id, tool, input } => {
            let preview: String = input.to_string().chars().take(200).collect();
            acc.tools.push(json!({"state": "started", "call_id": call_id, "tool": tool, "input": preview}));
        }
        AgentEvent::ToolFinished { call_id, tool, ok, summary, evidence_id } => {
            let summary: String = summary.chars().take(300).collect();
            acc.tools.push(json!({"state": "finished", "call_id": call_id, "tool": tool, "ok": ok, "summary": summary, "evidence_id": evidence_id}));
        }
        AgentEvent::ConsentNeeded { call_id, tool, title, explanation } => {
            conv.refuse_consent(&call_id, CONSENT_POLICY);
            acc.consent_refused = acc.consent_refused.saturating_add(1);
            acc.tools.push(json!({"state": "consent_refused", "call_id": call_id, "tool": tool, "title": title, "explanation": explanation}));
        }
        AgentEvent::TurnDone { backend, input_tokens, output_tokens, tokens_unknown, cost_usd, cost_is_estimate } => {
            acc.busy = false;
            acc.turns = acc.turns.saturating_add(1);
            acc.input_tokens = acc.input_tokens.saturating_add(input_tokens);
            acc.output_tokens = acc.output_tokens.saturating_add(output_tokens);
            acc.elapsed_ms = now_ms().saturating_sub(acc.started_ms);
            acc.turn_done = Some(json!({
                "backend": backend,
                "input_tokens": input_tokens,
                "output_tokens": output_tokens,
                "tokens_unknown": tokens_unknown,
                "cost_usd": cost_usd,
                "cost_is_estimate": cost_is_estimate,
            }));
        }
        AgentEvent::Error { message, remediation, log } => {
            acc.busy = false;
            acc.error = Some(message);
            acc.remediation = remediation;
            acc.log_path = log.map(|p| p.to_string_lossy().into_owned());
            acc.elapsed_ms = now_ms().saturating_sub(acc.started_ms);
        }
    }
    if acc.statuses.len() > 40 {
        let drop_n = acc.statuses.len() - 40;
        acc.statuses.drain(0..drop_n);
    }
    if acc.tools.len() > 60 {
        let drop_n = acc.tools.len() - 60;
        acc.tools.drain(0..drop_n);
    }
    if acc.reply.len() > 24_000 {
        let mut cut = acc.reply.len() - 24_000;
        while cut < acc.reply.len() && !acc.reply.is_char_boundary(cut) {
            cut += 1;
        }
        acc.reply.drain(0..cut);
    }
}

fn chat_json(acc: &ChatAcc, busy: bool, dir: &str, name: &str) -> Json {
    json!({
        "ok": true,
        "active": acc.active,
        "busy": busy,
        "backend": acc.backend,
        "name": name,
        "dir": dir,
        "model": acc.model,
        "prompt": acc.prompt,
        "reply": acc.reply,
        "statuses": acc.statuses,
        "tools": acc.tools,
        "turn_done": acc.turn_done,
        "error": acc.error.clone().unwrap_or_default(),
        "remediation": acc.remediation.clone().unwrap_or_default(),
        "log_path": acc.log_path.clone().unwrap_or_default(),
        "started_ms": acc.started_ms,
        "elapsed_ms": if busy { now_ms().saturating_sub(acc.started_ms) } else { acc.elapsed_ms },
        "turns": acc.turns,
        "input_tokens": acc.input_tokens,
        "output_tokens": acc.output_tokens,
        "consent_refused": acc.consent_refused,
        "event_count": acc.event_count,
    })
}

fn empty_chat_json() -> Json {
    chat_json(&ChatAcc::default(), false, "", "")
}

fn prompt_start_impl(req: Json) -> Json {
    let dir = match dir_of(&req) {
        Ok(d) => d,
        Err(e) => return e,
    };
    let name = sfield(&req, "name");
    let prompt = sfield(&req, "prompt");
    if prompt.is_empty() {
        return err("prompt is empty");
    }
    let key = dir.to_string_lossy().into_owned();
    let mut guard = chat_lock();
    let reuse = !name.is_empty() && matches!(guard.as_ref(), Some(st) if st.dir == key && st.name == name && st.conv.is_some());
    if reuse {
        let st = match guard.as_mut() {
            Some(s) => s,
            None => return err("chat state vanished"),
        };
        let (model, backend) = (st.acc.model.clone(), st.name.clone());
        st.acc.begin(&backend, &model, &prompt);
        if let Some(conv) = st.conv.as_mut() {
            conv.send(&prompt);
        }
        return json!({"ok": true, "started": true, "reused": true, "backend": backend, "model": model, "dir": st.dir});
    }
    if let Some(mut old) = guard.take() {
        if let Some(conv) = old.conv.as_mut() {
            conv.stop();
        }
    }
    let hub = match build_hub(&dir) {
        Ok(h) => h,
        Err(e) => return err(e),
    };
    let cfg = hub.config();
    let chosen = if name.is_empty() {
        match cfg.backend_for(Role::Lead) {
            Some(e) => e.config.name.clone(),
            None => return err("No AI backend is configured yet; save a backend first."),
        }
    } else {
        name.clone()
    };
    let model = cfg.get(&chosen).map(|e| e.config.model.clone()).unwrap_or_default();
    let kind = cfg.get(&chosen).map(|e| kind_name(e.config.kind)).unwrap_or("");
    let mut conv = match hub.start(Some(chosen.as_str()), false) {
        Ok(c) => c,
        Err(e) => return tool_err(e),
    };
    let mut acc = ChatAcc::default();
    acc.begin(&chosen, &model, &prompt);
    conv.send(&prompt);
    *guard = Some(ChatState { dir: key.clone(), name: chosen.clone(), _hub: hub, conv: Some(conv), acc });
    json!({"ok": true, "started": true, "reused": false, "backend": chosen, "model": model, "kind": kind, "dir": key})
}

fn prompt_poll_impl() -> Json {
    let mut guard = chat_lock();
    let st = match guard.as_mut() {
        Some(s) => s,
        None => return empty_chat_json(),
    };
    let mut events: Vec<AgentEvent> = Vec::new();
    let ChatState { dir, name, conv, acc, .. } = st;
    if let Some(c) = conv.as_mut() {
        events = c.poll();
    }
    for ev in events {
        if let Some(c) = conv.as_mut() {
            handle_event(acc, c, ev);
        }
    }
    let busy = conv.as_ref().map(|c| c.is_busy()).unwrap_or(false);
    acc.busy = busy;
    if acc.active && !busy && acc.elapsed_ms == 0 {
        acc.elapsed_ms = now_ms().saturating_sub(acc.started_ms);
    }
    let mut out = chat_json(acc, busy, dir, name);
    if let Some(obj) = out.as_object_mut() {
        obj.insert("ok".into(), Json::Bool(true));
    }
    out
}

fn prompt_stop_impl() -> Json {
    let mut guard = chat_lock();
    if let Some(st) = guard.as_mut() {
        let ChatState { conv, acc, .. } = st;
        if let Some(c) = conv.as_mut() {
            c.stop();
        }
        acc.busy = false;
        if acc.active && acc.elapsed_ms == 0 {
            acc.elapsed_ms = now_ms().saturating_sub(acc.started_ms);
        }
    }
    json!({"ok": true, "stopped": true})
}

// ---------------------------------------------------------------------------------------------
// C ABI entry points
// ---------------------------------------------------------------------------------------------

#[no_mangle]
pub extern "C" fn caai_version() -> *mut c_char {
    guard(|| {
        json!({
            "ok": true,
            "bridge": "craftanything-ai-ohos-bridge",
            "version": UPSTREAM_VERSION,
            "upstream_tag": UPSTREAM_TAG,
            "upstream_commit": UPSTREAM_COMMIT,
            "crates": CRATES,
            "transport": TRANSPORT,
            "ai_crate": "craft-anything-ai",
            "backends": ["openai", "openai_compatible", "openrouter", "anthropic", "gemini"],
            "pipeline": "AiHub + ApiConversation agent loop (worker thread) + KeyStore file fallback",
        })
    })
}

#[no_mangle]
pub extern "C" fn caai_config_save(body: *const c_char) -> *mut c_char {
    guard(|| match req_json(body) {
        Ok(req) => save_config_impl(&req),
        Err(e) => e,
    })
}

#[no_mangle]
pub extern "C" fn caai_list_models(body: *const c_char) -> *mut c_char {
    guard(|| match req_json(body) {
        Ok(req) => list_models_impl(&req),
        Err(e) => e,
    })
}

#[no_mangle]
pub extern "C" fn caai_test_backend(body: *const c_char) -> *mut c_char {
    guard(|| match req_json(body) {
        Ok(req) => test_backend_impl(&req),
        Err(e) => e,
    })
}

#[no_mangle]
pub extern "C" fn caai_check_reachability(body: *const c_char) -> *mut c_char {
    guard(|| match req_json(body) {
        Ok(req) => check_reachability_impl(&req),
        Err(e) => e,
    })
}

#[no_mangle]
pub extern "C" fn caai_prompt_start(body: *const c_char) -> *mut c_char {
    guard(|| match req_json(body) {
        Ok(req) => prompt_start_impl(req),
        Err(e) => e,
    })
}

#[no_mangle]
pub extern "C" fn caai_prompt_poll() -> *mut c_char {
    guard(prompt_poll_impl)
}

#[no_mangle]
pub extern "C" fn caai_prompt_stop() -> *mut c_char {
    guard(prompt_stop_impl)
}

#[no_mangle]
pub extern "C" fn caai_reset() -> *mut c_char {
    guard(|| {
        reset_chat_state();
        json!({"ok": true, "reset": true})
    })
}

#[no_mangle]
pub extern "C" fn caai_free_string(p: *mut c_char) {
    if !p.is_null() {
        unsafe {
            drop(CString::from_raw(p));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let unique = now_ms();
        let dir = std::env::temp_dir().join(format!("caai-bridge-{}-{}-{}", std::process::id(), tag, unique));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn call(f: impl FnOnce() -> *mut c_char) -> Json {
        let p = f();
        let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
        caai_free_string(p);
        serde_json::from_str(&s).unwrap()
    }

    fn call_body(f: impl FnOnce(*const c_char) -> *mut c_char, body: &Json) -> Json {
        let c = CString::new(body.to_string()).unwrap();
        call(|| f(c.as_ptr()))
    }

    #[test]
    fn version_reports_pinned_upstream_commit() {
        let v = call(caai_version);
        assert_eq!(v["ok"], true, "{v}");
        assert_eq!(v["upstream_tag"], "v0.7.0");
        assert_eq!(v["upstream_commit"], "147ae6fec8af767c5e90dc190794c2610431d52e");
        assert_eq!(v["crates"][0], "craft-anything-ai");
        assert!(v["transport"].as_str().unwrap().contains("rustls"));
    }

    #[test]
    fn kinds_map_to_upstream_backend_kinds() {
        assert_eq!(kind_of("openai").unwrap(), BackendKind::Openai);
        assert_eq!(kind_of("OpenAI").unwrap(), BackendKind::Openai);
        assert_eq!(kind_of("anthropic").unwrap(), BackendKind::Anthropic);
        assert_eq!(kind_of("openrouter").unwrap(), BackendKind::Openrouter);
        assert_eq!(kind_of("openai_compatible").unwrap(), BackendKind::OpenaiCompatible);
        assert_eq!(kind_of("gemini").unwrap(), BackendKind::Gemini);
        assert!(kind_of("agent_cli").is_err());
        assert!(kind_of("bogus").is_err());
        assert_eq!(kind_name(BackendKind::OpenaiCompatible), "openai_compatible");
    }

    #[test]
    fn save_config_round_trips_through_upstream_ai_config_and_private_key_file() {
        let d = temp_dir("cfg");
        let body = json!({
            "dir": d.to_string_lossy(),
            "name": "DeepSeek",
            "kind": "openai",
            "model": "deepseek-chat",
            "base_url": "https://api.deepseek.com/v1",
            "api_key": "sk-test-0123456789",
        });
        let r = call_body(caai_config_save, &body);
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["kind"], "openai");
        assert_eq!(r["key_store"], "file");
        assert_eq!(r["key_saved"], true);
        assert!(r["key_hint"].as_str().unwrap().starts_with("sk-"));
        assert!(!r["key_hint"].as_str().unwrap().contains("0123456789"), "key hint must not leak the key: {r}");

        let settings = std::fs::read_to_string(d.join("config.toml")).unwrap();
        assert!(settings.contains("[[ai.backends]]"), "{settings}");
        assert!(settings.contains("kind = \"openai\""), "{settings}");
        assert!(settings.contains("deepseek-chat"), "{settings}");
        assert!(settings.contains("https://api.deepseek.com/v1"), "{settings}");

        let keys_text = std::fs::read_to_string(d.join("ai-keys.toml")).unwrap();
        assert!(keys_text.contains("DeepSeek"), "{keys_text}");
        assert!(keys_text.contains("sk-test-0123456789"), "{keys_text}");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::metadata(d.join("ai-keys.toml")).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "fallback key file must be owner-only");
        }

        // Read back through the real upstream AiHub/AiConfig and KeyStore::resolve.
        let hub = build_hub(&d).unwrap();
        let cfg = hub.config();
        let entry = cfg.get("DeepSeek").expect("saved backend is read back by upstream AiConfig");
        assert_eq!(entry.config.kind, BackendKind::Openai);
        assert_eq!(entry.config.model, "deepseek-chat");
        assert_eq!(entry.config.base_url.as_deref(), Some("https://api.deepseek.com/v1"));
        assert!(entry.config.enabled);
        let store = KeyStore::file_only(d.join("ai-keys.toml"));
        assert_eq!(store.resolve("DeepSeek", BackendKind::Openai).as_deref(), Some("sk-test-0123456789"));

        // Replacing the same backend keeps one entry (upstream AiConfig::upsert) and updates the key.
        let body2 = json!({
            "dir": d.to_string_lossy(),
            "name": "DeepSeek",
            "kind": "openai_compatible",
            "model": "deepseek-reasoner",
            "base_url": "https://api.deepseek.com/v1",
            "api_key": "",
        });
        let r2 = call_body(caai_config_save, &body2);
        assert_eq!(r2["ok"], true, "{r2}");
        let hub = build_hub(&d).unwrap();
        let cfg = hub.config();
        assert_eq!(cfg.backends.len(), 1, "upsert replaced the backend in place");
        let entry = cfg.get("DeepSeek").unwrap();
        assert_eq!(entry.config.kind, BackendKind::OpenaiCompatible);
        assert_eq!(entry.config.model, "deepseek-reasoner");
        // Empty api_key leaves the previously stored key in place.
        assert_eq!(store.resolve("DeepSeek", BackendKind::Openai).as_deref(), Some("sk-test-0123456789"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn anthropic_backend_saves_with_its_base_url() {
        let d = temp_dir("anth");
        let body = json!({
            "dir": d.to_string_lossy(),
            "name": "Claude",
            "kind": "anthropic",
            "model": "claude-sonnet-4-5",
            "base_url": "https://api.anthropic.com/v1",
            "api_key": "sk-ant-test-key",
        });
        let r = call_body(caai_config_save, &body);
        assert_eq!(r["ok"], true, "{r}");
        let hub = build_hub(&d).unwrap();
        let entry = hub.config().get("Claude").cloned().unwrap();
        assert_eq!(entry.config.kind, BackendKind::Anthropic);
        assert_eq!(entry.config.model, "claude-sonnet-4-5");
        assert_eq!(entry.config.base_url.as_deref(), Some("https://api.anthropic.com/v1"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn invalid_requests_fail_without_network() {
        let d = temp_dir("bad");
        let bad_kind = call_body(caai_config_save, &json!({"dir": d.to_string_lossy(), "name": "X", "kind": "bogus"}));
        assert_eq!(bad_kind["ok"], false, "{bad_kind}");
        assert!(bad_kind["error"].as_str().unwrap().contains("unknown backend kind"));
        let no_dir = call_body(caai_config_save, &json!({"name": "X", "kind": "openai"}));
        assert_eq!(no_dir["ok"], false, "{no_dir}");
        assert!(no_dir["error"].as_str().unwrap().contains("dir"));
        let empty_body = call(|| caai_config_save(std::ptr::null()));
        assert_eq!(empty_body["ok"], false, "{empty_body}");
        let bad_json = CString::new("{not json").unwrap();
        let bad = call(|| caai_config_save(bad_json.as_ptr()));
        assert_eq!(bad["ok"], false, "{bad}");
        assert!(bad["error"].as_str().unwrap().contains("bad request JSON"));

        let missing_test = call_body(caai_test_backend, &json!({"dir": d.to_string_lossy(), "name": "NoSuchBackend"}));
        assert_eq!(missing_test["ok"], false, "{missing_test}");
        assert!(missing_test["error"].as_str().unwrap().contains("No AI backend named"), "{missing_test}");
        let missing_models = call_body(caai_list_models, &json!({"dir": d.to_string_lossy(), "name": "NoSuchBackend"}));
        assert_eq!(missing_models["ok"], false, "{missing_models}");
        let reach = call_body(caai_check_reachability, &json!({"dir": d.to_string_lossy()}));
        assert_eq!(reach["ok"], true, "{reach}");
        assert_eq!(reach["count"], 0, "no enabled backends: nothing probed: {reach}");
        let start_missing = call_body(caai_prompt_start, &json!({"dir": d.to_string_lossy(), "name": "", "prompt": "hi"}));
        assert_eq!(start_missing["ok"], false, "{start_missing}");
        assert!(start_missing["error"].as_str().unwrap().contains("No AI backend is configured"), "{start_missing}");
        let empty_prompt = call_body(caai_prompt_start, &json!({"dir": d.to_string_lossy(), "name": "X", "prompt": "  "}));
        assert_eq!(empty_prompt["ok"], false, "{empty_prompt}");
        let poll = call(caai_prompt_poll);
        assert_eq!(poll["ok"], true, "{poll}");
        assert_eq!(poll["busy"], false, "{poll}");
        assert_eq!(poll["reply"], "", "{poll}");
        let _ = std::fs::remove_dir_all(&d);
    }
}
