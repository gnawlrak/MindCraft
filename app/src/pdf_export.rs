use crate::canvas::{self, ExportNode, ExportScene};
use crate::document::Document;
use eframe::egui::{self, Color32, Pos2, Rect};
use flate2::{write::ZlibEncoder, Compression};
use serde_json::Value;
use std::collections::HashMap;
use std::fmt::Write as FmtWrite;
use std::io::{Cursor, Write};
use std::sync::Arc;
use ttf_parser::{Face, OutlineBuilder};

fn is_cjk(c: char) -> bool {
    matches!(
        c as u32,
        0x3000..=0x30ff
            | 0x3400..=0x9fff
            | 0xac00..=0xd7af
            | 0xf900..=0xfaff
            | 0xff00..=0xffef
            | 0x20000..=0x3134f
    )
}

struct PdfOutlineSink<'a> {
    out: &'a mut String,
    bx: f32,
    by: f32,
    scale: f32,
    skew: f32,
    cur: (f32, f32),
}

impl<'a> PdfOutlineSink<'a> {
    fn pt(&self, x: f32, y: f32) -> (f32, f32) {
        (self.bx + (x + y * self.skew) * self.scale, self.by + y * self.scale)
    }
}

impl OutlineBuilder for PdfOutlineSink<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let (px, py) = self.pt(x, y);
        self.cur = (px, py);
        let _ = writeln!(self.out, "{px:.2} {py:.2} m");
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let (px, py) = self.pt(x, y);
        self.cur = (px, py);
        let _ = writeln!(self.out, "{px:.2} {py:.2} l");
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (p0x, p0y) = self.cur;
        let (p1x, p1y) = self.pt(x1, y1);
        let (p2x, p2y) = self.pt(x, y);
        let c1x = p0x + (p1x - p0x) * (2.0 / 3.0);
        let c1y = p0y + (p1y - p0y) * (2.0 / 3.0);
        let c2x = p2x + (p1x - p2x) * (2.0 / 3.0);
        let c2y = p2y + (p1y - p2y) * (2.0 / 3.0);
        self.cur = (p2x, p2y);
        let _ = writeln!(
            self.out,
            "{c1x:.2} {c1y:.2} {c2x:.2} {c2y:.2} {p2x:.2} {p2y:.2} c"
        );
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (c1x, c1y) = self.pt(x1, y1);
        let (c2x, c2y) = self.pt(x2, y2);
        let (px, py) = self.pt(x, y);
        self.cur = (px, py);
        let _ = writeln!(
            self.out,
            "{c1x:.2} {c1y:.2} {c2x:.2} {c2y:.2} {px:.2} {py:.2} c"
        );
    }

    fn close(&mut self) {
        self.out.push_str("h\n");
    }
}

struct FontBank {
    defaults: Vec<Arc<egui::FontData>>,
    custom: HashMap<String, Option<Arc<egui::FontData>>>,
}

impl FontBank {
    fn new() -> Self {
        let defs = crate::interface::font_definitions();
        let mut defaults = Vec::new();
        if let Some(names) = defs.families.get(&egui::FontFamily::Proportional) {
            for name in names {
                if let Some(data) = defs.font_data.get(name) {
                    defaults.push(data.clone());
                }
            }
        }
        Self {
            defaults,
            custom: HashMap::new(),
        }
    }

    fn custom_font(&mut self, family: &str) -> Option<Arc<egui::FontData>> {
        let key = family.trim();
        if matches!(key, "" | "NeverMind" | "sans-serif") {
            return None;
        }
        if let Some(cached) = self.custom.get(key) {
            return cached.clone();
        }
        let loaded = crate::fonts::font_data_for_family(key);
        self.custom.insert(key.to_owned(), loaded.clone());
        loaded
    }

