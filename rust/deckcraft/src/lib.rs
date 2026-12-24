//! C ABI bridge from the OpenHarmony NAPI module to the vendored upstream DeckCraft crates
//! (storytold/deckcraft v0.20.0): `deckcraft-model` (Presentation, Master/Theme, Slide, Shape,
//! TextBody, `resolve` inheritance, `edit` text ops, `defaults` deck builders),
//! `deckcraft-geom` (Xfrm) and `deckcraft-color` (theme-aware Rgba).
//!
//! The bridge owns one live `Presentation`. Every call runs real upstream code (defaults::
//! new_slide, resolve::xfrm/fill/run, edit::replace_text/format_all) and returns a JSON scene
//! snapshot the ArkUI Canvas draws. Strings are freed with `dkc_free_string`.

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex};

use deckcraft_geom::Xfrm;
use deckcraft_model::defaults::{layout_of_kind, new_presentation, new_slide};
use deckcraft_model::resolve::{self, Ctx};
use deckcraft_model::text::{RunProps, TextBody};
use deckcraft_model::theme::Theme;
use deckcraft_model::{
    edit, Background, ColorBase, ColorRef, ColorScheme, Fill, Geom, LayoutType, PhType, Presentation, Rgba, SchemeSlot, Shape, ShapeId, ShapeKind, Slide, SlideId,
};
use serde_json::{json, Value as Json};

pub const UPSTREAM_TAG: &str = "v0.20.0";
pub const UPSTREAM_COMMIT: &str = "99f845c691382f9d6e38d224cd19b617ac49096d";

const CRATES: &[&str] = &["deckcraft-model", "deckcraft-geom", "deckcraft-color", "craft-drawingml", "craft-xml"];

static PRES: Mutex<Option<Presentation>> = Mutex::new(None);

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
        .unwrap_or_else(|_| json!({"ok": false, "error": "panic inside DeckCraft presentation model"}));
    to_c(result.to_string())
}

fn err(msg: impl Into<String>) -> Json {
    json!({"ok": false, "error": msg.into()})
}

fn hex(c: Rgba) -> String {
    format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

fn rgba_json(c: Rgba) -> Json {
    json!([c.r, c.g, c.b, c.a])
}

fn rgb(r: i32, g: i32, b: i32) -> ColorRef {
    ColorRef::rgb(Rgba { r: r.clamp(0, 255) as u8, g: g.clamp(0, 255) as u8, b: b.clamp(0, 255) as u8, a: 255 })
}

fn layout_type_name(t: LayoutType) -> &'static str {
    match t {
        LayoutType::Title => "title",
        LayoutType::TitleAndContent => "content",
        LayoutType::SectionHeader => "section",
        LayoutType::TwoContent => "two",
        _ => "other",
    }
}

fn parse_layout_type(s: &str) -> LayoutType {
    match s {
        "title" => LayoutType::Title,
        "section" => LayoutType::SectionHeader,
        "two" => LayoutType::TwoContent,
        _ => LayoutType::TitleAndContent,
    }
}

fn palettes() -> Vec<(&'static str, [Rgba; 12], Rgba)> {
    // (name, 12 scheme colours dk1 lt1 dk2 lt2 accent1..6 hlink folHlink, slide background colour)
    let c = |r: u8, g: u8, b: u8| Rgba { r, g, b, a: 255 };
    vec![
        (
            "Default",
            [
                c(0, 0, 0), c(255, 255, 255), c(68, 84, 106), c(238, 238, 238), c(68, 114, 196), c(237, 125, 49), c(165, 165, 165),
                c(255, 192, 0), c(91, 155, 213), c(112, 173, 71), c(5, 99, 193), c(149, 79, 114),
            ],
            c(255, 255, 255),
        ),
        (
            "Aurora",
            [
                c(15, 23, 42), c(248, 250, 252), c(51, 65, 85), c(226, 232, 240), c(124, 58, 237), c(6, 182, 212), c(16, 185, 129),
                c(251, 191, 36), c(244, 63, 94), c(59, 130, 246), c(99, 102, 241), c(236, 72, 153),
            ],
            c(241, 245, 249),
        ),
        (
            "Sunrise",
            [
                c(41, 37, 36), c(255, 251, 235), c(87, 83, 78), c(245, 245, 244), c(234, 88, 12), c(245, 158, 11), c(202, 138, 4),
                c(220, 38, 38), c(190, 24, 93), c(147, 51, 234), c(79, 70, 229), c(2, 132, 199),
            ],
            c(255, 247, 237),
        ),
        (
            "Mono",
            [
                c(17, 17, 17), c(245, 245, 245), c(64, 64, 64), c(224, 224, 224), c(82, 82, 82), c(117, 117, 117), c(158, 158, 158),
                c(189, 189, 189), c(33, 33, 33), c(97, 97, 97), c(48, 48, 48), c(144, 144, 144),
            ],
            c(250, 250, 250),
        ),
    ]
}

