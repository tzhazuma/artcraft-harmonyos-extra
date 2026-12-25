//! C ABI bridge to the vendored upstream `boxcraft-model` crate (storytold/boxcraft main,
//! commit e6a3e069dc78a352d3585b8d2c355f715f72a204). Every validation, firmware check, balloon
//! floor, data-disk slot limit, snapshot hardware capture/restore, CPU affinity parse/format and
//! library naming decision is made by the real upstream model; the bridge only maps JSON to it.

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};

use boxcraft_model::{
    agent_by_default, balloon_floor_mib, format_cpu_affinity, parse_cpu_affinity, utc_label, Architecture, BootMenu, BootOrder, Clock,
    CpuModel, CpuPriority, Definition, DiskController, DisplayAdapter, Firmware, GuestReset, HostSleep, Library, Machine, MachineId,
    Network, NetworkCard, Processor, SecureBoot, Serial, SnapshotHardware,
};
use serde::Deserialize;
use serde_json::{json, Value as Json};

pub const UPSTREAM_TAG: &str = "main";
pub const UPSTREAM_COMMIT: &str = "e6a3e069dc78a352d3585b8d2c355f715f72a204";
pub const UPSTREAM_VERSION: &str = "0.1.0";
const CRATES: &[&str] = &["boxcraft-model"];

fn to_c(s: String) -> *mut c_char {
    match CString::new(s) {
        Ok(c) => c.into_raw(),
        Err(_) => CString::new("{\"ok\":false,\"error\":\"interior NUL\"}").map(CString::into_raw).unwrap_or(std::ptr::null_mut()),
    }
}