    fn resolve_glyph<'a>(
        &'a mut self,
        ch: char,
        primary_family: &str,
        cjk_family: &str,
    ) -> Option<(Arc<egui::FontData>, ttf_parser::GlyphId)> {
        let mut candidates: Vec<Arc<egui::FontData>> = Vec::with_capacity(self.defaults.len() + 2);
        if is_cjk(ch) {
            if let Some(f) = self.custom_font(cjk_family) {
                candidates.push(f);
            }
            if let Some(f) = self.custom_font(primary_family) {
                candidates.push(f);
            }
        } else {
            if let Some(f) = self.custom_font(primary_family) {
                candidates.push(f);
            }
            if let Some(f) = self.custom_font(cjk_family) {
                candidates.push(f);
            }
        }
        candidates.extend(self.defaults.iter().cloned());

        for data in candidates {
            if let Ok(face) = Face::parse(&data.font, data.index) {
                if let Some(gid) = face.glyph_index(ch) {
                    return Some((data, gid));
                }
            }
        }
        None
    }

    fn measure_line(&mut self, text: &str, size: f32, primary: &str, cjk: &str) -> (f32, f32, f32) {
        let mut width = 0.0_f32;
        let mut ascent = size * 0.8;
        let mut descent = -size * 0.2;
        let mut set_metrics = false;
        for ch in text.chars() {
            if let Some((data, gid)) = self.resolve_glyph(ch, primary, cjk) {
                if let Ok(face) = Face::parse(&data.font, data.index) {
                    let upem = f32::from(face.units_per_em().max(1));
                    let sc = size / upem;
                    if !set_metrics {
                        ascent = f32::from(face.ascender()) * sc;
                        descent = f32::from(face.descender()) * sc;
                        set_metrics = true;
                    }
                    let adv = face.glyph_hor_advance(gid).unwrap_or((upem * 0.5) as u16);
                    width += f32::from(adv) * sc;
                    continue;
                }
            }
            width += size * 0.5;
        }
        (width, ascent, descent)
    }
}

struct PageBuilder {
    bounds: Rect,
    buf: String,
    alphas: Vec<u8>,
    alpha_map: HashMap<u8, usize>,
    images: Vec<(String, u32, u32, Vec<u8>)>,
}

impl PageBuilder {
    fn new(bounds: Rect) -> Self {
        let mut alpha_map = HashMap::new();
        alpha_map.insert(255, 0);
        Self {
            bounds,
            buf: String::new(),
            alphas: vec![255],
            alpha_map,
            images: Vec::new(),
        }
    }

    fn px(&self, x: f32) -> f32 {
        x - self.bounds.left()
    }

    fn py(&self, y: f32) -> f32 {
        self.bounds.bottom() - y
    }

    fn set_alpha(&mut self, a: u8) {
        let idx = if let Some(&i) = self.alpha_map.get(&a) {
            i
        } else {
            let i = self.alphas.len();
            self.alphas.push(a);
            self.alpha_map.insert(a, i);
            i
        };
        let _ = writeln!(self.buf, "/gs{idx} gs");
    }

    fn set_fill(&mut self, c: Color32) {
        self.set_alpha(c.a());
        let _ = writeln!(
            self.buf,
            "{:.4} {:.4} {:.4} rg",
            f32::from(c.r()) / 255.0,
            f32::from(c.g()) / 255.0,
            f32::from(c.b()) / 255.0
        );
    }

    fn set_stroke(&mut self, c: Color32, width: f32) {
        self.set_alpha(c.a());
        let _ = writeln!(
            self.buf,
            "{:.4} {:.4} {:.4} RG {:.2} w 1 J 1 j",
            f32::from(c.r()) / 255.0,
            f32::from(c.g()) / 255.0,
            f32::from(c.b()) / 255.0,
            width.max(0.1)
        );
    }

    fn set_dash(&mut self, pattern: &str) {
        match pattern {
            "dash" => self.buf.push_str("[6 4] 0 d\n"),
            "longDash" => self.buf.push_str("[12 6] 0 d\n"),
            "dot" => self.buf.push_str("[2 3] 0 d\n"),
            "dashDot" => self.buf.push_str("[10 4 2 4] 0 d\n"),
            _ => self.buf.push_str("[] 0 d\n"),
        }
    }

    fn reset_dash(&mut self) {
        self.buf.push_str("[] 0 d\n");
    }

    fn trace_rounded_rect(&mut self, r: Rect, rad: f32) {
        let rad = rad.min(r.width() * 0.5).min(r.height() * 0.5).max(0.0);
        let x0 = self.px(r.left());
        let x1 = self.px(r.right());
        let y0 = self.py(r.bottom());
        let y1 = self.py(r.top());
        if rad <= 0.05 {
            let _ = writeln!(
                self.buf,
                "{x0:.2} {y0:.2} {:.2} {:.2} re",
                x1 - x0,
                y1 - y0
            );
            return;
        }
        let k = rad * 0.552_284_7;
        let _ = writeln!(self.buf, "{:.2} {y0:.2} m", x0 + rad);
        let _ = writeln!(self.buf, "{:.2} {y0:.2} l", x1 - rad);
        let _ = writeln!(
            self.buf,
            "{:.2} {y0:.2} {x1:.2} {:.2} {x1:.2} {:.2} c",
            x1 - rad + k,
            y0 + rad - k,
            y0 + rad
        );
        let _ = writeln!(self.buf, "{x1:.2} {:.2} l", y1 - rad);
        let _ = writeln!(
            self.buf,
            "{x1:.2} {:.2} {:.2} {y1:.2} {:.2} {y1:.2} c",
            y1 - rad + k,
            x1 - rad + k,
            x1 - rad
        );
        let _ = writeln!(self.buf, "{:.2} {y1:.2} l", x0 + rad);
        let _ = writeln!(
            self.buf,
            "{:.2} {y1:.2} {x0:.2} {:.2} {x0:.2} {:.2} c",
            x0 + rad - k,
            y1 - rad + k,
            y1 - rad
        );
        let _ = writeln!(self.buf, "{x0:.2} {:.2} l", y0 + rad);
        let _ = writeln!(
            self.buf,
            "{x0:.2} {:.2} {:.2} {y0:.2} {:.2} {y0:.2} c h",
            y0 + rad - k,
            x0 + rad - k,
            x0 + rad
        );
    }