fn apply_palette(pres: &mut Presentation, name: &str) -> Result<&'static str, String> {
    let list = palettes();
    let (pname, colors, bg) = list
        .into_iter()
        .find(|(n, _, _)| n.eq_ignore_ascii_case(name))
        .ok_or_else(|| format!("unknown palette {name}"))?;
    let master = pres.masters.first_mut().ok_or("no master")?;
    let m = Arc::make_mut(master);
    if name.eq_ignore_ascii_case("Default") {
        m.theme = Theme::default();
    } else {
        m.theme.name = pname.to_string();
        m.theme.colors = ColorScheme::new(pname, colors);
    }
    let _ = bg;
    Ok(pname)
}

fn slide_bg_color(pres: &Presentation, slide: &Slide) -> Rgba {
    if let Some(ctx) = Ctx::for_slide(pres, slide) {
        let (f, ph) = resolve::background(&ctx, Some(slide));
        if let Fill::Solid { color } = f {
            return ctx.color(&color, ph);
        }
        return ctx.master.scheme().get(SchemeSlot::Lt1);
    }
    Rgba { r: 255, g: 255, b: 255, a: 255 }
}

fn background_override(pres: &Presentation) -> Option<Rgba> {
    let name = pres.masters.first().map(|m| m.theme.name.clone()).unwrap_or_default();
    for (n, _, bg) in palettes() {
        if n == name {
            return Some(bg);
        }
    }
    None
}

fn shape_json(ctx: &Ctx, shape: &Shape) -> Json {
    let xf: Xfrm = resolve::xfrm(ctx, shape);
    let (fill, ph) = resolve::fill(ctx, shape);
    let fill_rgba: Option<Rgba> = match &fill {
        Some(Fill::Solid { color }) => Some(ctx.color(color, ph)),
        _ => ph,
    };
    let mut lines: Vec<Json> = Vec::new();
    let mut plain = String::new();
    if let Some(tb) = &shape.text {
        for p in &tb.paragraphs {
            let mut runs: Vec<Json> = Vec::new();
            for r in &p.runs {
                let rp: RunProps = resolve::run(ctx, shape, p, &r.props);
                let col = resolve::text_color(ctx, &rp);
                runs.push(json!({
                    "text": r.text,
                    "size": rp.size.unwrap_or(18.0),
                    "bold": rp.bold.unwrap_or(false),
                    "italic": rp.italic.unwrap_or(false),
                    "underline": rp.underline.is_some(),
                    "color": rgba_json(col),
                }));
                plain.push_str(&r.text);
            }
            if p.runs.is_empty() {
                plain.push('\n');
            }
            lines.push(json!({"level": p.level, "text": p.text(), "runs": runs}));
        }
    }
    let ph_name = shape.ph_type().map(|t| format!("{:?}", t));
    let is_title = shape.ph_type().is_some_and(PhType::is_title);
    json!({
        "id": shape.id.0,
        "name": shape.name,
        "kind": shape.kind_name(),
        "geom": shape.geom.preset_name().unwrap_or("custom"),
        "x": xf.x,
        "y": xf.y,
        "w": xf.w,
        "h": xf.h,
        "rot": xf.rot,
        "placeholder": ph_name,
        "is_title": is_title,
        "fill": fill_rgba.map(rgba_json),
        "text": plain,
        "paragraphs": lines,
        "text_box": shape.text_box,
        "hidden": shape.hidden,
    })
}

