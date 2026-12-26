//! C ABI bridge to the vendored upstream LoopCraft crates (storytold/loopcraft main, commit
//! b8c44d83bc367d878033186893a0a80f5a78a20d, version 0.1.1):
//!
//! * `loopcraft-project` — the document model: `Project`, `Pattern`, `Note`, `Channel`, `STEP`;
//! * `loopcraft-dsp` — `Fft` magnitude analysis, `loudness::integrated` (BS.1770 LUFS);
//! * `loopcraft-audio` — `render_offline` (the real offline renderer over the project's
//!   `DrumSynth` channels and `SampleBank`), `PlayMode::Pattern`.
//!
//! The ArkUI workbench edits a 4×16 step grid, sends tempo / swing / master pitch and the grid
//! velocities, and receives the rendered waveform envelope, log-band spectrum, peak/RMS/LUFS and
//! the per-step on/off truth straight from the upstream engine. No audio device is opened: the
//! render is an offline buffer (cpal / the desktop egui UI are not part of this port).

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;

use loopcraft_audio::{render_offline, PlayMode, SampleBank};
use loopcraft_dsp::{loudness, Fft};
use loopcraft_project::{Note, Pattern, Project, ROOT_KEY, STEP};
use serde::Deserialize;
use serde_json::{json, Value as Json};

pub const UPSTREAM_TAG: &str = "main";
pub const UPSTREAM_COMMIT: &str = "b8c44d83bc367d878033186893a0a80f5a78a20d";
pub const UPSTREAM_VERSION: &str = "0.1.1";
const CRATES: &[&str] = &["loopcraft-dsp", "loopcraft-project", "loopcraft-audio"];
const STEPS: usize = 16;
const ROWS: usize = 4;

fn to_c(s: String) -> *mut c_char {
    match CString::new(s) {
        Ok(c) => c.into_raw(),
        Err(_) => CString::new("{\"ok\":false,\"error\":\"interior NUL\"}").map(CString::into_raw).unwrap_or(std::ptr::null_mut()),
    }
}