    fn trace_ellipse(&mut self, r: Rect) {
        let cx = self.px(r.center().x);
        let cy = self.py(r.center().y);
        let rx = r.width() * 0.5;
        let ry = r.height() * 0.5;
        let kx = rx * 0.552_284_7;
        let ky = ry * 0.552_284_7;
        let _ = writeln!(self.buf, "{:.2} {cy:.2} m", cx + rx);
        let _ = writeln!(
            self.buf,
            "{:.2} {:.2} {:.2} {:.2} {cx:.2} {:.2} c",
            cx + rx,
            cy + ky,
            cx + kx,
            cy + ry,
            cy + ry
        );
        let _ = writeln!(
            self.buf,
            "{:.2} {:.2} {:.2} {:.2} {:.2} {cy:.2} c",
            cx - kx,
            cy + ry,
            cx - rx,
            cy + ky,
            cx - rx
        );
        let _ = writeln!(
            self.buf,
            "{:.2} {:.2} {:.2} {:.2} {cx:.2} {:.2} c",
            cx - rx,
            cy - ky,
            cx - kx,
            cy - ry,
            cy - ry
        );
        let _ = writeln!(
            self.buf,
            "{:.2} {:.2} {:.2} {:.2} {:.2} {cy:.2} c h",
            cx + kx,
            cy - ry,
            cx + rx,
            cy - ky,
            cx + rx
        );
    }

    fn trace_poly(&mut self, pts: &[Pos2], close: bool) {
        if pts.is_empty() {
            return;
        }
        let _ = writeln!(self.buf, "{:.2} {:.2} m", self.px(pts[0].x), self.py(pts[0].y));
        for pt in &pts[1..] {
            let _ = writeln!(self.buf, "{:.2} {:.2} l", self.px(pt.x), self.py(pt.y));
        }
        if close {
            self.buf.push_str("h\n");
        }
    }

    fn draw_text_line(
        &mut self,
        fonts: &mut FontBank,
        text: &str,
        x_left: f32,
        y_baseline_pdf: f32,
        size: f32,
        color: Color32,
        bold: bool,
        italic: bool,
        primary: &str,
        cjk: &str,
    ) {
        if text.is_empty() || color.a() == 0 {
            return;
        }
        self.buf.push_str("q\n");
        self.set_fill(color);
        if bold {
            self.set_stroke(color, (size * 0.035).max(0.25));
        }
        let skew = if italic { 0.18 } else { 0.0 };
        let mut cursor_x = x_left;
        for ch in text.chars() {
            let Some((data, gid)) = fonts.resolve_glyph(ch, primary, cjk) else {
                cursor_x += size * 0.5;
                continue;
            };
            let Ok(face) = Face::parse(&data.font, data.index) else {
                cursor_x += size * 0.5;
                continue;
            };
            let upem = f32::from(face.units_per_em().max(1));
            let scale = size / upem;
            let before = self.buf.len();
            let mut sink = PdfOutlineSink {
                out: &mut self.buf,
                bx: cursor_x,
                by: y_baseline_pdf,
                scale,
                skew,
                cur: (cursor_x, y_baseline_pdf),
            };
            let outlined = face.outline_glyph(gid, &mut sink).is_some();
            if outlined && self.buf.len() > before {
                self.buf.push_str(if bold { "B\n" } else { "f\n" });
            }
            let adv = face.glyph_hor_advance(gid).unwrap_or((upem * 0.5) as u16);
            cursor_x += f32::from(adv) * scale;
        }
        self.buf.push_str("Q\n");
    }

