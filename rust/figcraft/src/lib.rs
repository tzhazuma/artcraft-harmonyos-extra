//! C ABI bridge from the OpenHarmony NAPI module to the vendored upstream FigCraft crates
//! (storytold/figcraft v0.21.0): `figcraft-doc` (scene graph: Document, Node, NodeKind, Paint,
//! Corners, AutoLayout), `figcraft-layout` (Figma-style auto layout / constraints) and
//! `figcraft-geom` (kurbo affine transforms).
//!
//! The bridge owns one live `Document` (a demo scene on reset). Every call mutates the real
//! upstream model or runs its layout engine, then returns a JSON scene snapshot that the ArkUI
//! Canvas draws. Exported bytecode/strings are released with `fig_free_string`.

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Mutex;

use figcraft_color::{Color, Paint};
use figcraft_doc::{
    AutoLayout, ChildLayout, Corners, Document, LayoutMode, Node, NodeId, NodeKind, Sizing, Shared, TextData,
};
use figcraft_geom::Affine;
use figcraft_layout::{layout_page, NoMeasure};
use serde_json::{json, Value as Json};

pub const UPSTREAM_TAG: &str = "v0.21.0";
pub const UPSTREAM_COMMIT: &str = "8484515ecdaaeb1da86e4a452cad52b4d9bd5857";

const CRATES: &[&str] = &["figcraft-doc", "figcraft-layout", "figcraft-geom", "figcraft-color"];

static DOC: Mutex<Option<Document>> = Mutex::new(None);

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
        .unwrap_or_else(|_| json!({"ok": false, "error": "panic inside FigCraft document core"}));
    to_c(result.to_string())
}

fn err(msg: impl Into<String>) -> Json {
    json!({"ok": false, "error": msg.into()})
}

fn kind_name(k: &NodeKind) -> &'static str {
    match k {
        NodeKind::Page { .. } => "page",
        NodeKind::Frame => "frame",
        NodeKind::Group => "group",
        NodeKind::Section { .. } => "section",
        NodeKind::Rectangle => "rect",
        NodeKind::Ellipse { .. } => "ellipse",
        NodeKind::Polygon { .. } => "polygon",
        NodeKind::Star { .. } => "star",
        NodeKind::Line => "line",
        NodeKind::Vector { .. } => "vector",
        NodeKind::Text(_) => "text",
        NodeKind::Component { .. } => "component",
        NodeKind::ComponentSet { .. } => "componentSet",
        NodeKind::Instance { .. } => "instance",
        NodeKind::BooleanOp { .. } => "booleanOp",
        NodeKind::Slice => "slice",
    }
}

fn color_u8(c: &Color) -> [u8; 4] {
    let f = |v: f32| -> u8 { (v.clamp(0.0, 1.0) * 255.0).round() as u8 };
    [f(c.r), f(c.g), f(c.b), f(c.a)]
}

fn page_of(doc: &Document) -> Option<NodeId> {
    doc.first_page()
}

fn page_node<'a>(doc: &'a mut Document) -> Option<&'a mut Node> {
    let p = doc.first_page()?;
    doc.node_mut(p)
}

