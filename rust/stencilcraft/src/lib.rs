//! C ABI bridge to the vendored upstream StencilCraft crates (storytold/stencilcraft v0.1.1,
//! commit 11e40181ab2faeaa18e273d09d1e03c352664a2e):
//!
//! * `stencilcraft-geom` — kurbo re-exports, `path_to_polylines` flattening, signed area/bounds;
//! * `stencilcraft-doc` — the `Document` / `Board` / `KerfSettings` / `Layer` model, `push_shape`,
//!   `validate()` (re-exports `craft-stencilcraft-document`);
//! * `stencilcraft-kerf` — `apply_with` / `offset_path` contour offsetting with vectorcraft pathops;
//! * `stencilcraft-tiling` — `layout`, `tile_document_with`, `artwork_bounds`, `shapes_past_board`.
//!
//! The bridge turns the ArkUI editor's parametric shapes into `BezPath` values, pushes them into
//! the real document, runs the real kerf compensation and tiling, and returns flattened polylines
//! (in millimetres) plus an SVG assembled from the upstream flattened geometry.

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};

use serde::Deserialize;
use serde_json::{json, Value as Json};
use stencilcraft_doc::{Board, Document, KerfSettings, Operation, OperationKind, OperationSettings};
use stencilcraft_geom::{path_to_polylines, BezPath, Point, Polyline};
use stencilcraft_kerf::{apply_with, JoinStyle, OffsetOptions};
use stencilcraft_tiling::{artwork_bounds, layout, past_board_warning, shapes_past_board, tile_document_with, SheetOptions, TileScope};

pub const UPSTREAM_TAG: &str = "v0.1.1";
pub const UPSTREAM_COMMIT: &str = "11e40181ab2faeaa18e273d09d1e03c352664a2e";
pub const UPSTREAM_VERSION: &str = "0.1.1";
const CRATES: &[&str] = &["stencilcraft-geom", "stencilcraft-doc", "stencilcraft-kerf", "stencilcraft-tiling"];

fn to_c(s: String) -> *mut c_char {
    match CString::new(s) {
        Ok(c) => c.into_raw(),
        Err(_) => CString::new("{\"ok\":false,\"error\":\"interior NUL\"}").map(CString::into_raw).unwrap_or(std::ptr::null_mut()),
    }
}