    fn draw_endpoint(&mut self, b: Pos2, side: f32, endpoint: &str, stroke: egui::Stroke) {
        if stroke.width <= 0.0 || stroke.color.a() == 0 {
            return;
        }
        let r = (stroke.width * 2.2).clamp(3.0, 8.0);
        let tip = b;
        match endpoint {
            "triangle" => {
                let pts = [
                    tip,
                    egui::pos2(tip.x - side * r * 1.6, tip.y - r * 0.8),
                    egui::pos2(tip.x - side * r * 1.6, tip.y + r * 0.8),
                ];
                self.set_fill(stroke.color);
                self.trace_poly(&pts, true);
                self.buf.push_str("f\n");
            }
            "dot" => {
                let c = egui::pos2(tip.x - side * r * 0.6, tip.y);
                let rect = Rect::from_center_size(c, egui::Vec2::splat(r * 1.3));
                self.set_fill(stroke.color);
                self.trace_ellipse(rect);
                self.buf.push_str("f\n");
            }
            "square" => {
                let c = egui::pos2(tip.x - side * r * 0.6, tip.y);
                let rect = Rect::from_center_size(c, egui::Vec2::splat(r * 1.3));
                self.set_fill(stroke.color);
                self.trace_rounded_rect(rect, 0.0);
                self.buf.push_str("f\n");
            }
            "diamond" => {
                let c = egui::pos2(tip.x - side * r, tip.y);
                let pts = [
                    egui::pos2(c.x, c.y - r * 0.85),
                    egui::pos2(c.x + r, c.y),
                    egui::pos2(c.x, c.y + r * 0.85),
                    egui::pos2(c.x - r, c.y),
                ];
                self.set_fill(stroke.color);
                self.trace_poly(&pts, true);
                self.buf.push_str("f\n");
            }
            "bar" => {
                self.set_stroke(stroke.color, stroke.width.max(1.2));
                self.reset_dash();
                self.trace_poly(
                    &[
                        egui::pos2(tip.x, tip.y - r * 0.9),
                        egui::pos2(tip.x, tip.y + r * 0.9),
                    ],
                    false,
                );
                self.buf.push_str("S\n");
            }
            "circle" => {
                let c = egui::pos2(tip.x - side * r * 0.7, tip.y);
                let rect = Rect::from_center_size(c, egui::Vec2::splat(r * 1.3));
                self.set_fill(Color32::WHITE);
                self.trace_ellipse(rect);
                self.buf.push_str("f\n");
                self.set_stroke(stroke.color, stroke.width.max(1.1));
                self.trace_ellipse(rect);
                self.buf.push_str("S\n");
            }
            _ => {}
        }
    }

    fn draw_node_shape(&mut self, n: &ExportNode) {
        let r = n.rect;
        let radius = if n.classic {
            8.0
        } else if n.depth == 0 {
            9.0
        } else {
            6.0
        };
        if n.shape == "underline" {
            if n.fill.a() > 0 {
                self.set_fill(n.fill);
                self.trace_rounded_rect(r, 0.0);
                self.buf.push_str("f\n");
            }
            if n.border.width > 0.0 && n.border.color.a() > 0 && n.border_pattern != "none" {
                self.set_stroke(n.border.color, n.border.width);
                self.set_dash(&n.border_pattern);
                self.trace_poly(&[r.left_bottom(), r.right_bottom()], false);
                self.buf.push_str("S\n");
                self.reset_dash();
            }
            return;
        }
        if n.shape == "stack" {
            let off = egui::vec2(3.0, 3.0);
            let back_fill = n.fill.gamma_multiply(0.85);
            if back_fill.a() > 0 {
                self.set_fill(back_fill);
                self.trace_rounded_rect(r.translate(off), radius);
                self.buf.push_str("f\n");
            }
            if n.border.width > 0.0 && n.border.color.a() > 0 && n.border_pattern != "none" {
                self.set_stroke(n.border.color, n.border.width);
                self.trace_rounded_rect(r.translate(off), radius);
                self.buf.push_str("S\n");
            }
        }
        let rad = match n.shape.as_str() {
            "rect" => 0.0,
            "ellipserect" | "ellipticrectangle" => r.height() * 0.5,
            _ => radius,
        };
        let trace = |pb: &mut Self| match n.shape.as_str() {
            "ellipse" => pb.trace_ellipse(r),
            "diamond" => pb.trace_poly(
                &[r.center_top(), r.right_center(), r.center_bottom(), r.left_center()],
                true,
            ),
            "parallelogram" => {
                let skew = (r.width() * 0.12).min(18.0);
                pb.trace_poly(
                    &[
                        r.left_top() + egui::vec2(skew, 0.0),
                        r.right_top(),
                        r.right_bottom() - egui::vec2(skew, 0.0),
                        r.left_bottom(),
                    ],
                    true,
                );
            }
            "hexagon" => {
                let d = (r.height() * 0.26).min(r.width() * 0.22);
                pb.trace_poly(
                    &[
                        r.left_top() + egui::vec2(d, 0.0),
                        r.right_top() - egui::vec2(d, 0.0),
                        r.right_center(),
                        r.right_bottom() - egui::vec2(d, 0.0),
                        r.left_bottom() + egui::vec2(d, 0.0),
                        r.left_center(),
                    ],
                    true,
                );
            }
            "cloud" => {
                let pts: Vec<Pos2> = (0..48)
                    .map(|i| {
                        let a = i as f32 * std::f32::consts::TAU / 48.0;
                        let bump = 1.0 + 0.08 * (a * 7.0).sin().abs();
                        r.center() + egui::Vec2::angled(a) * r.size() * 0.5 * bump
                    })
                    .collect();
                pb.trace_poly(&pts, true);
            }
            _ => pb.trace_rounded_rect(r, rad),
        };
        if n.fill.a() > 0 {
            self.set_fill(n.fill);
            trace(self);
            self.buf.push_str("f\n");
        }
        if n.border.width > 0.0 && n.border.color.a() > 0 && n.border_pattern != "none" {
            self.set_stroke(n.border.color, n.border.width);
            self.set_dash(&n.border_pattern);
            trace(self);
            self.buf.push_str("S\n");
            self.reset_dash();
        }
        if n.callout {
            let tail = [
                r.left_bottom() + egui::vec2(6.0, -1.0),
                r.left_bottom() + egui::vec2(-6.0, 9.0),
                r.left_bottom() + egui::vec2(15.0, -1.0),
            ];
            if n.fill.a() > 0 {
                self.set_fill(n.fill);
                self.trace_poly(&tail, true);
                self.buf.push_str("f\n");
            }
            if n.border.width > 0.0 && n.border.color.a() > 0 {
                self.set_stroke(n.border.color, n.border.width);
                self.trace_poly(&tail, true);
                self.buf.push_str("S\n");
            }
        }
    }