fn guard(f: impl FnOnce() -> Json) -> *mut c_char {
    let result = catch_unwind(AssertUnwindSafe(f))
        .unwrap_or_else(|_| json!({"ok": false, "error": "panic inside LoopCraft engine"}));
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

fn r3(v: f64) -> f64 {
    if v.is_finite() {
        (v * 1000.0).round() / 1000.0
    } else {
        0.0
    }
}

#[derive(Clone, Deserialize)]
#[serde(default)]
struct RenderIn {
    tempo: f32,
    swing: f32,
    master_pitch: f32,
    bars: u32,
    sample_rate: u32,
    grid: Vec<Vec<f32>>,
    path: Option<String>,
    /// Where `loop_render_pcm` writes interleaved stereo 16-bit little-endian PCM for the
    /// OHAudio renderer (inside the app `filesDir`).
    pcm_path: Option<String>,
}

impl Default for RenderIn {
    fn default() -> Self {
        RenderIn { tempo: 120.0, swing: 0.0, master_pitch: 0.0, bars: 1, sample_rate: 16000, grid: Vec::new(), path: None, pcm_path: None }
    }
}

/// Build the upstream `Project` (its default four-piece DrumSynth rack) and fill pattern 0 from
/// the step grid. Returns the project and the channel rows in rack order.
fn build_project(req: &RenderIn) -> (Project, Vec<(u32, String)>) {
    let mut project = Project::default();
    project.title = "LoopCraft OHOS pattern".into();
    project.tempo = if req.tempo.is_finite() { req.tempo.clamp(10.0, 522.0) } else { 120.0 };
    project.swing = if req.swing.is_finite() { req.swing.clamp(0.0, 1.0) } else { 0.0 };
    project.master_pitch = if req.master_pitch.is_finite() { req.master_pitch.clamp(-1200.0, 1200.0) } else { 0.0 };
    let channels: Vec<(u32, String)> = project.channels.iter().map(|c| (c.id, c.name.clone())).collect();
    let mut pat = Pattern::default();
    pat.name = "Pattern 1".into();
    pat.bars = if req.bars >= 2 { 2 } else { 1 };
    for (row, (cid, _)) in channels.iter().enumerate().take(ROWS) {
        let Some(vals) = req.grid.get(row) else { continue };
        for (step, &vel) in vals.iter().enumerate().take(STEPS) {
            if vel.is_finite() && vel > 0.001 {
                let note = Note {
                    start: step as u32 * STEP,
                    len: STEP,
                    key: ROOT_KEY,
                    vel: vel.clamp(0.0, 1.0),
                    ..Note::default()
                };
                pat.notes.entry(*cid).or_default().push(note);
            }
        }
    }
    if project.patterns.is_empty() {
        project.patterns.push(pat);
    } else {
        project.patterns[0] = pat;
    }
    (project, channels)
}

fn envelope(buf: &[f32], buckets: usize) -> Vec<f64> {
    if buf.is_empty() || buckets == 0 {
        return vec![0.0; buckets];
    }
    let mut out = vec![0.0f64; buckets];
    for (i, &s) in buf.iter().enumerate() {
        let b = i * buckets / buf.len();
        let a = s.abs() as f64;
        if a > out[b] {
            out[b] = a;
        }
    }
    out
}

fn spectrum_bands(mono: &[f32], bands: usize) -> Vec<f64> {
    const N: usize = 1024;
    let mut out = vec![0.0f64; bands];
    if mono.len() < 64 {
        return out;
    }
    let fft = Fft::new(N);
    let size = fft.size();
    let mut re = vec![0.0f32; size];
    let mut im = vec![0.0f32; size];
    let start = mono.len().saturating_sub(N) / 2;
    for i in 0..N.min(size) {
        let s = mono.get(start + i).copied().unwrap_or(0.0);
        let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / (N as f32 - 1.0)).cos();
        re[i] = s * w;
    }
    fft.forward(&mut re, &mut im);
    let bins = size / 2;
    let mut mags = vec![0.0f64; bins];
    let mut max_mag = 0.0f64;
    for b in 1..bins {
        let m = ((re[b] as f64).powi(2) + (im[b] as f64).powi(2)).sqrt();
        mags[b] = m;
        if m > max_mag {
            max_mag = m;
        }
    }
    if max_mag <= 1e-12 {
        return out;
    }
    let lo = 1.0f64;
    let hi = (bins as f64 - 1.0).max(lo + 1.0);
    for (band, slot) in out.iter_mut().enumerate() {
        let f0 = lo * (hi / lo).powf(band as f64 / bands as f64);
        let f1 = lo * (hi / lo).powf((band + 1) as f64 / bands as f64);
        let a = f0.floor() as usize;
        let b = (f1.ceil() as usize).max(a + 1).min(bins);
        let mut peak = 0.0f64;
        for m in &mags[a.min(bins - 1)..b] {
            if *m > peak {
                peak = *m;
            }
        }
        let db = 20.0 * (peak.max(1e-9) / max_mag).log10();
        *slot = ((db + 72.0) / 72.0).clamp(0.0, 1.0);
    }
    out
}