fn guard(f: impl FnOnce() -> Json) -> *mut c_char {
    let result = catch_unwind(AssertUnwindSafe(f))
        .unwrap_or_else(|_| json!({"ok": false, "error": "panic inside StencilCraft crates"}));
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

#[derive(Clone, Deserialize)]
#[serde(default)]
struct ShapeSpec {
    kind: String,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    rot: f64,
    sides: u32,
    inner: f64,
    thickness: f64,
}

impl Default for ShapeSpec {
    fn default() -> Self {
        ShapeSpec { kind: "rect".into(), x: 50.0, y: 50.0, w: 40.0, h: 30.0, rot: 0.0, sides: 6, inner: 0.45, thickness: 6.0 }
    }
}

#[derive(Clone, Deserialize)]
#[serde(default)]
struct TileIn {
    sheet_w: f64,
    sheet_h: f64,
    overlap_mm: f64,
    marks: bool,
    scope: String,
}

impl Default for TileIn {
    fn default() -> Self {
        TileIn { sheet_w: 100.0, sheet_h: 150.0, overlap_mm: 0.0, marks: false, scope: "page".into() }
    }
}

#[derive(Clone, Deserialize)]
#[serde(default)]
struct SceneIn {
    board_w: f64,
    board_h: f64,
    shapes: Vec<ShapeSpec>,
    kerf_mm: f64,
    join: String,
    miter_limit: f64,
    tile: TileIn,
}

impl Default for SceneIn {
    fn default() -> Self {
        SceneIn {
            board_w: 200.0,
            board_h: 150.0,
            shapes: Vec::new(),
            kerf_mm: 0.4,
            join: "miter".into(),
            miter_limit: 4.0,
            tile: TileIn::default(),
        }
    }
}

fn rot(x: f64, y: f64, deg: f64) -> (f64, f64) {
    let r = deg.to_radians();
    let (s, c) = r.sin_cos();
    (x * c - y * s, x * s + y * c)
}

fn closed_poly(cx: f64, cy: f64, pts: &[(f64, f64)]) -> BezPath {
    let mut p = BezPath::new();
    if pts.is_empty() {
        return p;
    }
    p.move_to(Point::new(cx + pts[0].0, cy + pts[0].1));
    for &(dx, dy) in &pts[1..] {
        p.line_to(Point::new(cx + dx, cy + dy));
    }
    p.close_path();
    p
}

fn circle_sub(path: &mut BezPath, cx: f64, cy: f64, r: f64) {
    let k = 0.552_284_749_830_793_6 * r;
    path.move_to(Point::new(cx + r, cy));
    path.curve_to(Point::new(cx + r, cy + k), Point::new(cx + k, cy + r), Point::new(cx, cy + r));
    path.curve_to(Point::new(cx - k, cy + r), Point::new(cx - r, cy + k), Point::new(cx - r, cy));
    path.curve_to(Point::new(cx - r, cy - k), Point::new(cx - k, cy - r), Point::new(cx, cy - r));
    path.curve_to(Point::new(cx + k, cy - r), Point::new(cx + r, cy - k), Point::new(cx + r, cy));
    path.close_path();
}

fn shape_path(s: &ShapeSpec) -> BezPath {
    let (hw, hh) = ((s.w.abs() / 2.0).max(0.1), (s.h.abs() / 2.0).max(0.1));
    let r = hw.max(hh);
    match s.kind.as_str() {
        "rect" => {
            let raw = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)];
            let pts: Vec<(f64, f64)> = raw.iter().map(|&(dx, dy)| rot(dx, dy, s.rot)).collect();
            closed_poly(s.x, s.y, &pts)
        }
        "polygon" => {
            let n = s.sides.clamp(3, 24);
            let pts: Vec<(f64, f64)> = (0..n)
                .map(|i| {
                    let a = std::f64::consts::TAU * i as f64 / n as f64;
                    rot(r * a.cos(), r * a.sin(), s.rot)
                })
                .collect();
            closed_poly(s.x, s.y, &pts)
        }
        "star" => {
            let n = s.sides.clamp(3, 16);
            let inner = s.inner.clamp(0.1, 0.95) * r;
            let pts: Vec<(f64, f64)> = (0..n * 2)
                .map(|i| {
                    let a = std::f64::consts::TAU * i as f64 / (n * 2) as f64 - std::f64::consts::FRAC_PI_2;
                    let rad = if i % 2 == 0 { r } else { inner };
                    rot(rad * a.cos(), rad * a.sin(), s.rot)
                })
                .collect();
            closed_poly(s.x, s.y, &pts)
        }
        "ring" => {
            let mut p = BezPath::new();
            let inner = (r - s.thickness.clamp(0.0, r - 0.1)).max(0.1);
            circle_sub(&mut p, s.x, s.y, r);
            circle_sub(&mut p, s.x, s.y, inner);
            p
        }
        _ => {
            let mut p = BezPath::new();
            circle_sub(&mut p, s.x, s.y, r);
            p
        }
    }
}