fn scene_json(pres: &Presentation) -> Json {
    let master = pres.masters.first();
    let (tname, tcolors) = match master {
        Some(m) => {
            let sc = m.scheme();
            (sc.name.clone(), sc.colors.iter().map(|c| hex(*c)).collect::<Vec<String>>())
        }
        None => ("none".to_string(), Vec::new()),
    };
    let mut slides: Vec<Json> = Vec::new();
    for (i, slide) in pres.slides.iter().enumerate() {
        let lt = master.and_then(|m| m.layout(slide.layout).map(|l| l.kind)).unwrap_or_default();
        let bg = background_override(pres).unwrap_or_else(|| slide_bg_color(pres, slide));
        let shapes: Vec<Json> = match Ctx::for_slide(pres, slide) {
            Some(ctx) => slide.shapes.iter().map(|s| shape_json(&ctx, s)).collect(),
            None => Vec::new(),
        };
        slides.push(json!({
            "index": i,
            "id": slide.id.0,
            "name": if slide.name.is_empty() { format!("Slide {}", i + 1) } else { slide.name.clone() },
            "layout": layout_type_name(lt),
            "title": slide.title(),
            "background": hex(bg),
            "hidden": slide.hidden,
            "shapes": shapes,
        }));
    }
    json!({
        "ok": true,
        "theme": {"name": tname, "colors": tcolors},
        "slide_size": {"w": pres.slide_size.width, "h": pres.slide_size.height},
        "slides": slides,
        "slide_count": pres.slides.len(),
        "master_count": pres.masters.len(),
    })
}

fn reid_shapes(pres: &mut Presentation, shapes: &mut [Shape]) -> Result<(), String> {
    for s in shapes.iter_mut() {
        let nid = pres.alloc_id().ok_or("presentation id space exhausted")?;
        s.id = ShapeId(nid);
        if let ShapeKind::Group { children, .. } = &mut s.kind {
            // group children are nested Shapes
            let mut ch = children.clone();
            reid_shapes(pres, &mut ch)?;
            *children = ch;
        }
    }
    Ok(())
}

fn push_slide(pres: &mut Presentation, slide: Slide) {
    pres.slides.push(Arc::new(slide));
}

fn set_placeholder_text(pres: &mut Presentation, idx: usize, text: &str, title_only: bool) -> bool {
    let Some(slide_arc) = pres.slides.get_mut(idx) else { return false };
    let slide = Arc::make_mut(slide_arc);
    for s in slide.shapes.iter_mut() {
        let is_title = s.ph_type().is_some_and(PhType::is_title);
        let is_body = s.ph_type().is_some() && !is_title && !s.ph_type().is_some_and(|p| p.is_footer_kind());
        if (title_only && is_title) || (!title_only && is_body) {
            s.text = Some(TextBody::from_text(text));
            return true;
        }
    }
    false
}