fn build_demo() -> Result<Document, String> {
    let mut doc = Document::new("ArtCraft FigCraft Demo");
    let page = doc.first_page().ok_or("new document has no page")?;
    {
        let p = doc.node_mut(page).ok_or("page node missing")?;
        p.name = "Workbench".to_string();
        p.width = 800.0;
        p.height = 640.0;
        p.fills = vec![Paint::solid(Color::from_rgba8(245, 247, 250, 255))];
    }

    // auto layout frame with three children
    let card = doc
        .create(page, NodeKind::Frame, "Toolbar (auto layout)", 40.0, 40.0, 720.0, 96.0)
        .map_err(|e| format!("{e:?}"))?;
    {
        let n = doc.node_mut(card).unwrap();
        n.fills = vec![Paint::solid(Color::from_rgba8(255, 255, 255, 255))];
        n.corners = Corners { radii: [16.0; 4], ..Default::default() };
        n.layout = Some(AutoLayout { mode: LayoutMode::Horizontal, gap: 16.0, padding: [20.0; 4], ..Default::default() });
        n.clip = true;
    }
    let b1 = doc.create(card, NodeKind::Rectangle, "Badge", 0.0, 0.0, 120.0, 56.0).map_err(|e| format!("{e:?}"))?;
    {
        let n = doc.node_mut(b1).unwrap();
        n.fills = vec![Paint::solid(Color::from_rgba8(123, 97, 255, 255))];
        n.corners = Corners { radii: [12.0; 4], ..Default::default() };
        n.constraints = Default::default();
    }
    let b2 = doc.create(card, NodeKind::Ellipse { start: 0.0, sweep: std::f64::consts::TAU, inner: 0.0 }, "Dot", 0.0, 0.0, 56.0, 56.0).map_err(|e| format!("{e:?}"))?;
    {
        let n = doc.node_mut(b2).unwrap();
        n.fills = vec![Paint::solid(Color::from_rgba8(242, 153, 74, 255))];
    }
    let b3 = doc.create(card, NodeKind::Rectangle, "Spacer (fill)", 0.0, 0.0, 60.0, 56.0).map_err(|e| format!("{e:?}"))?;
    {
        let n = doc.node_mut(b3).unwrap();
        n.fills = vec![Paint::solid(Color::from_rgba8(226, 232, 240, 255))];
        n.corners = Corners { radii: [8.0; 4], ..Default::default() };
        n.child_layout = ChildLayout { sizing_h: Sizing::Fill, sizing_v: Sizing::Fixed, ..Default::default() };
    }

    // title text + body card
    let title = doc.create(page, NodeKind::Text(Shared::new(TextData { characters: "FigCraft Core on OpenHarmony".into(), ..Default::default() })), "Title", 40.0, 168.0, 720.0, 48.0)
        .map_err(|e| format!("{e:?}"))?;
    {
        let n = doc.node_mut(title).unwrap();
        n.fills = vec![Paint::solid(Color::from_rgba8(15, 23, 42, 255))];
        if let NodeKind::Text(t) = &mut n.kind {
            t.style.font_size = 32.0;
        }
    }
    let circle = doc.create(page, NodeKind::Ellipse { start: 0.0, sweep: std::f64::consts::TAU, inner: 0.0 }, "Circle", 60.0, 260.0, 220.0, 220.0).map_err(|e| format!("{e:?}"))?;
    {
        let n = doc.node_mut(circle).unwrap();
        n.fills = vec![Paint::solid(Color::from_rgba8(45, 156, 219, 255))];
        n.opacity = 0.9;
    }
    let r1 = doc.create(page, NodeKind::Rectangle, "Rounded card", 340.0, 260.0, 260.0, 110.0).map_err(|e| format!("{e:?}"))?;
    {
        let n = doc.node_mut(r1).unwrap();
        n.fills = vec![Paint::solid(Color::from_rgba8(39, 174, 96, 255))];
        n.corners = Corners { radii: [24.0; 4], ..Default::default() };
    }
    let t2 = doc.create(page, NodeKind::Text(Shared::new(TextData { characters: "Rename, restyle and auto-layout me".into(), ..Default::default() })), "Caption", 340.0, 390.0, 420.0, 40.0)
        .map_err(|e| format!("{e:?}"))?;
    {
        let n = doc.node_mut(t2).unwrap();
        n.fills = vec![Paint::solid(Color::from_rgba8(51, 65, 85, 255))];
        if let NodeKind::Text(t) = &mut n.kind {
            t.style.font_size = 20.0;
        }
    }

    layout_page(&mut doc, page, &NoMeasure);
    Ok(doc)
}