fn poly_json(lines: &[Polyline]) -> Json {
    Json::Array(
        lines
            .iter()
            .map(|pl| {
                let pts: Vec<Json> = pl.points.iter().map(|p| json!([round3(p.x), round3(p.y)])).collect();
                json!({"closed": pl.closed, "count": pts.len(), "points": pts})
            })
            .collect(),
    )
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn build_doc(scene: &SceneIn) -> Result<Document, String> {
    let mut doc = Document::default();
    doc.board = Board { width_mm: scene.board_w.max(1.0), height_mm: scene.board_h.max(1.0) };
    doc.kerf = KerfSettings { width_mm: scene.kerf_mm.max(0.0), apply_to_exports: true };
    let mut ids: Vec<u64> = Vec::new();
    for s in &scene.shapes {
        let path = shape_path(s);
        let shape = doc.push_shape(0, path).map_err(|e| e.to_string())?;
        ids.push(shape.id);
    }
    if !ids.is_empty() {
        let op_id = doc.next_operation_id();
        doc.operations.push(Operation {
            id: op_id,
            name: "cut".into(),
            kind: OperationKind::Cut,
            settings: OperationSettings::default(),
            color: None,
            visible: true,
            locked: false,
            members: ids,
            icon: None,
        });
    }
    Ok(doc)
}

fn svg_from_paths(width: f64, height: f64, shape_lines: &[(Vec<Polyline>, &str)]) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}mm\" height=\"{}mm\" viewBox=\"0 0 {} {}\">\n",
        round3(width),
        round3(height),
        round3(width),
        round3(height)
    ));
    out.push_str(&format!(
        "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"#cbd5e1\" stroke-width=\"0.2\"/>\n",
        round3(width),
        round3(height)
    ));
    for (lines, stroke) in shape_lines {
        for pl in lines {
            if pl.points.len() < 2 {
                continue;
            }
            out.push_str("<path d=\"");
            for (i, p) in pl.points.iter().enumerate() {
                out.push_str(&format!("{}{:.3} {:.3}", if i == 0 { "M" } else { " L" }, p.x, p.y));
            }
            if pl.closed {
                out.push_str(" Z");
            }
            out.push_str(&format!("\" fill=\"none\" stroke=\"{}\" stroke-width=\"0.25\" stroke-linejoin=\"round\"/>\n", stroke));
        }
    }
    out.push_str("</svg>\n");
    out
}