    fn embed_image(&mut self, doc: &Document, member: &str, slot: Rect, bg: Color32) {
        let Some(raw) = doc.read_resource_bytes(member) else {
            return;
        };
        let Ok(dyn_img) = image::load_from_memory(&raw) else {
            return;
        };
        let rgba = dyn_img.to_rgba8();
        let (w, h) = (rgba.width(), rgba.height());
        if w == 0 || h == 0 {
            return;
        }
        let mut rgb_bytes = Vec::with_capacity((w * h * 3) as usize);
        let (br, bgc, bb) = (f32::from(bg.r()), f32::from(bg.g()), f32::from(bg.b()));
        for px in rgba.pixels() {
            let a = f32::from(px[3]) / 255.0;
            rgb_bytes.push((f32::from(px[0]) * a + br * (1.0 - a)).round() as u8);
            rgb_bytes.push((f32::from(px[1]) * a + bgc * (1.0 - a)).round() as u8);
            rgb_bytes.push((f32::from(px[2]) * a + bb * (1.0 - a)).round() as u8);
        }
        let mut jpg = Cursor::new(Vec::new());
        let Some(rgb_img) = image::RgbImage::from_raw(w, h, rgb_bytes) else {
            return;
        };
        if rgb_img.write_to(&mut jpg, image::ImageFormat::Jpeg).is_err() {
            return;
        }
        let name = format!("Im{}", self.images.len());
        let scale = (slot.width() / w as f32).min(slot.height() / h as f32);
        let dw = w as f32 * scale;
        let dh = h as f32 * scale;
        let dx = self.px(slot.center().x - dw * 0.5);
        let dy = self.py(slot.center().y + dh * 0.5);
        let _ = writeln!(self.buf, "q {dw:.2} 0 0 {dh:.2} {dx:.2} {dy:.2} cm /{name} Do Q");
        self.images.push((name, w, h, jpg.into_inner()));
    }
}