fn snapshot(doc: &Document) -> Json {
    let page = match page_of(doc) {
        Some(p) => p,
        None => return json!({"ok": false, "error": "no page in document"}),
    };
    let pn = doc.node(page);
    let (pw, ph) = pn.map(|n| (n.width, n.height)).unwrap_or((800.0, 640.0));
    let mut nodes: Vec<Json> = Vec::new();
    let mut order: Vec<NodeId> = Vec::new();
    collect_order(doc, page, &mut order);
    for id in order {
        let Some(n) = doc.node(id) else { continue };
        let w = doc.world_transform(id);
        let [a, b, c, d, e, f] = w.as_coeffs();
        let (fx, fy, fw, fh) = fill_of(n);
        let text = match &n.kind {
            NodeKind::Text(t) => t.characters.clone(),
            _ => String::new(),
        };
        let mut nj = json!({
            "id": id.0,
            "name": n.name,
            "kind": kind_name(&n.kind),
            "parent": n.parent.map(|p| p.0),
            "children": n.children.iter().map(|c| c.0).collect::<Vec<u64>>(),
            "x": e,
            "y": f,
            "w": n.width,
            "h": n.height,
            "rot": a.atan2(b).to_degrees(),
            "scale_x": (a * a + b * b).sqrt(),
            "scale_y": (c * c + d * d).sqrt(),
            "opacity": n.opacity,
            "visible": n.visible,
            "fill": [fx[0], fx[1], fx[2], fx[3]],
            "corner": n.corners.uniform().unwrap_or(-1.0),
            "text": text,
            "is_frame": matches!(n.kind, NodeKind::Frame | NodeKind::Group | NodeKind::Component { .. }),
            "is_text": matches!(n.kind, NodeKind::Text(_)),
            "layout": n.layout.as_ref().map(|l| json!({
                "mode": match l.mode { LayoutMode::Horizontal => "h", LayoutMode::Vertical => "v", LayoutMode::Grid => "grid" },
                "gap": l.gap,
                "padding": l.padding,
            })),
            "sizing": [sizing_name(n.child_layout.sizing_h), sizing_name(n.child_layout.sizing_v)],
        });
        nj["node_count"] = json!(doc.node_count());
        nodes.push(nj);
    }
    json!({
        "ok": true,
        "page": {"id": page.0, "name": pn.map(|n| n.name.clone()).unwrap_or_default(), "width": pw, "height": ph},
        "nodes": nodes,
        "node_count": doc.node_count(),
    })
}

fn sizing_name(s: Sizing) -> &'static str {
    match s {
        Sizing::Fixed => "fixed",
        Sizing::Hug => "hug",
        Sizing::Fill => "fill",
    }
}

fn fill_of(n: &Node) -> ([u8; 4], Option<[u8; 4]>, f64, f64) {
    let mut out = [0u8; 4];
    let mut have = false;
    let mut r = 0.0;
    let mut g = 0.0;
    let mut b = 0.0;
    for p in &n.fills {
        if let Some(c) = p.solid_color() {
            if !have {
                let u = color_u8(&c);
                out = [u[0], u[1], u[2], ((u[3] as f32) * p.opacity * n.opacity).round().clamp(0.0, 255.0) as u8];
                r = c.r as f64;
                g = c.g as f64;
                b = c.b as f64;
                have = true;
            }
        }
    }
    (out, None, r, g)
}

fn collect_order(doc: &Document, id: NodeId, out: &mut Vec<NodeId>) {
    if let Some(n) = doc.node(id) {
        for c in &n.children {
            out.push(*c);
            collect_order(doc, *c, out);
        }
    }
}

fn with_doc(mut f: impl FnMut(&mut Document) -> Result<Json, String>) -> Json {
    let mut guard = DOC.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        match build_demo() {
            Ok(d) => *guard = Some(d),
            Err(e) => return err(e),
        }
    }
    let doc = guard.as_mut().unwrap();
    match f(doc) {
        Ok(mut v) => {
            if let Some(o) = v.as_object_mut() {
                if !o.contains_key("ok") {
                    o.insert("ok".into(), json!(true));
                }
            }
            v
        }
        Err(e) => err(e),
    }
}

fn relayout(doc: &mut Document) {
    if let Some(p) = page_of(doc) {
        layout_page(doc, p, &NoMeasure);
    }
}

fn find_node(doc: &Document, id: i64) -> Option<NodeId> {
    let nid = NodeId(id.max(0) as u64);
    if doc.contains(nid) { Some(nid) } else { None }
}

#[no_mangle]
pub extern "C" fn fig_version() -> *mut c_char {
    to_c(
        json!({
            "ok": true,
            "bridge": "figcraft-ohos-bridge",
            "version": "0.21.0",
            "upstream_tag": UPSTREAM_TAG,
            "upstream_commit": UPSTREAM_COMMIT,
            "crates": CRATES,
        })
        .to_string(),
    )
}

#[no_mangle]
pub extern "C" fn fig_reset() -> *mut c_char {
    guard(|| {
        let mut guard = DOC.lock().unwrap_or_else(|e| e.into_inner());
        match build_demo() {
            Ok(d) => {
                let snap = snapshot(&d);
                *guard = Some(d);
                snap
            }
            Err(e) => err(e),
        }
    })
}

#[no_mangle]
pub extern "C" fn fig_scene() -> *mut c_char {
    guard(|| with_doc(|doc| Ok(snapshot(doc))))
}