fn scene_impl(scene: &SceneIn, path: Option<&str>) -> Json {
    let doc = match build_doc(scene) {
        Ok(d) => d,
        Err(e) => return err(e),
    };
    let valid = doc.validate();

    let mut shapes_out: Vec<Json> = Vec::new();
    for sh in &doc.shapes {
        let lines = path_to_polylines(&sh.path, 24);
        let area: f64 = lines.iter().filter(|l| l.closed).map(|l| stencilcraft_geom::signed_area(&l.points)).sum();
        let bounds = stencilcraft_geom::bounds_of_shape(&sh.path);
        shapes_out.push(json!({
            "id": sh.id,
            "closed": lines.iter().all(|l| l.closed),
            "area_mm2": round3(area.abs()),
            "bounds": bounds.map(|b| json!([round3(b.x0), round3(b.y0), round3(b.x1), round3(b.y1)])),
            "polylines": poly_json(&lines),
        }));
    }

    let join = JoinStyle::parse(&scene.join).unwrap_or(JoinStyle::Miter);
    let opts = OffsetOptions { join, miter_limit: if scene.miter_limit.is_finite() { scene.miter_limit.max(1.0) } else { 4.0 } };
    let kerf_doc = apply_with(&doc, &opts);
    let mut kerf_lines_all: Vec<Polyline> = Vec::new();
    let mut kerf_shapes: Vec<Json> = Vec::new();
    let mut kerf_json = json!({"ok": false, "error": ""});
    match &kerf_doc {
        Ok(kd) => {
            for sh in &kd.shapes {
                let lines = path_to_polylines(&sh.path, 24);
                kerf_lines_all.extend(lines.iter().cloned());
                kerf_shapes.push(json!({"id": sh.id, "polylines": poly_json(&lines)}));
            }
            kerf_json = json!({
                "ok": true,
                "error": "",
                "shape_count": kd.shapes.len(),
                "point_count": kerf_lines_all.len(),
                "has_export_kerf": stencilcraft_kerf::has_export_kerf(kd),
                "shapes": kerf_shapes,
            });
        }
        Err(e) => {
            kerf_json = json!({"ok": false, "error": e.to_string(), "shape_count": 0, "point_count": 0, "has_export_kerf": false, "shapes": []});
        }
    }

    let scope = TileScope::parse(&scene.tile.scope).unwrap_or(TileScope::Page);
    let board_w = doc.board.width_mm;
    let board_h = doc.board.height_mm;
    let tile_json = if scene.tile.sheet_w > 0.0 && scene.tile.sheet_h > 0.0 {
        let lay = layout(board_w, board_h, scene.tile.sheet_w, scene.tile.sheet_h, scene.tile.overlap_mm.max(0.0));
        let sheet_opts = SheetOptions {
            sheet_w: scene.tile.sheet_w,
            sheet_h: scene.tile.sheet_h,
            overlap_mm: scene.tile.overlap_mm.max(0.0),
            marks: scene.tile.marks,
            scope,
        };
        let tiled = tile_document_with(&doc, &sheet_opts);
        match (lay, tiled) {
            (Ok(tiles), Ok(sheets)) => {
                let tile_rows: Vec<Json> = tiles
                    .iter()
                    .map(|t| json!({"col": t.col, "row": t.row, "x0": round3(t.rect.x0), "y0": round3(t.rect.y0), "x1": round3(t.rect.x1), "y1": round3(t.rect.y1)}))
                    .collect();
                let cols = tiles.iter().map(|t| t.col + 1).max().unwrap_or(0);
                let rows = tiles.iter().map(|t| t.row + 1).max().unwrap_or(0);
                let sheet_shapes: Vec<Json> = sheets.iter().map(|d| json!(d.shape_count())).collect();
                json!({
                    "ok": true,
                    "error": "",
                    "cols": cols,
                    "rows": rows,
                    "tile_count": tiles.len(),
                    "sheet_count": sheets.len(),
                    "sheet_shapes": sheet_shapes,
                    "tiles": tile_rows,
                    "past_board": shapes_past_board(&doc),
                    "warning": past_board_warning(&doc),
                })
            }
            (Err(e), _) | (_, Err(e)) => json!({"ok": false, "error": e.to_string(), "cols": 0, "rows": 0, "tile_count": 0, "sheet_count": 0, "sheet_shapes": [], "tiles": [], "past_board": 0, "warning": null}),
        }
    } else {
        json!({"ok": false, "error": "sheet size must be positive", "cols": 0, "rows": 0, "tile_count": 0, "sheet_count": 0, "sheet_shapes": [], "tiles": [], "past_board": 0, "warning": null})
    };

    let bounds = artwork_bounds(&doc);
    let mut resp = json!({
        "ok": true,
        "valid": valid.is_ok(),
        "error": valid.as_ref().err().map(|e| e.to_string()).unwrap_or_default(),
        "board": {"w": board_w, "h": board_h},
        "kerf_mm": doc.kerf.width_mm,
        "join": scene.join,
        "miter_limit": opts.miter_limit,
        "shape_count": doc.shapes.len(),
        "shapes": shapes_out,
        "kerf": kerf_json,
        "tile": tile_json,
        "bounds": bounds.map(|b| json!([round3(b.x0), round3(b.y0), round3(b.x1), round3(b.y1)])),
    });

    if let Some(p) = path {
        let svg = svg_from_paths(board_w, board_h, &[(kerf_lines_all.clone(), "#dc2626"), (kerf_lines_all.clone(), "#dc2626")]);
        let mut saved = String::new();
        let mut save_error = String::new();
        if !p.is_empty() {
            match std::fs::write(p, svg.as_bytes()) {
                Ok(_) => saved = p.to_string(),
                Err(e) => save_error = e.to_string(),
            }
        }
        if let Some(obj) = resp.as_object_mut() {
            obj.insert("svg".into(), json!(svg));
            obj.insert("svg_bytes".into(), json!(svg.len()));
            obj.insert("saved_path".into(), json!(saved));
            obj.insert("save_error".into(), json!(save_error));
        }
    }
    resp
}

fn parse_scene(body: *const c_char) -> Result<(SceneIn, Option<String>), Json> {
    let raw = cstr(body);
    let v: Json = if raw.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(&raw).map_err(|e| err(format!("bad request JSON: {e}")))?
    };
    let path = v.get("path").and_then(|p| p.as_str()).map(|s| s.to_string());
    let scene: SceneIn = serde_json::from_value(v).map_err(|e| err(format!("bad scene: {e}")))?;
    Ok((scene, path))
}

#[no_mangle]
pub extern "C" fn sc_version() -> *mut c_char {
    guard(|| {
        json!({
            "ok": true,
            "bridge": "stencilcraft-ohos-bridge",
            "version": UPSTREAM_VERSION,
            "upstream_tag": UPSTREAM_TAG,
            "upstream_commit": UPSTREAM_COMMIT,
            "crates": CRATES,
        })
    })
}