fn build_demo() -> Result<Presentation, String> {
    let mut pres = new_presentation(None);
    apply_palette(&mut pres, "Default")?;
    // slide 1 (title)
    let tslide = pres.slides.first().ok_or("new_presentation produced no slide")?.clone();
    let title_ph = tslide
        .shapes
        .iter()
        .find(|s| s.ph_type().is_some_and(PhType::is_title))
        .map(|s| s.id)
        .ok_or("title placeholder missing")?;
    let body_ph = tslide
        .shapes
        .iter()
        .find(|s| s.ph_type().map(|p| !p.is_title() && !p.is_footer_kind()).unwrap_or(false))
        .map(|s| s.id);
    {
        let slide = Arc::make_mut(&mut pres.slides[0]);
        if let Some(s) = slide.shape_mut(title_ph) {
            s.text = Some(TextBody::from_text("DeckCraft Core on OpenHarmony"));
        }
        if let Some(bp) = body_ph {
            if let Some(s) = slide.shape_mut(bp) {
                s.text = Some(TextBody::from_text("Slides, shapes, text and themes driven by deckcraft-model"));
            }
        }
    }

    // slide 2 (title & content)
    if let Some(layout) = layout_of_kind(&pres, LayoutType::TitleAndContent) {
        if let Some(mut s) = new_slide(&mut pres, layout) {
            s.name = "Architecture".into();
            let title_id = s.shapes.iter().find(|x| x.ph_type().is_some_and(PhType::is_title)).map(|x| x.id);
            let body_id = s.shapes.iter().find(|x| x.ph_type().map(|p| !p.is_title() && !p.is_footer_kind()).unwrap_or(false)).map(|x| x.id);
            if let Some(t) = title_id {
                if let Some(sh) = s.shape_mut(t) {
                    sh.text = Some(TextBody::from_text("Bridge architecture"));
                }
            }
            if let Some(b) = body_id {
                if let Some(sh) = s.shape_mut(b) {
                    sh.text = Some(TextBody::from_text("ArkUI workbench -> NAPI -> C ABI\nRust bridge over deckcraft-model\nSerde JSON round trip in filesDir"));
                }
            }
            // decorative shape added through the same helper the UI uses
            let sid = ShapeId(pres.alloc_id().ok_or("ids exhausted")?);
            s.shapes.push(Shape {
                id: sid,
                name: "Accent bar".into(),
                xfrm: Some(Xfrm { x: 60.0, y: 500.0, w: 360.0, h: 18.0, ..Default::default() }),
                geom: Geom::preset("roundRect"),
                fill: Some(Fill::Solid { color: ColorRef::scheme(SchemeSlot::Accent1) }),
                ..Default::default()
            });
            push_slide(&mut pres, s);
        }
    }

    // slide 3 (title & content) with an explicit shape
    if let Some(layout) = layout_of_kind(&pres, LayoutType::TitleAndContent) {
        if let Some(mut s) = new_slide(&mut pres, layout) {
            s.name = "Theme & shapes".into();
            let title_id = s.shapes.iter().find(|x| x.ph_type().is_some_and(PhType::is_title)).map(|x| x.id);
            if let Some(t) = title_id {
                if let Some(sh) = s.shape_mut(t) {
                    sh.text = Some(TextBody::from_text("Change the theme"));
                }
            }
            let a = ShapeId(pres.alloc_id().ok_or("ids exhausted")?);
            s.shapes.push(Shape {
                id: a,
                name: "Accent card".into(),
                xfrm: Some(Xfrm { x: 620.0, y: 120.0, w: 260.0, h: 160.0, ..Default::default() }),
                geom: Geom::preset("roundRect"),
                fill: Some(Fill::Solid { color: ColorRef::rgb(Rgba { r: 68, g: 114, b: 196, a: 255 }) }),
                text: Some(TextBody::from_text("Duplicated from the model")),
                ..Default::default()
            });
            push_slide(&mut pres, s);
        }
    }
    Ok(pres)
}