#[no_mangle]
pub extern "C" fn fig_add(parent: i64, kind: *const c_char, name: *const c_char, x: f64, y: f64, w: f64, h: f64) -> *mut c_char {
    let kind = cstr_to_string(kind);
    let name = cstr_to_string(name);
    guard(move || {
        with_doc(|doc| {
            let page = page_of(doc).ok_or("no page")?;
            let par = if parent < 0 { page } else { find_node(doc, parent).ok_or("parent node not found")? };
            let k = match kind.as_str() {
                "frame" => NodeKind::Frame,
                "ellipse" => NodeKind::Ellipse { start: 0.0, sweep: std::f64::consts::TAU, inner: 0.0 },
                "text" => NodeKind::Text(Shared::new(TextData { characters: if name.is_empty() { "Text".into() } else { name.clone() }, ..Default::default() })),
                "polygon" => NodeKind::Polygon { count: 6 },
                "star" => NodeKind::Star { count: 5, inner_ratio: 0.5 },
                "line" => NodeKind::Line,
                _ => NodeKind::Rectangle,
            };
            let nm = if name.is_empty() { "Layer".to_string() } else { name.clone() };
            let id = doc.create(par, k, &nm, x, y, w.max(4.0), h.max(4.0)).map_err(|e| format!("{e:?}"))?;
            let page_fill = match kind.as_str() {
                "frame" => Some((255, 255, 255, 255, 12.0)),
                "ellipse" => Some((123, 97, 255, 255, 0.0)),
                "text" => Some((15, 23, 42, 255, 0.0)),
                _ => Some((45, 156, 219, 255, 8.0)),
            };
            if let (Some(n), Some((r, g, b, a, c))) = (doc.node_mut(id), page_fill) {
                n.fills = vec![Paint::solid(Color::from_rgba8(r, g, b, a))];
                if c > 0.0 {
                    n.corners = Corners { radii: [c; 4], ..Default::default() };
                }
            }
            relayout(doc);
            let mut s = snapshot(doc);
            s["created"] = json!(id.0);
            Ok(s)
        })
    })
}

#[no_mangle]
pub extern "C" fn fig_set_geom(id: i64, x: f64, y: f64, w: f64, h: f64) -> *mut c_char {
    guard(move || {
        with_doc(|doc| {
            let nid = find_node(doc, id).ok_or("node not found")?;
            let n = doc.node_mut(nid).ok_or("node not found")?;
            n.transform = Affine::translate((x, y));
            n.width = w.max(4.0);
            n.height = h.max(4.0);
            relayout(doc);
            Ok(snapshot(doc))
        })
    })
}

#[no_mangle]
pub extern "C" fn fig_set_style(id: i64, opacity: f64, corner: f64, r: i32, g: i32, b: i32) -> *mut c_char {
    guard(move || {
        with_doc(|doc| {
            let nid = find_node(doc, id).ok_or("node not found")?;
            let n = doc.node_mut(nid).ok_or("node not found")?;
            n.opacity = opacity.clamp(0.0, 1.0) as f32;
            let rr = corner.clamp(0.0, 500.0);
            n.corners = Corners { radii: [rr; 4], ..Default::default() };
            if !matches!(n.kind, NodeKind::Text(_)) || n.fills.is_empty() {
                n.fills = vec![Paint::solid(Color::from_rgba8(r.clamp(0, 255) as u8, g.clamp(0, 255) as u8, b.clamp(0, 255) as u8, 255))];
            } else {
                n.fills = vec![Paint::solid(Color::from_rgba8(r.clamp(0, 255) as u8, g.clamp(0, 255) as u8, b.clamp(0, 255) as u8, 255))];
            }
            relayout(doc);
            Ok(snapshot(doc))
        })
    })
}

#[no_mangle]
pub extern "C" fn fig_set_text(id: i64, text: *const c_char) -> *mut c_char {
    let text = cstr_to_string(text);
    guard(move || {
        with_doc(|doc| {
            let nid = find_node(doc, id).ok_or("node not found")?;
            let n = doc.node_mut(nid).ok_or("node not found")?;
            match &mut n.kind {
                NodeKind::Text(t) => {
                    t.characters = text.clone();
                    Ok(snapshot(doc))
                }
                _ => Ok(err("node is not a text node")),
            }
        })
    })
}