#[no_mangle]
pub extern "C" fn sc_scene(body: *const c_char) -> *mut c_char {
    guard(|| match parse_scene(body) {
        Ok((scene, _)) => scene_impl(&scene, None),
        Err(e) => e,
    })
}

#[no_mangle]
pub extern "C" fn sc_export_svg(body: *const c_char) -> *mut c_char {
    guard(|| match parse_scene(body) {
        Ok((scene, path)) => scene_impl(&scene, Some(path.as_deref().unwrap_or(""))),
        Err(e) => e,
    })
}

#[no_mangle]
pub extern "C" fn sc_free_string(p: *mut c_char) {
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
        sc_free_string(p);
        serde_json::from_str(&s).unwrap()
    }

    fn scene(body: &str) -> Json {
        let c = CString::new(body).unwrap();
        call(|| sc_scene(c.as_ptr()))
    }

    #[test]
    fn version_reports_pinned_commit() {
        let v = call(sc_version);
        assert_eq!(v["upstream_tag"], "v0.1.1");
        assert_eq!(v["upstream_commit"], "11e40181ab2faeaa18e273d09d1e03c352664a2e");
        assert_eq!(v["crates"].as_array().unwrap().len(), 4);
    }

    #[test]
    fn ring_and_star_produce_polylines_and_kerf_compensation() {
        let v = scene(r#"{"board_w":200,"board_h":150,"kerf_mm":0.5,"join":"round","shapes":[{"kind":"ring","x":60,"y":60,"w":50,"h":50,"thickness":8},{"kind":"star","x":140,"y":70,"w":40,"sides":5,"inner":0.45}],"tile":{"sheet_w":100,"sheet_h":150,"overlap_mm":5,"marks":true,"scope":"page"}}"#);
        assert_eq!(v["ok"], true, "{v}");
        assert_eq!(v["valid"], true, "{v}");
        assert_eq!(v["shape_count"], 2);
        assert_eq!(v["shapes"][0]["polylines"].as_array().unwrap().len(), 2);
        assert_eq!(v["shapes"][1]["polylines"].as_array().unwrap().len(), 1);
        assert_eq!(v["kerf"]["ok"], true, "{v}");
        assert!(v["kerf"]["shapes"][0]["polylines"][0]["points"].as_array().unwrap().len() > 8);
        assert_eq!(v["kerf"]["has_export_kerf"], true);
        assert_eq!(v["tile"]["ok"], true, "{v}");
        assert!(v["tile"]["cols"].as_u64().unwrap() >= 2, "{v}");
        assert_eq!(v["tile"]["rows"], 1);
        assert_eq!(v["tile"]["tile_count"], v["tile"]["tiles"].as_array().unwrap().len());
        assert!(v["tile"]["sheet_count"].as_u64().unwrap() >= 1);
    }

    #[test]
    fn svg_export_contains_compensated_paths() {
        let body = r#"{"board_w":120,"board_h":80,"kerf_mm":0.3,"shapes":[{"kind":"rect","x":60,"y":40,"w":60,"h":40,"rot":15}],"tile":{"sheet_w":120,"sheet_h":80,"overlap_mm":0}}"#;
        let c = CString::new(body).unwrap();
        let v = call(|| sc_export_svg(c.as_ptr()));
        assert_eq!(v["ok"], true, "{v}");
        let svg = v["svg"].as_str().unwrap();
        assert!(svg.starts_with("<?xml"));
        assert!(svg.contains("<path d=\"M"));
        assert!(svg.contains("width=\"120mm\""));
        assert_eq!(v["svg_bytes"].as_u64().unwrap() as usize, svg.len());
    }

    #[test]
    fn rejected_overlap_is_reported_not_panicking() {
        let v = scene(r#"{"shapes":[{"kind":"circle","x":50,"y":50,"w":40}],"tile":{"sheet_w":40,"sheet_h":40,"overlap_mm":50}}"#);
        assert_eq!(v["ok"], true);
        assert_eq!(v["tile"]["ok"], false);
        assert!(!v["tile"]["error"].as_str().unwrap().is_empty());
    }
}