fn guard(f: impl FnOnce() -> Json) -> *mut c_char {
    let result = catch_unwind(AssertUnwindSafe(f))
        .unwrap_or_else(|_| json!({"ok": false, "error": "panic inside boxcraft-model"}));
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

fn parse_body(p: *const c_char) -> Result<Json, Json> {
    let raw = cstr(p);
    if raw.trim().is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_str(&raw).map_err(|e| err(format!("bad request JSON: {e}")))
}

/// The subset of `boxcraft_model::Definition` the ArkUI form edits. Everything else keeps the
/// upstream default (which is exactly how the upstream CLI builds a new machine).
#[derive(Clone, Deserialize)]
#[serde(default)]
struct ConfigIn {
    name: String,
    guest: String,
    cpus: u16,
    memory_mib: u32,
    disk_gib: u32,
    network: Network,
    bridge: String,
    architecture: Architecture,
    firmware: Firmware,
    display: DisplayAdapter,
    monitors: u8,
    auto_snapshots: u8,
    processor: Processor,
    tpm: bool,
    secure_boot: SecureBoot,
    sound: bool,
    microphone: bool,
    balloon: bool,
    overcommit: bool,
    network_delay_ms: u16,
    notes: String,
    group: String,
    favorite: bool,
    autostart: bool,
    clock: Clock,
    idle_pause_minutes: Option<u16>,
    watchdog: bool,
    boot_menu: BootMenu,
    boot_order: BootOrder,
    network_card: NetworkCard,
    disk_controller: DiskController,
    guest_agent: Option<bool>,
    rng: bool,
    vram_mib: Option<u32>,
    cpu_affinity: String,
    cpu_priority: CpuPriority,
    guest_reset: GuestReset,
    host_sleep: HostSleep,
}

impl Default for ConfigIn {
    fn default() -> Self {
        let d = Definition::default();
        ConfigIn {
            name: d.name,
            guest: d.guest,
            cpus: d.cpus,
            memory_mib: d.memory_mib,
            disk_gib: d.disk_gib,
            network: d.network,
            bridge: d.bridge,
            architecture: d.architecture,
            firmware: d.firmware,
            display: d.display,
            monitors: d.monitors,
            auto_snapshots: d.auto_snapshots,
            processor: d.processor,
            tpm: d.tpm,
            secure_boot: d.secure_boot,
            sound: d.sound,
            microphone: d.microphone,
            balloon: d.balloon,
            overcommit: d.overcommit,
            network_delay_ms: d.network_delay_ms,
            notes: d.notes,
            group: d.group,
            favorite: d.favorite,
            autostart: d.autostart,
            clock: d.clock,
            idle_pause_minutes: d.idle_pause_minutes,
            watchdog: d.watchdog,
            boot_menu: d.boot_menu,
            boot_order: d.boot_order,
            network_card: d.network_card,
            disk_controller: d.disk_controller,
            guest_agent: d.guest_agent,
            rng: d.rng,
            vram_mib: d.vram_mib,
            cpu_affinity: String::new(),
            cpu_priority: d.cpu_priority,
            guest_reset: d.guest_reset,
            host_sleep: d.host_sleep,
        }
    }
}

fn build_definition(c: &ConfigIn) -> Result<Definition, String> {
    let affinity = match parse_cpu_affinity(&c.cpu_affinity) {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    let mut d = Definition::default();
    d.name = c.name.clone();
    d.guest = c.guest.clone();
    d.cpus = c.cpus;
    d.memory_mib = c.memory_mib;
    d.disk_gib = c.disk_gib;
    d.network = c.network;
    d.bridge = c.bridge.clone();
    d.architecture = c.architecture;
    d.firmware = c.firmware;
    d.display = c.display;
    d.monitors = c.monitors;
    d.auto_snapshots = c.auto_snapshots;
    d.processor = c.processor;
    d.tpm = c.tpm;
    d.secure_boot = c.secure_boot;
    d.sound = c.sound;
    d.microphone = c.microphone;
    d.balloon = c.balloon;
    d.overcommit = c.overcommit;
    d.network_delay_ms = c.network_delay_ms;
    d.notes = c.notes.clone();
    d.group = c.group.clone();
    d.favorite = c.favorite;
    d.autostart = c.autostart;
    d.clock = c.clock;
    d.idle_pause_minutes = c.idle_pause_minutes;
    d.watchdog = c.watchdog;
    d.boot_menu = c.boot_menu;
    d.boot_order = c.boot_order;
    d.network_card = c.network_card;
    d.disk_controller = c.disk_controller;
    d.guest_agent = c.guest_agent;
    d.rng = c.rng;
    d.vram_mib = c.vram_mib;
    d.cpu_affinity = affinity;
    d.cpu_priority = c.cpu_priority;
    d.guest_reset = c.guest_reset;
    d.host_sleep = c.host_sleep;
    Ok(d)
}

fn config_in(v: &Json) -> Result<ConfigIn, Json> {
    serde_json::from_value::<ConfigIn>(v.clone()).map_err(|e| err(format!("bad config: {e}")))
}

fn empty_machine(id: MachineId, config: Definition) -> Machine {
    Machine { id, config, disk: None, forwards: Vec::new(), shares: Vec::new(), data_disks: Vec::new(), created: None }
}

fn derived(d: &Definition, host_allows: bool) -> Json {
    let m = empty_machine(MachineId::from_u128(1), d.clone());
    json!({
        "legacy_pc": d.legacy_pc(),
        "agent_channel": d.agent_channel(),
        "agent_by_default": agent_by_default(&d.guest),
        "balloon_floor_mib": balloon_floor_mib(d.memory_mib),
        "data_disk_limit": m.data_disk_limit(),
        "cpu_affinity_text": format_cpu_affinity(&d.cpu_affinity),
        "virtualization_exposed": d.processor.exposes_virtualization(host_allows),
        "cpu_priority_nice": d.cpu_priority.nice_increment(),
        "network_label": d.network.label(),
        "architecture_label": d.architecture.label(),
        "architecture_resolved": serde_json::to_value(d.architecture.resolved()).unwrap_or(Json::Null),
        "firmware_label": d.firmware.label(),
        "display_label": d.display.label(),
        "cpu_model_label": d.processor.model.label(),
        "cpu_model_emulated": d.processor.model.emulated_label(),
        "network_card_device": d.network_card.device(),
        "secure_boot_label": d.secure_boot.label(),
        "clock_label": d.clock.label(),
        "host_sleep_label": d.host_sleep.label(),
        "guest_reset_label": d.guest_reset.label(),
        "data_disks_used": 0,
        "data_disks_free": m.data_disk_limit(),
    })
}

fn validate_fields(d: &Definition, lib: &Library, label_suffix: &str) -> Json {
    let v = d.validate();
    let fw = d.check_firmware();
    let lv = lib.validate();
    json!({
        "valid": v.is_ok(),
        "error": v.as_ref().err().map(|e| e.to_string()).unwrap_or_default(),
        "firmware_ok": fw.is_ok(),
        "firmware_error": fw.as_ref().err().map(|e| e.to_string()).unwrap_or_default(),
        "library_valid": lv.is_ok(),
        "library_error": if lib.machines.is_empty() { String::new() } else { lv.as_ref().err().map(|e| e.to_string()).unwrap_or_default() },
        "existing": {
            "count": lib.machines.len(),
            "has_name": lib.has_name(&d.name),
            "free_name": lib.free_name(&d.name),
        },
        "note": label_suffix,
    })
}

#[no_mangle]
pub extern "C" fn box_version() -> *mut c_char {
    guard(|| {
        json!({
            "ok": true,
            "bridge": "boxcraft-ohos-bridge",
            "version": UPSTREAM_VERSION,
            "upstream_tag": UPSTREAM_TAG,
            "upstream_commit": UPSTREAM_COMMIT,
            "crates": CRATES,
            "model_version": env!("CARGO_PKG_VERSION"),
        })
    })
}

fn choices<T: serde::Serialize>(all: &[T], label: fn(T) -> &'static str) -> Json
where
    T: Copy,
{
    Json::Array(
        all.iter()
            .map(|v| json!({"value": serde_json::to_value(v).unwrap_or(Json::Null), "label": label(*v)}))
            .collect(),
    )
}

#[no_mangle]
pub extern "C" fn box_choices() -> *mut c_char {
    guard(|| {
        json!({
            "ok": true,
            "networks": choices(&Network::ALL, Network::label),
            "architectures": choices(Architecture::ALL, Architecture::label),
            "firmwares": choices(Firmware::ALL, Firmware::label),
            "displays": choices(DisplayAdapter::ALL, DisplayAdapter::label),
            "cpu_models": choices(CpuModel::ALL, CpuModel::label),
            "cpu_priorities": choices(CpuPriority::ALL, CpuPriority::label),
            "guest_resets": choices(GuestReset::ALL, GuestReset::label),
            "host_sleeps": choices(HostSleep::ALL, HostSleep::label),
            "boot_menus": choices(BootMenu::ALL, BootMenu::label),
            "boot_orders": choices(BootOrder::ALL, BootOrder::label),
            "serials": choices(Serial::ALL, Serial::label),
            "secure_boots": choices(SecureBoot::ALL, SecureBoot::label),
            "clocks": choices(Clock::ALL, Clock::label),
            "network_cards": choices(NetworkCard::ALL, NetworkCard::label),
            "disk_controllers": choices(DiskController::ALL, DiskController::label),
            "vram_choices_mib": Definition::VRAM_CHOICES_MIB,
            "max_auto_snapshots": Definition::MAX_AUTO_SNAPSHOTS,
            "max_network_delay_ms": Definition::MAX_NETWORK_DELAY_MS,
            "max_bridge_chars": Definition::MAX_BRIDGE_CHARS,
            "max_cpu_affinity": Definition::MAX_CPU_AFFINITY,
            "max_host_cpu": Definition::MAX_HOST_CPU,
            "max_idle_pause_minutes": Definition::MAX_IDLE_PAUSE_MINUTES,
            "max_vga_vram_mib": Definition::MAX_VGA_VRAM_MIB,
            "default": serde_json::to_value(Definition::default()).unwrap_or(Json::Null),
        })
    })
}

/// Request: `{config:{...ConfigIn}, host_allows:bool, existing_names:[string], seconds:u64}`.
/// Validates through `Definition::validate` + `check_firmware`, derives model facts and checks
/// the name against a `Library` built from `existing_names`.
#[no_mangle]
pub extern "C" fn box_evaluate(body: *const c_char) -> *mut c_char {
    guard(|| {
        let req = match parse_body(body) {
            Ok(v) => v,
            Err(e) => return e,
        };
        let mut c = config_in(req.get("config").unwrap_or(&json!({}))).unwrap_or_default();
        if req.get("config").is_none() {
            let _ = c.name.len();
        }
        let host_allows = req.get("host_allows").and_then(|v| v.as_bool()).unwrap_or(true);
        let seconds = req.get("seconds").and_then(|v| v.as_u64()).unwrap_or(0);
        let names: Vec<String> = req
            .get("existing_names")
            .and_then(|v| serde_json::from_value::<Vec<String>>(v.clone()).ok())
            .unwrap_or_default();
        let mut d = match build_definition(&c) {
            Ok(d) => d,
            Err(e) => return json!({"ok": false, "error": e}),
        };
        if d.name.is_empty() {
            d.name = "New Machine".into();
        }
        let mut lib = Library::default();
        for (i, n) in names.iter().enumerate() {
            lib.machines.push(empty_machine(MachineId::from_u128(i as u128 + 1), Definition { name: n.clone(), ..Definition::default() }));
        }
        let mut fields = validate_fields(&d, &lib, "");
        if let Some(obj) = fields.as_object_mut() {
            obj.insert("ok".into(), Json::Bool(true));
            obj.insert("seconds".into(), json!(seconds));
            obj.insert("utc_label".into(), json!(utc_label(seconds)));
            obj.insert("derived".into(), derived(&d, host_allows));
            obj.insert("config".into(), serde_json::to_value(&d).unwrap_or(Json::Null));
        }
        fields
    })
}

/// Request: `{mode:"capture"|"restore", config:{...}, snapshot:{...}}`.
/// `capture` runs `SnapshotHardware::from_definition`; `restore` runs `SnapshotHardware::apply_to`
/// on a definition built from `config` and re-validates the restored machine.
#[no_mangle]
pub extern "C" fn box_snapshot(body: *const c_char) -> *mut c_char {
    guard(|| {
        let req = match parse_body(body) {
            Ok(v) => v,
            Err(e) => return e,
        };
        let mode = req.get("mode").and_then(|v| v.as_str()).unwrap_or("capture");
        let c = match config_in(req.get("config").unwrap_or(&json!({}))) {
            Ok(c) => c,
            Err(e) => return e,
        };
        let d = match build_definition(&c) {
            Ok(d) => d,
            Err(e) => return json!({"ok": false, "error": e}),
        };
        if mode == "capture" {
            let snap = SnapshotHardware::from_definition(&d);
            let mut out = validate_fields(&d, &Library::default(), "captured");
            if let Some(obj) = out.as_object_mut() {
                obj.insert("ok".into(), Json::Bool(true));
                obj.insert("mode".into(), json!("capture"));
                obj.insert("snapshot".into(), serde_json::to_value(&snap).unwrap_or(Json::Null));
                obj.insert("config".into(), serde_json::to_value(&d).unwrap_or(Json::Null));
            }
            return out;
        }
        let snap_val = req.get("snapshot").cloned().unwrap_or_else(|| json!({}));
        let snap: SnapshotHardware = match serde_json::from_value(snap_val) {
            Ok(s) => s,
            Err(e) => return json!({"ok": false, "error": format!("bad snapshot hardware: {e}")}),
        };
        let mut restored = d.clone();
        snap.apply_to(&mut restored);
        let mut out = validate_fields(&restored, &Library::default(), "restored");
        if let Some(obj) = out.as_object_mut() {
            obj.insert("ok".into(), Json::Bool(true));
            obj.insert("mode".into(), json!("restore"));
            obj.insert("snapshot".into(), serde_json::to_value(&snap).unwrap_or(Json::Null));
            obj.insert("config".into(), serde_json::to_value(&restored).unwrap_or(Json::Null));
            obj.insert("derived".into(), derived(&restored, true));
        }
        out
    })
}

/// Request: `{configs:[{...}], created:[u64]}`. Builds a real `boxcraft_model::Library`,
/// assigns machine ids, rejects duplicates/nil ids via `Library::validate` and reports each
/// machine's data-disk slot budget.
#[no_mangle]
pub extern "C" fn box_library(body: *const c_char) -> *mut c_char {
    guard(|| {
        let req = match parse_body(body) {
            Ok(v) => v,
            Err(e) => return e,
        };
        let items: Vec<Json> = req.get("configs").and_then(|v| v.as_array().cloned()).unwrap_or_default();
        let created: Vec<u64> = req
            .get("created")
            .and_then(|v| serde_json::from_value::<Vec<u64>>(v.clone()).ok())
            .unwrap_or_default();
        if items.is_empty() {
            return json!({"ok": false, "error": "no machines supplied"});
        }
        let mut lib = Library::default();
        for (i, item) in items.iter().enumerate() {
            let c = match config_in(item) {
                Ok(c) => c,
                Err(e) => return e,
            };
            let d = match build_definition(&c) {
                Ok(d) => d,
                Err(e) => return json!({"ok": false, "error": e}),
            };
            let mut m = empty_machine(MachineId::from_u128(i as u128 + 1), d);
            m.created = created.get(i).copied();
            lib.machines.push(m);
        }
        let v = lib.validate();
        let rows: Vec<Json> = lib
            .machines
            .iter()
            .map(|m| {
                json!({
                    "id": m.id.to_string(),
                    "name": m.config.name,
                    "guest": m.config.guest,
                    "memory_mib": m.config.memory_mib,
                    "disk_gib": m.config.disk_gib,
                    "cpus": m.config.cpus,
                    "created": m.created,
                    "created_label": m.created.map(utc_label),
                    "data_disk_limit": m.data_disk_limit(),
                    "legacy_pc": m.config.legacy_pc(),
                })
            })
            .collect();
        json!({
            "ok": true,
            "count": lib.machines.len(),
            "valid": v.is_ok(),
            "error": v.as_ref().err().map(|e| e.to_string()).unwrap_or_default(),
            "machines": rows,
            "has_name_first": lib.has_name(&lib.machines[0].config.name),
            "free_name_first": lib.free_name(&lib.machines[0].config.name),
        })
    })
}

#[no_mangle]
pub extern "C" fn box_free_string(p: *mut c_char) {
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
        box_free_string(p);
        serde_json::from_str(&s).unwrap()
    }

    fn call_body(body: &str, f: impl FnOnce(*const c_char) -> *mut c_char) -> Json {
        let c = CString::new(body).unwrap();
        call(|| f(c.as_ptr()))
    }

    #[test]
    fn version_reports_pinned_commit() {
        let v = call(box_version);
        assert_eq!(v["ok"], true);
        assert_eq!(v["upstream_commit"], "e6a3e069dc78a352d3585b8d2c355f715f72a204");
        assert_eq!(v["crates"][0], "boxcraft-model");
    }

    #[test]
    fn choices_expose_upstream_all_lists() {
        let v = call(box_choices);
        assert_eq!(v["networks"].as_array().unwrap().len(), 5);
        assert_eq!(v["architectures"].as_array().unwrap().len(), 4);
        assert_eq!(v["disk_controllers"].as_array().unwrap().len(), 4);
        assert_eq!(v["default"]["memory_mib"], 2048);
    }

    #[test]
    fn evaluate_accepts_default_and_rejects_bad_topology() {
        let ok = call_body(r#"{"config":{"name":"Build VM","guest":"Linux","cpus":4,"memory_mib":4096,"disk_gib":40,"network":"nat","architecture":"x86_64","firmware":"uefi"},"host_allows":true,"existing_names":["Build VM","Other"],"seconds":1766000000}"#, box_evaluate);
        assert_eq!(ok["ok"], true, "{ok}");
        assert_eq!(ok["valid"], true, "{ok}");
        assert_eq!(ok["firmware_ok"], true);
        assert_eq!(ok["existing"]["has_name"], true);
        assert_eq!(ok["derived"]["legacy_pc"], false);
        assert_eq!(ok["derived"]["data_disk_limit"], 3);
        assert_eq!(ok["derived"]["agent_channel"], true);
        assert!(ok["config"]["name"] == "Build VM");
        let bad = call_body(r#"{"config":{"name":"Bad","guest":"Linux","cpus":4,"processor":{"sockets":3,"threads":1}}}"#, box_evaluate);
        assert_eq!(bad["valid"], false);
        assert!(bad["error"].as_str().unwrap().contains("sockets"), "{bad}");
        let fw = call_body(r#"{"config":{"name":"Arm","guest":"Linux","architecture":"aarch64","firmware":"bios"}}"#, box_evaluate);
        assert_eq!(fw["firmware_ok"], false);
    }

    #[test]
    fn snapshot_capture_and_restore_roundtrip() {
        let cap = call_body(r#"{"mode":"capture","config":{"name":"Snap","guest":"Windows 11","cpus":2,"memory_mib":4096,"watchdog":true,"network":"host-only"}}"#, box_snapshot);
        assert_eq!(cap["ok"], true);
        assert_eq!(cap["snapshot"]["memory_mib"], 4096);
        let snap = cap["snapshot"].to_string();
        let restore_body = format!(
            r#"{{"mode":"restore","config":{{"name":"Snap","guest":"Linux","cpus":8,"memory_mib":1024,"network":"nat"}},"snapshot":{snap}}}"#
        );
        let res = call_body(&restore_body, box_snapshot);
        assert_eq!(res["ok"], true, "{res}");
        assert_eq!(res["config"]["memory_mib"], 4096);
        assert_eq!(res["config"]["cpus"], 2);
        assert_eq!(res["config"]["network"], "host-only");
        assert_eq!(res["config"]["watchdog"], true);
    }

    #[test]
    fn library_rejects_duplicate_names() {
        let v = call_body(r#"{"configs":[{"name":"A","guest":"Linux"},{"name":"a","guest":"Linux"}],"created":[1766000000,1766000100]}"#, box_library);
        assert_eq!(v["ok"], true);
        assert_eq!(v["valid"], false);
        assert!(v["error"].as_str().unwrap().contains("already exists"), "{v}");
        let one = call_body(r#"{"configs":[{"name":"Solo","guest":"Linux"}],"created":[1766000000]}"#, box_library);
        assert_eq!(one["valid"], true);
        assert_eq!(one["machines"][0]["created_label"], utc_label(1766000000));
    }
}