#[no_mangle]
pub extern "C" fn fig_set_layout(id: i64, enabled: i32, mode: *const c_char, gap: f64, padding: f64) -> *mut c_char {
    let mode = cstr_to_string(mode);
    guard(move || {
        with_doc(|doc| {
            let nid = find_node(doc, id).ok_or("node not found")?;
            let n = doc.node_mut(nid).ok_or("node not found")?;
            if enabled == 0 {
                n.layout = None;
            } else {
                let m = match mode.as_str() {
                    "v" => LayoutMode::Vertical,
                    "grid" => LayoutMode::Grid,
                    _ => LayoutMode::Horizontal,
                };
                let p = padding.max(0.0);
                let mut al = n.layout.clone().unwrap_or_default();
                al.mode = m;
                al.gap = gap.max(0.0);
                al.padding = [p; 4];
                n.layout = Some(al);
            }
            relayout(doc);
            Ok(snapshot(doc))
        })
    })
}

#[no_mangle]
pub extern "C" fn fig_set_sizing(id: i64, h_mode: *const c_char, v_mode: *const c_char) -> *mut c_char {
    let hm = cstr_to_string(h_mode);
    let vm = cstr_to_string(v_mode);
    guard(move || {
        with_doc(|doc| {
            let nid = find_node(doc, id).ok_or("node not found")?;
            let n = doc.node_mut(nid).ok_or("node not found")?;
            let parse = |s: &str| match s {
                "hug" => Sizing::Hug,
                "fill" => Sizing::Fill,
                _ => Sizing::Fixed,
            };
            n.child_layout.sizing_h = parse(&hm);
            n.child_layout.sizing_v = parse(&vm);
            relayout(doc);
            Ok(snapshot(doc))
        })
    })
}

#[no_mangle]
pub extern "C" fn fig_delete(id: i64) -> *mut c_char {
    guard(move || {
        with_doc(|doc| {
            let nid = find_node(doc, id).ok_or("node not found")?;
            doc.remove(nid).map_err(|e| format!("{e:?}"))?;
            relayout(doc);
            Ok(snapshot(doc))
        })
    })
}

#[no_mangle]
pub extern "C" fn fig_layout() -> *mut c_char {
    guard(|| {
        with_doc(|doc| {
            relayout(doc);
            Ok(snapshot(doc))
        })
    })
}

#[no_mangle]
pub extern "C" fn fig_export_json() -> *mut c_char {
    guard(|| {
        with_doc(|doc| match serde_json::to_string_pretty(doc) {
            Ok(s) => Ok(json!({"ok": true, "json": s, "bytes": s.len(), "nodes": doc.node_count()})),
            Err(e) => Ok(err(format!("serialize failed: {e}"))),
        })
    })
}

#[no_mangle]
pub extern "C" fn fig_save(path: *const c_char) -> *mut c_char {
    let path = cstr_to_string(path);
    guard(move || {
        with_doc(|doc| {
            if path.trim().is_empty() {
                return Ok(err("filesDir path unavailable"));
            }
            match serde_json::to_string_pretty(doc) {
                Ok(s) => match std::fs::write(&path, s.as_bytes()) {
                    Ok(()) => Ok(json!({"ok": true, "path": path, "bytes": s.len(), "nodes": doc.node_count()})),
                    Err(e) => Ok(err(format!("write failed: {e}"))),
                },
                Err(e) => Ok(err(format!("serialize failed: {e}"))),
            }
        })
    })
}

#[no_mangle]
pub extern "C" fn fig_load(path: *const c_char) -> *mut c_char {
    let path = cstr_to_string(path);
    guard(move || {
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => return err(format!("read failed: {e}")),
        };
        match serde_json::from_str::<Document>(&text) {
            Ok(mut d) => {
                let page = page_of(&d);
                if let Some(p) = page {
                    layout_page(&mut d, p, &NoMeasure);
                }
                let snap = snapshot(&d);
                let mut guard = DOC.lock().unwrap_or_else(|e| e.into_inner());
                *guard = Some(d);
                snap
            }
            Err(e) => err(format!("parse failed: {e}")),
        }
    })
}