fn render_scene_page(
    scene: &ExportScene,
    doc: &Document,
    fonts: &mut FontBank,
) -> PageBuilder {
    let mut pb = PageBuilder::new(scene.bounds);
    let w = scene.bounds.width().max(1.0);
    let h = scene.bounds.height().max(1.0);

    // 1. Paper background
    pb.set_fill(scene.paper);
    let _ = writeln!(pb.buf, "0 0 {w:.2} {h:.2} re f");

    // 2. Boundaries
    for bd in &scene.boundaries {
        let r = bd.rect;
        if matches!(bd.shape.as_str(), "wave" | "scalloped") {
            let mut pts = Vec::new();
            let steps = 16usize;
            for i in 0..steps {
                let t = i as f32 / steps as f32;
                pts.push(egui::pos2(
                    r.left() + r.width() * t,
                    r.top() + (t * std::f32::consts::TAU * 3.0).sin() * 2.5,
                ));
            }
            for i in 0..steps {
                let t = i as f32 / steps as f32;
                pts.push(egui::pos2(
                    r.right() + (t * std::f32::consts::TAU * 2.0).sin() * 2.5,
                    r.top() + r.height() * t,
                ));
            }
            for i in 0..steps {
                let t = i as f32 / steps as f32;
                pts.push(egui::pos2(
                    r.right() - r.width() * t,
                    r.bottom() + (t * std::f32::consts::TAU * 3.0).sin() * 2.5,
                ));
            }
            for i in 0..steps {
                let t = i as f32 / steps as f32;
                pts.push(egui::pos2(
                    r.left() + (t * std::f32::consts::TAU * 2.0).sin() * 2.5,
                    r.bottom() - r.height() * t,
                ));
            }
            if bd.fill.a() > 0 {
                pb.set_fill(bd.fill);
                pb.trace_poly(&pts, true);
                pb.buf.push_str("f\n");
            }
            if bd.stroke.width > 0.0 && bd.stroke.color.a() > 0 {
                pb.set_stroke(bd.stroke.color, bd.stroke.width);
                pb.set_dash(if bd.dashed { "dash" } else { "solid" });
                pb.trace_poly(&pts, true);
                pb.buf.push_str("S\n");
                pb.reset_dash();
            }
        } else {
            let rad = if bd.shape == "rect" { 0.0 } else { 8.0 };
            if bd.fill.a() > 0 {
                pb.set_fill(bd.fill);
                pb.trace_rounded_rect(r, rad);
                pb.buf.push_str("f\n");
            }
            if bd.stroke.width > 0.0 && bd.stroke.color.a() > 0 {
                pb.set_stroke(bd.stroke.color, bd.stroke.width);
                pb.set_dash(if bd.dashed { "dash" } else { "solid" });
                pb.trace_rounded_rect(r, rad);
                pb.buf.push_str("S\n");
                pb.reset_dash();
            }
        }
        if !bd.title.is_empty() {
            let (_, asc, _) = fonts.measure_line(&bd.title, bd.font, "", "");
            let tx = pb.px(r.left() + 11.0);
            let ty = pb.py(r.top() + 5.0 + asc);
            pb.draw_text_line(fonts, &bd.title, tx, ty, bd.font, bd.text, false, false, "", "");
        }
    }

    // 3. Edges
    for edge in &scene.edges {
        if edge.stroke.is_empty() || edge.pattern == "none" {
            continue;
        }
        pb.set_stroke(edge.stroke.color, edge.stroke.width);
        pb.set_dash(&edge.pattern);
        let side = if edge.to.x >= edge.from.x { 1.0 } else { -1.0 };
        match edge.class.as_str() {
            "straight" => pb.trace_poly(&[edge.from, edge.to], false),
            "elbow" | "roundedElbow" => {
                let mx = (edge.from.x + edge.to.x) * 0.5;
                pb.trace_poly(
                    &[
                        edge.from,
                        egui::pos2(mx, edge.from.y),
                        egui::pos2(mx, edge.to.y),
                        edge.to,
                    ],
                    false,
                );
            }
            "bracket" => {
                let rail = edge.from.x + side * 16.0_f32.min((edge.to.x - edge.from.x).abs() * 0.5);
                pb.trace_poly(
                    &[
                        edge.from,
                        egui::pos2(rail, edge.from.y),
                        egui::pos2(rail, edge.to.y),
                        edge.to,
                    ],
                    false,
                );
            }
            _ => {
                let _ = writeln!(
                    pb.buf,
                    "{:.2} {:.2} m {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c",
                    pb.px(edge.from.x),
                    pb.py(edge.from.y),
                    pb.px(edge.c1.x),
                    pb.py(edge.c1.y),
                    pb.px(edge.c2.x),
                    pb.py(edge.c2.y),
                    pb.px(edge.to.x),
                    pb.py(edge.to.y),
                );
            }
        }
        pb.buf.push_str("S\n");
        pb.reset_dash();
        pb.draw_endpoint(edge.to, side, &edge.endpoint, edge.stroke);
    }

    // 4. Summaries
    for (pts, tip, stroke) in &scene.summaries {
        if stroke.width <= 0.0 || stroke.color.a() == 0 {
            continue;
        }
        pb.set_stroke(stroke.color, stroke.width);
        pb.trace_poly(pts, false);
        pb.buf.push_str("S\n");
        pb.trace_poly(&[pts[3], *tip], false);
        pb.buf.push_str("S\n");
    }

    // 5. Relationships
    for rel in &scene.relations {
        let [p0, p1, p2, p3] = rel.points;
        pb.set_stroke(rel.stroke.color, rel.stroke.width);
        pb.set_dash(&rel.line_pattern);
        let mid = match rel.line_class.as_str() {
            "straight" => {
                pb.trace_poly(&[p0, p3], false);
                pb.buf.push_str("S\n");
                p0.lerp(p3, 0.5)
            }
            "elbow" => {
                let mx = (p1.x + p2.x) * 0.5;
                pb.trace_poly(&[p0, egui::pos2(mx, p0.y), egui::pos2(mx, p3.y), p3], false);
                pb.buf.push_str("S\n");
                egui::pos2(mx, (p0.y + p3.y) * 0.5)
            }
            _ => {
                let _ = writeln!(
                    pb.buf,
                    "{:.2} {:.2} m {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c S",
                    pb.px(p0.x),
                    pb.py(p0.y),
                    pb.px(p1.x),
                    pb.py(p1.y),
                    pb.px(p2.x),
                    pb.py(p2.y),
                    pb.px(p3.x),
                    pb.py(p3.y),
                );
                egui::epaint::CubicBezierShape::from_points_stroke(
                    rel.points,
                    false,
                    Color32::TRANSPARENT,
                    egui::Stroke::NONE,
                )
                .sample(0.5)
            }
        };
        pb.reset_dash();
        let dir = (p3 - p2).normalized();
        if rel.end_arrow != "none" {
            let back = p3 - dir * 8.0;
            let wing = dir.rot90() * 3.8;
            pb.trace_poly(&[back + wing, p3, back - wing], false);
            pb.buf.push_str("S\n");
        }
        if rel.begin_arrow != "none" {
            let bdir = (p0 - p1).normalized();
            let back = p0 - bdir * 8.0;
            let wing = bdir.rot90() * 3.8;
            pb.trace_poly(&[back + wing, p0, back - wing], false);
            pb.buf.push_str("S\n");
        }
        if !rel.title.is_empty() {
            let (tw, asc, desc) = fonts.measure_line(&rel.title, rel.font, "", "");
            let th = (asc - desc).max(rel.font);
            let pill = Rect::from_center_size(mid, egui::vec2(tw + 6.0, th + 4.0));
            pb.set_fill(scene.paper);
            pb.trace_rounded_rect(pill, 2.0);
            pb.buf.push_str("f\n");
            let tx = pb.px(mid.x - tw * 0.5);
            let ty = pb.py(mid.y + (asc + desc) * 0.5);
            pb.draw_text_line(
                fonts,
                &rel.title,
                tx,
                ty,
                rel.font,
                rel.text,
                false,
                false,
                "",
                "",
            );
        }
    }

    // 6. Topic nodes
    for n in &scene.nodes {
        pb.draw_node_shape(n);

        let mut content = n.rect.shrink2(n.pad);
        if let (Some(member), Some(slot)) = (&n.image_member, n.image_slot) {
            let bg = if n.fill.a() > 128 { n.fill } else { scene.paper };
            pb.embed_image(doc, member, slot, bg);
            // Adjust text content box away from image slot
            if (slot.center().x - n.rect.center().x).abs() > (slot.center().y - n.rect.center().y).abs() {
                if slot.center().x < n.rect.center().x {
                    content.min.x = (slot.right() + 8.0).min(content.max.x);
                } else {
                    content.max.x = (slot.left() - 8.0).max(content.min.x);
                }
            } else if slot.center().y < n.rect.center().y {
                content.min.y = (slot.bottom() + 8.0).min(content.max.y);
            } else {
                content.max.y = (slot.top() - 8.0).max(content.min.y);
            }
        }

        let line_h = n.font * 1.25;
        let line_count = n.wrapped_lines.len().max(1);
        let extra_meta_h = if n.equation.is_some() || !n.labels.is_empty() {
            16.0
        } else {
            0.0
        };
        let total_text_h = line_count as f32 * line_h + extra_meta_h;
        let top_y = content.center().y - total_text_h * 0.5;

        for (idx, line) in n.wrapped_lines.iter().enumerate() {
            let (lw, asc, desc) = fonts.measure_line(line, n.font, &n.font_family, &n.cjk_font);
            let x_left = match n.align {
                egui::Align::Min => content.left(),
                egui::Align::Max => content.right() - lw,
                egui::Align::Center => content.center().x - lw * 0.5,
            };
            let line_center_y = top_y + (idx as f32 + 0.5) * line_h;
            let baseline_egui_y = line_center_y + (asc + desc) * 0.5;
            let tx = pb.px(x_left);
            let ty = pb.py(baseline_egui_y);
            pb.draw_text_line(
                fonts,
                line,
                tx,
                ty,
                n.font,
                n.fg,
                n.bold,
                n.italic,
                &n.font_family,
                &n.cjk_font,
            );
            if n.underline {
                pb.set_stroke(n.fg, (n.font * 0.07).max(0.8));
                let uy = pb.py(baseline_egui_y + n.font * 0.14);
                let _ = writeln!(pb.buf, "{tx:.2} {uy:.2} m {:.2} {uy:.2} l S", tx + lw);
            }
            if n.strike {
                pb.set_stroke(n.fg, (n.font * 0.07).max(0.8));
                let sy = pb.py(line_center_y);
                let _ = writeln!(pb.buf, "{tx:.2} {sy:.2} m {:.2} {sy:.2} l S", tx + lw);
            }
        }

        if extra_meta_h > 0.0 {
            let mut meta_parts = Vec::new();
            if let Some(eq) = &n.equation {
                meta_parts.push(eq.as_str());
            }
            if !n.labels.is_empty() {
                meta_parts.push(n.labels.as_str());
            }
            let meta = meta_parts.join(" · ");
            if !meta.is_empty() {
                let meta_size = 11.0;
                let (mw, asc, desc) = fonts.measure_line(&meta, meta_size, "", "");
                let mx = pb.px(content.center().x - mw * 0.5);
                let my_center = top_y + line_count as f32 * line_h + 8.0;
                let my = pb.py(my_center + (asc + desc) * 0.5);
                pb.draw_text_line(
                    fonts,
                    &meta,
                    mx,
                    my,
                    meta_size,
                    n.fg.gamma_multiply(0.85),
                    false,
                    false,
                    "",
                    "",
                );
            }
        }
    }

    pb
}