fn render_impl(req: &RenderIn) -> Json {
    let (project, channels) = build_project(req);
    let pattern_ticks = project.pattern_len(0);
    let end_ticks = project.patterns.first().map(|p| p.end()).unwrap_or(0);
    let mut step_on: Vec<Vec<bool>> = Vec::new();
    if let Some(pat) = project.patterns.first() {
        let mut seen = vec![vec![false; STEPS]; ROWS];
        for (row, (cid, _)) in channels.iter().enumerate().take(ROWS) {
            for (step, cell) in seen[row].iter_mut().enumerate() {
                *cell = pat.step_on(*cid, step as u32);
            }
        }
        step_on = seen;
    }
    let saved = req
        .path
        .as_deref()
        .filter(|p| !p.is_empty())
        .map(|p| {
            let doc = json!({
                "upstream_commit": UPSTREAM_COMMIT,
                "tempo": project.tempo,
                "swing": project.swing,
                "master_pitch": project.master_pitch,
                "bars": if project.patterns.first().map(|p| p.bars).unwrap_or(1) >= 2 { 2 } else { 1 },
                "channels": channels.iter().map(|(id, n)| json!({"id": id, "name": n})).collect::<Vec<_>>(),
                "grid": (0..ROWS).map(|r| (0..STEPS).map(|s| req.grid.get(r).and_then(|v| v.get(s)).copied().unwrap_or(0.0)).collect::<Vec<_>>()).collect::<Vec<_>>(),
            });
            match std::fs::write(p, doc.to_string().as_bytes()) {
                Ok(_) => json!({"path": p, "error": ""}),
                Err(e) => json!({"path": "", "error": e.to_string()}),
            }
        })
        .unwrap_or_else(|| json!({"path": "", "error": ""}));

    let sr = req.sample_rate.clamp(8000, 48000);
    let buf = render_offline(Arc::new(project), Arc::new(SampleBank::new()), sr, PlayMode::Pattern(0), 0.25);
    let frames = buf.frames();
    let (mut peak, mut sum_sq) = (0.0f32, 0.0f64);
    let mut mono: Vec<f32> = Vec::with_capacity(frames);
    for i in 0..frames {
        let l = buf.channels.first().and_then(|c| c.get(i)).copied().unwrap_or(0.0);
        let r = buf.channels.get(1).and_then(|c| c.get(i)).copied().unwrap_or(l);
        let m = 0.5 * (l + r);
        mono.push(m);
        peak = peak.max(l.abs()).max(r.abs());
        sum_sq += (l as f64) * (l as f64) + (r as f64) * (r as f64);
    }
    let rms = if frames > 0 { (sum_sq / (2.0 * frames as f64)).sqrt() } else { 0.0 };
    let lufs = if frames > 0 { loudness::integrated(&buf) } else { -70.0 };
    let env: Vec<f64> = if frames > 0 { envelope(&mono, 120).iter().map(|v| r3(*v)).collect() } else { vec![0.0; 120] };
    let spec: Vec<f64> = spectrum_bands(&mono, 32).iter().map(|v| r3(*v)).collect();

    json!({
        "ok": true,
        "error": "",
        "tempo": r3(project_tempo(req)),
        "swing": r3(project_swing(req)),
        "master_pitch": r3(project_pitch(req)),
        "bars": if req.bars >= 2 { 2 } else { 1 },
        "channels": channels.iter().map(|(id, name)| json!({"id": id, "name": name})).collect::<Vec<_>>(),
        "ppq": loopcraft_project::PPQ,
        "step_ticks": STEP,
        "pattern_ticks": pattern_ticks,
        "end_ticks": end_ticks,
        "step_count": STEPS,
        "step_on": step_on,
        "sample_rate": buf.sample_rate,
        "frames": frames,
        "duration_secs": r3(frames as f64 / buf.sample_rate.max(1) as f64),
        "channels_rendered": buf.channels.len(),
        "peak": r3(peak as f64),
        "rms": r3(rms),
        "lufs": if lufs.is_finite() { r3(lufs) } else { -70.0 },
        "env": env,
        "spectrum": spec,
        "saved": saved,
    })
}

fn project_tempo(req: &RenderIn) -> f64 {
    if req.tempo.is_finite() { req.tempo.clamp(10.0, 522.0) as f64 } else { 120.0 }
}
fn project_swing(req: &RenderIn) -> f64 {
    if req.swing.is_finite() { req.swing.clamp(0.0, 1.0) as f64 } else { 0.0 }
}
fn project_pitch(req: &RenderIn) -> f64 {
    if req.master_pitch.is_finite() { req.master_pitch.clamp(-1200.0, 1200.0) as f64 } else { 0.0 }
}

fn parse_req(body: *const c_char) -> Result<RenderIn, Json> {
    let raw = cstr(body);
    if raw.trim().is_empty() {
        return Ok(RenderIn::default());
    }
    let v: Json = serde_json::from_str(&raw).map_err(|e| err(format!("bad request JSON: {e}")))?;
    serde_json::from_value(v).map_err(|e| err(format!("bad request: {e}")))
}

fn json_tempo(req: &RenderIn) -> f64 {
    if req.tempo.is_finite() { req.tempo.clamp(10.0, 522.0) as f64 } else { 120.0 }
}
fn json_swing(req: &RenderIn) -> f64 {
    if req.swing.is_finite() { req.swing.clamp(0.0, 1.0) as f64 } else { 0.0 }
}
fn json_pitch(req: &RenderIn) -> f64 {
    if req.master_pitch.is_finite() { req.master_pitch.clamp(-1200.0, 1200.0) as f64 } else { 0.0 }
}