#[no_mangle]
pub extern "C" fn fig_free_string(s: *mut c_char) {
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
        fig_free_string(p);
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
    fn demo_scene_has_nodes_and_layout_positions() {
        let _g = lock();
        let s = call(fig_reset);
        assert_eq!(s["ok"], true);
        let nodes = s["nodes"].as_array().unwrap();
        assert!(nodes.len() >= 6, "expected demo nodes, got {}", nodes.len());
        let badge = nodes.iter().find(|n| n["name"] == "Badge").unwrap();
        // auto layout horizontal with 20px padding: first child sits at page (40+20, 40+20)
        assert!((badge["x"].as_f64().unwrap() - 60.0).abs() < 0.01, "badge x = {}", badge["x"]);
        assert!((badge["y"].as_f64().unwrap() - 60.0).abs() < 0.01, "badge y = {}", badge["y"]);
        let dot = nodes.iter().find(|n| n["name"] == "Dot").unwrap();
        assert!((dot["x"].as_f64().unwrap() - (60.0 + 120.0 + 16.0)).abs() < 0.01, "dot x = {}", dot["x"]);
    }

    #[test]
    fn version_reports_upstream() {
        let _g = lock();
        let v = call(fig_version);
        assert_eq!(v["upstream_tag"], "v0.21.0");
        assert_eq!(v["crates"][0], "figcraft-doc");
    }

    #[test]
    fn add_style_layout_delete_and_export() {
        let _g = lock();
        call(fig_reset);
        let s = call(|| fig_add(-1, cs("rect").as_ptr(), cs("My rect").as_ptr(), 100.0, 500.0, 180.0, 90.0));
        let id = s["created"].as_i64().unwrap();
        let n = s["nodes"].as_array().unwrap().iter().find(|n| n["id"].as_i64() == Some(id)).unwrap();
        assert_eq!(n["kind"], "rect");
        let s = call(|| fig_set_style(id, 0.5, 20.0, 255, 0, 0));
        let n = s["nodes"].as_array().unwrap().iter().find(|n| n["id"].as_i64() == Some(id)).unwrap();
        assert_eq!(n["fill"][0], 255);
        assert_eq!(n["corner"], 20.0);
        assert!((n["opacity"].as_f64().unwrap() - 0.5).abs() < 0.001);
        let s = call(|| fig_set_geom(id, 120.0, 520.0, 200.0, 100.0));
        let n = s["nodes"].as_array().unwrap().iter().find(|n| n["id"].as_i64() == Some(id)).unwrap();
        assert!((n["x"].as_f64().unwrap() - 120.0).abs() < 0.01);
        assert_eq!(n["w"], 200.0);
        let j = call(fig_export_json);
        assert_eq!(j["ok"], true);
        let parsed: Document = serde_json::from_str(j["json"].as_str().unwrap()).unwrap();
        assert!(parsed.node_count() >= 7);
        let s = call(|| fig_delete(id));
        assert!(s["nodes"].as_array().unwrap().iter().all(|n| n["id"].as_i64() != Some(id)));
    }

    #[test]
    fn auto_layout_toggle_reflows_children() {
        let _g = lock();
        call(fig_reset);
        let s = call(fig_scene);
        let card = s["nodes"].as_array().unwrap().iter().find(|n| n["name"].as_str().unwrap().starts_with("Toolbar")).unwrap().clone();
        let cid = card["id"].as_i64().unwrap();
        // disable auto layout, move badge explicitly, re-enable vertical layout with gap 4
        call(|| fig_set_layout(cid, 0, cs("h").as_ptr(), 0.0, 0.0));
        let badge_id = s["nodes"].as_array().unwrap().iter().find(|n| n["name"] == "Badge").unwrap()["id"].as_i64().unwrap();
        call(|| fig_set_geom(badge_id, 10.0, 10.0, 120.0, 56.0));
        let s = call(|| fig_set_layout(cid, 1, cs("v").as_ptr(), 4.0, 10.0));
        let nodes = s["nodes"].as_array().unwrap();
        let badge = nodes.iter().find(|n| n["name"] == "Badge").unwrap();
        let dot = nodes.iter().find(|n| n["name"] == "Dot").unwrap();
        assert!((badge["x"].as_f64().unwrap() - 50.0).abs() < 0.01, "badge x {}", badge["x"]);
        assert!((dot["y"].as_f64().unwrap() - (50.0 + 56.0 + 4.0)).abs() < 0.01, "dot y {}", dot["y"]);
    }

    #[test]
    fn text_node_edit_persists() {
        let _g = lock();
        call(fig_reset);
        let s = call(fig_scene);
        let t = s["nodes"].as_array().unwrap().iter().find(|n| n["name"] == "Title").unwrap().clone();
        let id = t["id"].as_i64().unwrap();
        let s = call(|| fig_set_text(id, cs("Edited title").as_ptr()));
        let t = s["nodes"].as_array().unwrap().iter().find(|n| n["id"].as_i64() == Some(id)).unwrap();
        assert_eq!(t["text"], "Edited title");
    }
}