pub fn to_vector_pdf_pages(
    _ctx: &egui::Context,
    doc: &Document,
    sheets: &[Value],
    layout: usize,
    palette: usize,
) -> Result<Vec<u8>, String> {
    if sheets.is_empty() {
        return Err("没有可导出的画布".into());
    }
    let offscreen = egui::Context::default();
    offscreen.set_fonts(crate::interface::font_definitions());
    let _ = offscreen.run(Default::default(), |_| {});

    let mut fonts = FontBank::new();
    let mut pages = Vec::with_capacity(sheets.len());
    for sheet in sheets {
        let scene = canvas::export_scene(&offscreen, sheet, layout, palette);
        pages.push(render_scene_page(&scene, doc, &mut fonts));
    }

    let mut pdf = Vec::<u8>::new();
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
    let mut objects: Vec<Vec<u8>> = Vec::new();
    // Reserve ID 1 (Catalog) and ID 2 (Pages)
    objects.push(Vec::new());
    objects.push(Vec::new());

    let mut page_ids = Vec::with_capacity(pages.len());
    for page in pages {
        let pt_w = page.bounds.width().max(72.0);
        let pt_h = page.bounds.height().max(72.0);

        let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
        enc.write_all(page.buf.as_bytes()).map_err(|e| e.to_string())?;
        let compressed = enc.finish().map_err(|e| e.to_string())?;

        let content_id = objects.len() + 1;
        let mut content_obj = format!(
            "<< /Length {} /Filter /FlateDecode >>\nstream\n",
            compressed.len()
        )
        .into_bytes();
        content_obj.extend_from_slice(&compressed);
        content_obj.extend_from_slice(b"\nendstream");
        objects.push(content_obj);

        let mut gs_entries = String::new();
        for (idx, a) in page.alphas.iter().enumerate() {
            let af = f32::from(*a) / 255.0;
            let _ = write!(
                gs_entries,
                "/gs{idx} << /Type /ExtGState /ca {af:.3} /CA {af:.3} >> "
            );
        }

        let mut xobj_entries = String::new();
        for (name, w, h, jpg) in page.images {
            let img_id = objects.len() + 1;
            let mut img_obj = format!(
                "<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
                jpg.len()
            )
            .into_bytes();
            img_obj.extend_from_slice(&jpg);
            img_obj.extend_from_slice(b"\nendstream");
            objects.push(img_obj);
            let _ = write!(xobj_entries, "/{name} {img_id} 0 R ");
        }

        let page_id = objects.len() + 1;
        page_ids.push(page_id);
        let page_dict = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pt_w:.2} {pt_h:.2}] /Resources << /ExtGState << {gs_entries}>> /XObject << {xobj_entries}>> >> /Contents {content_id} 0 R >>"
        )
        .into_bytes();
        objects.push(page_dict);
    }

    objects[0] = b"<< /Type /Catalog /Pages 2 0 R >>".to_vec();
    let kids: String = page_ids
        .iter()
        .map(|id| format!("{id} 0 R"))
        .collect::<Vec<_>>()
        .join(" ");
    objects[1] = format!(
        "<< /Type /Pages /Kids [{kids}] /Count {} >>",
        page_ids.len()
    )
    .into_bytes();

    let mut offsets = Vec::with_capacity(objects.len());
    for (i, body) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        let id = i + 1;
        pdf.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
        pdf.extend_from_slice(body);
        pdf.extend_from_slice(b"\nendobj\n");
    }

    let xref_pos = pdf.len();
    pdf.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes(),
    );
    for off in &offsets {
        pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n",
            offsets.len() + 1
        )
        .as_bytes(),
    );
    Ok(pdf)
}