/// Render one seamless loop bar with the upstream `render_offline` engine and write it as
/// interleaved stereo 16-bit little-endian PCM for the OHAudio renderer (libohaudio.so).
fn render_pcm_impl(req: &RenderIn) -> Json {
    let Some(path) = req.pcm_path.as_deref().map(str::trim).filter(|p| !p.is_empty()) else {
        return err("pcm_path is required (where to write interleaved stereo s16le PCM)");
    };
    let (project, channels) = build_project(req);
    let bars = if project.patterns.first().map(|p| p.bars).unwrap_or(1) >= 2 { 2 } else { 1 };
    let sr = req.sample_rate.clamp(8000, 48000);
    let buf = render_offline(Arc::new(project), Arc::new(SampleBank::new()), sr, PlayMode::Pattern(0), 0.25);
    let frames = buf.frames();
    let left = buf.channels.first();
    let right = buf.channels.get(1);
    let mut bytes: Vec<u8> = Vec::with_capacity(frames * 4);
    let (mut peak, mut sum_sq) = (0.0f32, 0.0f64);
    for i in 0..frames {
        let l = left.and_then(|c| c.get(i)).copied().unwrap_or(0.0);
        let r = right.and_then(|c| c.get(i)).copied().unwrap_or(l);
        peak = peak.max(l.abs()).max(r.abs());
        sum_sq += (l as f64) * (l as f64) + (r as f64) * (r as f64);
        let li = (l.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        let ri = (r.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        bytes.extend_from_slice(&li.to_le_bytes());
        bytes.extend_from_slice(&ri.to_le_bytes());
    }
    if let Err(e) = std::fs::write(path, &bytes) {
        return err(format!("couldn't write PCM to {path}: {e}"));
    }
    let rms = if frames > 0 { (sum_sq / (2.0 * frames as f64)).sqrt() } else { 0.0 };
    let written = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    json!({
        "ok": true,
        "error": "",
        "pcm_path": path,
        "channels_rendered": buf.channels.len(),
        "pcm_channels": 2,
        "sample_rate": sr,
        "frames": frames,
        "bytes": written,
        "pcm_bytes": bytes.len(),
        "duration_secs": r3(frames as f64 / sr as f64),
        "tempo": r3(json_tempo(req)),
        "swing": r3(json_swing(req)),
        "master_pitch": r3(json_pitch(req)),
        "bars": bars,
        "peak": r3(peak as f64),
        "rms": r3(rms),
    })
}

#[no_mangle]
pub extern "C" fn loop_version() -> *mut c_char {
    guard(|| {
        json!({
            "ok": true,
            "bridge": "loopcraft-ohos-bridge",
            "version": UPSTREAM_VERSION,
            "upstream_tag": UPSTREAM_TAG,
            "upstream_commit": UPSTREAM_COMMIT,
            "crates": CRATES,
        })
    })
}

#[no_mangle]
pub extern "C" fn loop_render(body: *const c_char) -> *mut c_char {
    guard(|| match parse_req(body) {
        Ok(req) => render_impl(&req),
        Err(e) => e,
    })
}

#[no_mangle]
pub extern "C" fn loop_render_pcm(body: *const c_char) -> *mut c_char {
    guard(|| match parse_req(body) {
        Ok(req) => render_pcm_impl(&req),
        Err(e) => e,
    })
}

#[no_mangle]
pub extern "C" fn loop_free_string(p: *mut c_char) {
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
        loop_free_string(p);
        serde_json::from_str(&s).unwrap()
    }

    fn render(body: &str) -> Json {
        let c = CString::new(body).unwrap();
        call(|| loop_render(c.as_ptr()))
    }

    fn render_pcm(body: &str) -> Json {
        let c = CString::new(body).unwrap();
        call(|| loop_render_pcm(c.as_ptr()))
    }

    #[test]
    fn version_reports_pinned_commit() {
        let v = call(loop_version);
        assert_eq!(v["upstream_tag"], "main");
        assert_eq!(v["upstream_commit"], "b8c44d83bc367d878033186893a0a80f5a78a20d");
        assert_eq!(v["crates"][0], "loopcraft-dsp");
    }

    #[test]
    fn four_on_the_floor_renders_a_waveform_through_the_engine() {
        let v = render(r#"{"tempo":120,"swing":0.0,"bars":1,"sample_rate":16000,"grid":[[0.9,0,0,0,0.9,0,0,0,0.9,0,0,0,0.9,0,0,0],[0,0,0,0,0.7,0,0,0,0,0,0,0,0.7,0,0,0],[0.4,0,0.4,0,0.4,0,0.4,0,0.4,0,0.4,0,0.4,0,0.4,0],[0,0,0,0,0,0,0,0,0.5,0,0,0,0,0,0,0]]}"#);
        assert_eq!(v["ok"], true, "{v}");
        assert_eq!(v["channels"].as_array().unwrap().len(), 4);
        assert_eq!(v["channels"][0]["name"], "Kick");
        assert_eq!(v["step_on"][0][0], true);
        assert_eq!(v["step_on"][0][1], false);
        assert_eq!(v["ppq"], 96);
        assert_eq!(v["step_ticks"], 24);
        assert!(v["pattern_ticks"].as_u64().unwrap() >= 384, "{v}");
        assert!(v["frames"].as_u64().unwrap() > 12000, "{v}");
        assert!(v["peak"].as_f64().unwrap() > 0.005, "{v}");
        let env = v["env"].as_array().unwrap();
        assert_eq!(env.len(), 120);
        assert!(env.iter().any(|e| e.as_f64().unwrap() > 0.005));
        assert_eq!(v["spectrum"].as_array().unwrap().len(), 32);
        assert!(v["lufs"].as_f64().unwrap() < 0.0);
    }

    #[test]
    fn empty_grid_is_silent_but_still_valid() {
        let v = render(r#"{"tempo":90,"bars":1,"grid":[]}"#);
        assert_eq!(v["ok"], true, "{v}");
        assert_eq!(v["peak"], 0.0);
        assert!(v["frames"].as_u64().unwrap() > 0, "{v}");
    }

    #[test]
    fn pcm_render_writes_interleaved_stereo_s16le_for_ohaudio() {
        let path = std::env::temp_dir().join(format!("loopcraft-ohos-pcm-{}.s16", std::process::id()));
        let body = format!(
            r#"{{"tempo":120,"swing":0.0,"bars":1,"sample_rate":44100,"pcm_path":"{}","grid":[[0.9,0,0,0,0.9,0,0,0,0.9,0,0,0,0.9,0,0,0],[0,0,0,0,0.7,0,0,0,0,0,0,0,0.7,0,0,0],[0.4,0,0.4,0,0.4,0,0.4,0,0.4,0,0.4,0,0.4,0,0.4,0],[0,0,0,0,0,0,0,0,0.5,0,0,0,0,0,0,0]]}}"#,
            path.to_string_lossy().replace('\\', "\\\\")
        );
        let v = render_pcm(&body);
        assert_eq!(v["ok"], true, "{v}");
        assert_eq!(v["sample_rate"], 44100);
        assert_eq!(v["pcm_channels"], 2);
        assert_eq!(v["pcm_path"], path.to_string_lossy().as_ref());
        let frames = v["frames"].as_u64().unwrap();
        assert!(frames > 40000, "one bar at 120 BPM / 44.1 kHz is about 2 s: {v}");
        assert_eq!(v["bytes"].as_u64().unwrap(), frames * 4, "stereo s16le is 4 bytes per frame");
        assert!(v["peak"].as_f64().unwrap() > 0.005, "{v}");
        let data = std::fs::read(&path).unwrap();
        assert_eq!(data.len() as u64, frames * 4);
        assert!(data.chunks_exact(2).any(|b| i16::from_le_bytes([b[0], b[1]]) != 0), "rendered PCM must not be silent");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn pcm_render_requires_a_path() {
        let v = render_pcm(r#"{"tempo":120,"bars":1,"grid":[[0.8]]}"#);
        assert_eq!(v["ok"], false, "{v}");
        assert!(v["error"].as_str().unwrap().contains("pcm_path"), "{v}");
        let bad = std::env::temp_dir().join("loopcraft-ohos-missing-dir-xyz/ok.s16");
        let body = format!(r#"{{"tempo":120,"bars":1,"sample_rate":44100,"pcm_path":"{}","grid":[[0.8]]}}"#, bad.to_string_lossy());
        let v = render_pcm(&body);
        assert_eq!(v["ok"], false, "{v}");
        assert!(v["error"].as_str().unwrap().contains("couldn't write PCM"), "{v}");
    }

    #[test]
    fn swing_and_master_pitch_are_clamped_by_the_model() {
        let v = render(r#"{"tempo":9999,"swing":2.0,"master_pitch":99999,"grid":[[0.8]]}"#);
        assert_eq!(v["ok"], true, "{v}");
        assert_eq!(v["tempo"], 522.0);
        assert_eq!(v["swing"], 1.0);
        assert_eq!(v["master_pitch"], 1200.0);
    }
}