fn with_pres(mut f: impl FnMut(&mut Presentation) -> Result<Json, String>) -> Json {
    let mut g = PRES.lock().unwrap_or_else(|e| e.into_inner());
    if g.is_none() {
        match build_demo() {
            Ok(p) => *g = Some(p),
            Err(e) => return err(e),
        }
    }
    let pres = g.as_mut().unwrap();
    match f(pres) {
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

#[no_mangle]
pub extern "C" fn dkc_version() -> *mut c_char {
    to_c(
        json!({
            "ok": true,
            "bridge": "deckcraft-ohos-bridge",
            "version": "0.20.0",
            "upstream_tag": UPSTREAM_TAG,
            "upstream_commit": UPSTREAM_COMMIT,
            "crates": CRATES,
        })
        .to_string(),
    )
}

#[no_mangle]
pub extern "C" fn dkc_reset() -> *mut c_char {
    guard(|| match build_demo() {
        Ok(p) => {
            let snap = scene_json(&p);
            let mut g = PRES.lock().unwrap_or_else(|e| e.into_inner());
            *g = Some(p);
            snap
        }
        Err(e) => err(e),
    })
}

#[no_mangle]
pub extern "C" fn dkc_scene() -> *mut c_char {
    guard(|| with_pres(|p| Ok(scene_json(p))))
}

#[no_mangle]
pub extern "C" fn dkc_add_slide(layout: *const c_char) -> *mut c_char {
    let layout = cstr_to_string(layout);
    guard(move || {
        with_pres(|p| {
            let lt = parse_layout_type(&layout);
            let lid = layout_of_kind(p, lt).or_else(|| p.masters.first().and_then(|m| m.layouts.first().map(|l| l.id))).ok_or("no layout in master")?;
            let mut s = new_slide(p, lid).ok_or("cannot allocate slide")?;
            s.name = format!("Slide {}", p.slides.len() + 1);
            push_slide(p, s);
            let mut v = scene_json(p);
            v["current"] = json!(p.slides.len() - 1);
            Ok(v)
        })
    })
}

#[no_mangle]
pub extern "C" fn dkc_dup_slide(index: i32) -> *mut c_char {
    guard(move || {
        with_pres(|p| {
            let i = index.max(0) as usize;
            let src = p.slides.get(i).ok_or("slide index out of range")?.clone();
            let mut dup: Slide = (*src).clone();
            let nid = p.alloc_id().ok_or("ids exhausted")?;
            dup.id = SlideId(nid);
            dup.name = format!("{} copy", if dup.name.is_empty() { format!("Slide {}", i + 1) } else { dup.name.clone() });
            let mut shapes = dup.shapes.clone();
            reid_shapes(p, &mut shapes)?;
            dup.shapes = shapes;
            p.slides.insert(i + 1, Arc::new(dup));
            let mut v = scene_json(p);
            v["current"] = json!(i + 1);
            Ok(v)
        })
    })
}

#[no_mangle]
pub extern "C" fn dkc_del_slide(index: i32) -> *mut c_char {
    guard(move || {
        with_pres(|p| {
            let i = index.max(0) as usize;
            if i >= p.slides.len() {
                return Err("slide index out of range".into());
            }
            if p.slides.len() <= 1 {
                return Err("a presentation keeps at least one slide".into());
            }
            p.slides.remove(i);
            let mut v = scene_json(p);
            v["current"] = json!(i.min(p.slides.len() - 1));
            Ok(v)
        })
    })
}

#[no_mangle]
pub extern "C" fn dkc_move_slide(index: i32, delta: i32) -> *mut c_char {
    guard(move || {
        with_pres(|p| {
            let i = index.max(0) as usize;
            if i >= p.slides.len() {
                return Err("slide index out of range".into());
            }
            let j = (i as i64 + delta as i64).clamp(0, p.slides.len() as i64 - 1) as usize;
            if i != j {
                let s = p.slides.remove(i);
                p.slides.insert(j, s);
            }
            let mut v = scene_json(p);
            v["current"] = json!(j);
            Ok(v)
        })
    })
}

#[no_mangle]
pub extern "C" fn dkc_add_shape(
    slide_index: i32,
    kind: *const c_char,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r: i32,
    g: i32,
    b: i32,
    text: *const c_char,
) -> *mut c_char {
    let kind = cstr_to_string(kind);
    let text = cstr_to_string(text);
    guard(move || {
        with_pres(|p| {
            let i = slide_index.max(0) as usize;
            if i >= p.slides.len() {
                return Err("slide index out of range".into());
            }
            let sid = ShapeId(p.alloc_id().ok_or("ids exhausted")?);
            let geom = match kind.as_str() {
                "ellipse" => Geom::preset("ellipse"),
                "roundrect" => Geom::preset("roundRect"),
                "triangle" => Geom::preset("triangle"),
                _ => Geom::preset("rect"),
            };
            let fill = if kind == "none" { Some(Fill::None) } else { Some(Fill::Solid { color: rgb(r, g, b) }) };
            let shape = Shape {
                id: sid,
                name: format!("Shape {}", sid.0),
                xfrm: Some(Xfrm { x, y, w: w.max(8.0), h: h.max(8.0), ..Default::default() }),
                geom,
                fill,
                text: if text.is_empty() { None } else { Some(TextBody::from_text(&text)) },
                ..Default::default()
            };
            let slide = Arc::make_mut(&mut p.slides[i]);
            slide.shapes.push(shape);
            let mut v = scene_json(p);
            v["current"] = json!(i);
            v["shape_id"] = json!(sid.0);
            Ok(v)
        })
    })
}

#[no_mangle]
pub extern "C" fn dkc_set_text(slide_index: i32, shape_id: i32, text: *const c_char) -> *mut c_char {
    let text = cstr_to_string(text);
    guard(move || {
        with_pres(|p| {
            let i = slide_index.max(0) as usize;
            let sid = ShapeId(shape_id.max(0) as u32);
            let slide = p.slides.get_mut(i).ok_or("slide index out of range")?;
            let slide = Arc::make_mut(slide);
            let sh = slide.shape_mut(sid).ok_or("shape not found")?;
            match &mut sh.text {
                Some(tb) => {
                    // upstream edit op: keeps the first run's character formatting
                    edit::replace_text(tb, &text);
                }
                None => sh.text = Some(TextBody::from_text(&text)),
            }
            let mut v = scene_json(p);
            v["current"] = json!(i);
            Ok(v)
        })
    })
}

#[no_mangle]
pub extern "C" fn dkc_style_text(
    slide_index: i32,
    shape_id: i32,
    size: f64,
    bold: i32,
    italic: i32,
    underline: i32,
    r: i32,
    g: i32,
    b: i32,
) -> *mut c_char {
    guard(move || {
        with_pres(|p| {
            let i = slide_index.max(0) as usize;
            let sid = ShapeId(shape_id.max(0) as u32);
            let slide = p.slides.get_mut(i).ok_or("slide index out of range")?;
            let slide = Arc::make_mut(slide);
            let sh = slide.shape_mut(sid).ok_or("shape not found")?;
            let Some(tb) = sh.text.as_mut() else {
                return Err("shape has no text body".into());
            };
            let col = rgb(r, g, b);
            // upstream edit op: format every run of the text body
            edit::format_all(tb, &|rp: &mut RunProps| {
                if size > 0.0 {
                    rp.size = Some(size);
                }
                rp.bold = Some(bold != 0);
                rp.italic = Some(italic != 0);
                rp.underline = if underline != 0 { Some("sng".to_string()) } else { None };
                rp.fill = Some(Fill::Solid { color: col.clone() });
            });
            let mut v = scene_json(p);
            v["current"] = json!(i);
            Ok(v)
        })
    })
}

#[no_mangle]
pub extern "C" fn dkc_set_theme(name: *const c_char) -> *mut c_char {
    let name = cstr_to_string(name);
    guard(move || {
        with_pres(|p| {
            let pname = apply_palette(p, &name)?;
            let mut v = scene_json(p);
            v["palette"] = json!(pname);
            Ok(v)
        })
    })
}

#[no_mangle]
pub extern "C" fn dkc_save(path: *const c_char) -> *mut c_char {
    let path = cstr_to_string(path);
    guard(move || {
        with_pres(|p| {
            if path.trim().is_empty() {
                return Ok(err("filesDir path unavailable"));
            }
            match serde_json::to_string_pretty(&*p) {
                Ok(s) => match std::fs::write(&path, s.as_bytes()) {
                    Ok(()) => Ok(json!({"ok": true, "path": path, "bytes": s.len(), "slides": p.slides.len()})),
                    Err(e) => Ok(err(format!("write failed: {e}"))),
                },
                Err(e) => Ok(err(format!("serialize failed: {e}"))),
            }
        })
    })
}

#[no_mangle]
pub extern "C" fn dkc_load(path: *const c_char) -> *mut c_char {
    let path = cstr_to_string(path);
    guard(move || {
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => return err(format!("read failed: {e}")),
        };
        match serde_json::from_str::<Presentation>(&text) {
            Ok(p) => {
                let snap = scene_json(&p);
                let mut g = PRES.lock().unwrap_or_else(|e| e.into_inner());
                *g = Some(p);
                snap
            }
            Err(e) => err(format!("parse failed: {e}")),
        }
    })
}

#[no_mangle]
pub extern "C" fn dkc_free_string(s: *mut c_char) {
    if !s.is_null() {
        unsafe {
            drop(CString::from_raw(s));
        }
    }
}

#[allow(dead_code)]
fn _bg_keep(_: &Background) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(f: impl FnOnce() -> *mut c_char) -> Json {
        let p = f();
        let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
        dkc_free_string(p);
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
        let v = call(dkc_version);
        assert_eq!(v["upstream_tag"], "v0.20.0");
        assert_eq!(v["crates"][0], "deckcraft-model");
    }

    #[test]
    fn demo_deck_has_slides_shapes_and_resolved_text() {
        let _g = lock();
        let s = call(dkc_reset);
        assert_eq!(s["ok"], true, "{s}");
        assert_eq!(s["slide_count"], 3);
        let slides = s["slides"].as_array().unwrap();
        let s0 = &slides[0];
        let shapes = s0["shapes"].as_array().unwrap();
        assert!(!shapes.is_empty());
        let title = shapes.iter().find(|x| x["is_title"] == true).unwrap();
        assert_eq!(title["text"], "DeckCraft Core on OpenHarmony");
        let w = title["w"].as_f64().unwrap();
        assert!(w > 100.0, "placeholder xfrm resolved from layout, got {w}");
        let s1 = &slides[1];
        let bar = s1["shapes"].as_array().unwrap().iter().find(|x| x["name"] == "Accent bar").unwrap();
        // the accent bar uses SchemeSlot::Accent1, resolved through Master.theme.colors[4]
        let accent = s["theme"]["colors"][4].as_str().unwrap().to_string();
        let a = u8::from_str_radix(&accent[0..2], 16).unwrap() as i64;
        assert_eq!(bar["fill"][0].as_i64().unwrap(), a, "accent1 {} vs bar fill {}", accent, bar["fill"]);
        assert!(bar["w"].as_f64().unwrap() == 360.0);
    }

    #[test]
    fn add_duplicate_reorder_delete_slides() {
        let _g = lock();
        call(dkc_reset);
        let s = call(|| dkc_add_slide(cs("content").as_ptr()));
        assert_eq!(s["slide_count"], 4);
        let cur = s["current"].as_i64().unwrap();
        let s = call(|| dkc_dup_slide(cur as i32));
        assert_eq!(s["slide_count"], 5);
        let dup_idx = s["current"].as_i64().unwrap();
        assert_eq!(dup_idx, cur + 1);
        let s = call(|| dkc_move_slide(dup_idx as i32, -1));
        assert_eq!(s["current"].as_i64().unwrap(), cur);
        let s = call(|| dkc_del_slide(cur as i32));
        assert_eq!(s["slide_count"], 4);
    }

    #[test]
    fn shape_text_and_style_edits_use_upstream_model() {
        let _g = lock();
        call(dkc_reset);
        let s = call(|| dkc_add_shape(2, cs("roundrect").as_ptr(), 100.0, 120.0, 300.0, 120.0, 200, 30, 60, cs("Hello slide").as_ptr()));
        let sid = s["shape_id"].as_i64().unwrap() as i32;
        let shapes = s["slides"].as_array().unwrap()[2]["shapes"].as_array().unwrap().clone();
        let sh = shapes.iter().find(|x| x["id"].as_i64() == Some(sid as i64)).unwrap();
        assert_eq!(sh["text"], "Hello slide");
        assert_eq!(sh["fill"][0], 200);
        let s = call(|| dkc_style_text(2, sid, 32.0, 1, 1, 1, 255, 255, 255));
        let shapes = s["slides"].as_array().unwrap()[2]["shapes"].as_array().unwrap().clone();
        let sh = shapes.iter().find(|x| x["id"].as_i64() == Some(sid as i64)).unwrap();
        let run = &sh["paragraphs"][0]["runs"][0];
        assert_eq!(run["size"], 32.0);
        assert_eq!(run["bold"], true);
        assert_eq!(run["color"][0], 255);
        let s = call(|| dkc_set_text(2, sid, cs("Updated title").as_ptr()));
        let shapes = s["slides"].as_array().unwrap()[2]["shapes"].as_array().unwrap().clone();
        let sh = shapes.iter().find(|x| x["id"].as_i64() == Some(sid as i64)).unwrap();
        assert_eq!(sh["text"], "Updated title");
        assert_eq!(sh["paragraphs"][0]["runs"][0]["bold"], true, "replace_text keeps run formatting");
    }

    #[test]
    fn theme_change_updates_scheme_and_json_roundtrip() {
        let _g = lock();
        call(dkc_reset);
        let s = call(|| dkc_set_theme(cs("Aurora").as_ptr()));
        assert_eq!(s["theme"]["name"], "Aurora");
        assert_eq!(s["theme"]["colors"][4], "7c3aed");
        let j = call(|| dkc_save(cs("").as_ptr()));
        assert_eq!(j["ok"], false);
        let p = std::env::temp_dir().join("ac3b-deckcraft-test.json");
        let pp = p.to_string_lossy().to_string();
        let r = call(|| dkc_save(cs(&pp).as_ptr()));
        assert_eq!(r["ok"], true, "{r}");
        let r = call(|| dkc_load(cs(&pp).as_ptr()));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["theme"]["name"], "Aurora");
        assert_eq!(r["slide_count"], 3);
        let _ = std::fs::remove_file(&p);
    }
}
