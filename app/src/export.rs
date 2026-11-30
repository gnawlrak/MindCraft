use crate::canvas::{self, ExportScene};
use crate::document::Document;
use crate::editor::{descend, text};
use eframe::egui::{self, Color32, Pos2, Rect};
use image::{ImageFormat, Rgba, RgbaImage};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExportOptions {
    pub expand_folded: bool,
    pub scale: f32,
    pub transparent_bg: bool,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            expand_folded: true,
            scale: 2.0,
            transparent_bg: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BatchExportFormat {
    #[default]
    Pdf,
    Png,
    Svg,
    Markdown,
}

impl BatchExportFormat {
    pub const ALL: [Self; 4] = [Self::Pdf, Self::Png, Self::Svg, Self::Markdown];
    pub fn label(self) -> &'static str {
        match self {
            Self::Pdf => "PDF 矢量",
            Self::Png => "PNG 图片",
            Self::Svg => "SVG 矢量",
            Self::Markdown => "Markdown",
        }
    }
}

pub struct BatchExportReport {
    pub succeeded: usize,
    pub failed: Vec<(PathBuf, String)>,
}

fn unfold_topic_recursive(node: &mut Value) {
    if let Some(obj) = node.as_object_mut() {
        if obj.get("branch").and_then(Value::as_str) == Some("folded") {
            obj.remove("branch");
        }
        if let Some(children) = obj.get_mut("children").and_then(Value::as_object_mut) {
            for group in ["attached", "detached", "summary", "callout"] {
                if let Some(arr) = children.get_mut(group).and_then(Value::as_array_mut) {
                    for child in arr {
                        unfold_topic_recursive(child);
                    }
                }
            }
        }
    }
}

pub fn expand_folded_sheet(sheet: &Value) -> Value {
    let mut cloned = sheet.clone();
    if let Some(root) = cloned.get_mut("rootTopic") {
        unfold_topic_recursive(root);
    }
    cloned
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\t' | '\n' | '\r' => out.push(ch),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out
}

fn hex_color(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

fn collect_markdown(
    node: &Value,
    depth: usize,
    doc: &Document,
    asset_dir: Option<&str>,
    seen_assets: &mut BTreeMap<String, String>,
    assets: &mut Vec<(String, Vec<u8>)>,
    out: &mut String,
) {
    let title = node["title"].as_str().filter(|s| !s.is_empty()).unwrap_or("未命名主题");
    let markers: Vec<&str> = node["markers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m["markerId"].as_str())
        .collect();
    let task_prefix = if markers.contains(&"task-done") {
        "[x] "
    } else if markers.iter().any(|m| m.starts_with("task-")) {
        "[ ] "
    } else {
        ""
    };
    let mut line = if depth < 3 && task_prefix.is_empty() {
        format!("{} {}", "#".repeat(depth + 1), title)
    } else {
        let indent = "  ".repeat(depth.saturating_sub(1));
        format!("{indent}- {task_prefix}{title}")
    };
    if let Some(href) = node["href"].as_str().filter(|s| !s.is_empty()) {
        line.push_str(&format!(" ({href})"));
    }
    if let Some(labels) = node["labels"].as_array() {
        let tags: Vec<&str> = labels.iter().filter_map(Value::as_str).collect();
        if !tags.is_empty() {
            line.push_str(&format!(" `{}`", tags.join(", ")));
        }
    }
    out.push_str(&line);
    out.push('\n');
    if let Some(dir) = asset_dir {
        if let Some(src) = node["image"]["src"].as_str() {
            if let Some(member) = Document::image_member(src) {
                let filename = if let Some(existing) = seen_assets.get(member) {
                    Some(existing.clone())
                } else if let Some(bytes) = doc.read_resource_bytes(member) {
                    let is_jpg = bytes.starts_with(&[0xFF, 0xD8])
                        || member.to_ascii_lowercase().ends_with(".jpg")
                        || member.to_ascii_lowercase().ends_with(".jpeg");
                    let ext = if is_jpg { "jpg" } else { "png" };
                    let name = format!("img_{}.{ext}", seen_assets.len() + 1);
                    seen_assets.insert(member.to_owned(), name.clone());
                    assets.push((name.clone(), bytes));
                    Some(name)
                } else {
                    None
                };
                if let Some(fname) = filename {
                    let indent = if depth < 3 && task_prefix.is_empty() {
                        String::new()
                    } else {
                        "  ".repeat(depth)
                    };
                    out.push_str(&format!("{indent}![{title}]({dir}/{fname})\n"));
                }
            }
        }
    }
    if let Some(note) = node.pointer("/notes/plain/content").and_then(Value::as_str).filter(|s| !s.is_empty()) {
        for nl in note.lines() {
            out.push_str(&format!("> {nl}\n"));
        }
    }
    for group in ["attached", "detached", "summary", "callout"] {
        if let Some(arr) = node["children"][group].as_array() {
            for child in arr {
                collect_markdown(child, depth + 1, doc, asset_dir, seen_assets, assets, out);
            }
        }
    }
}

#[allow(dead_code)]
pub fn to_markdown(doc: &Document, sheet_index: Option<usize>) -> String {
    to_markdown_inner(doc, sheet_index, None).0
}

pub fn to_markdown_with_assets(
    doc: &Document,
    sheet_index: Option<usize>,
    asset_dir_name: &str,
) -> (String, Vec<(String, Vec<u8>)>) {
    to_markdown_inner(doc, sheet_index, Some(asset_dir_name))
}

fn to_markdown_inner(
    doc: &Document,
    sheet_index: Option<usize>,
    asset_dir: Option<&str>,
) -> (String, Vec<(String, Vec<u8>)>) {
    let mut out = String::new();
    let mut seen_assets = BTreeMap::new();
    let mut assets = Vec::new();
    let range = match sheet_index {
        Some(i) if i < doc.sheets.len() => i..i + 1,
        _ => 0..doc.sheets.len(),
    };
    for idx in range {
        if doc.sheets.len() > 1 && sheet_index.is_none() {
            let stitle = text(&doc.sheets[idx], "title");
            if !stitle.is_empty() {
                out.push_str(&format!("<!-- Sheet: {stitle} -->\n"));
            }
        }
        collect_markdown(
            &doc.sheets[idx]["rootTopic"],
            0,
            doc,
            asset_dir,
            &mut seen_assets,
            &mut assets,
            &mut out,
        );
        if idx + 1 < doc.sheets.len() && sheet_index.is_none() {
            out.push('\n');
        }
    }
    (out, assets)
}

fn collect_opml(node: &Value, depth: usize, out: &mut String) {
    let indent = "  ".repeat(depth);
    let title = xml_escape(node["title"].as_str().filter(|s| !s.is_empty()).unwrap_or("未命名主题"));
    let note_attr = node
        .pointer("/notes/plain/content")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(|n| format!(" _note=\"{}\"", xml_escape(n)))
        .unwrap_or_default();
    let mut children = Vec::new();
    for group in ["attached", "detached", "summary", "callout"] {
        if let Some(arr) = node["children"][group].as_array() {
            children.extend(arr.iter());
        }
    }
    if children.is_empty() {
        out.push_str(&format!("{indent}<outline text=\"{title}\"{note_attr}/>\n"));
    } else {
        out.push_str(&format!("{indent}<outline text=\"{title}\"{note_attr}>\n"));
        for child in children {
            collect_opml(child, depth + 1, out);
        }
        out.push_str(&format!("{indent}</outline>\n"));
    }
}

pub fn to_opml(doc: &Document) -> String {
    let title = doc
        .sheets
        .first()
        .map(|s| text(&s["rootTopic"], "title"))
        .filter(|s| !s.is_empty())
        .unwrap_or("MindCraft");
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<opml version=\"2.0\">\n  <head>\n    <title>{}</title>\n  </head>\n  <body>\n",
        xml_escape(title)
    );
    for s in &doc.sheets {
        collect_opml(&s["rootTopic"], 2, &mut out);
    }
    out.push_str("  </body>\n</opml>\n");
    out
}

pub fn to_svg(ctx: &egui::Context, sheet: &Value, layout: usize, palette: usize) -> String {
    let scene: ExportScene = canvas::export_scene(ctx, sheet, layout, palette);
    let b = scene.bounds;
    let w = b.width().max(1.);
    let h = b.height().max(1.);
    let tx = -b.left();
    let ty = -b.top();
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w:.1}\" height=\"{h:.1}\" viewBox=\"0 0 {w:.1} {h:.1}\">\n\
         <rect width=\"100%\" height=\"100%\" fill=\"{}\"/>\n\
         <g transform=\"translate({tx:.2},{ty:.2})\">\n",
        hex_color(scene.paper)
    );

    for bd in &scene.boundaries {
        let r = bd.rect;
        svg.push_str(&format!(
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"8\" fill=\"{}\" fill-opacity=\"{:.3}\" stroke=\"{}\" stroke-width=\"{:.2}\"/>\n",
            r.left(), r.top(), r.width(), r.height(),
            hex_color(bd.fill), f32::from(bd.fill.a()) / 255.,
            hex_color(bd.stroke.color), bd.stroke.width
        ));
        if !bd.title.is_empty() {
            svg.push_str(&format!(
                "<text x=\"{:.2}\" y=\"{:.2}\" font-size=\"{:.1}\" font-family=\"sans-serif\" fill=\"{}\">{}</text>\n",
                r.left() + 11., r.top() + 5. + bd.font, bd.font, hex_color(bd.text), xml_escape(&bd.title)
            ));
        }
    }

    for edge in &scene.edges {
        if edge.stroke.is_empty() || edge.pattern == "none" {
            continue;
        }
        let dash = match edge.pattern.as_str() {
            "dash" => " stroke-dasharray=\"6,4\"",
            "longDash" => " stroke-dasharray=\"12,6\"",
            "dot" => " stroke-dasharray=\"2,3\"",
            "dashDot" => " stroke-dasharray=\"10,4,2,4\"",
            _ => "",
        };
        let d = match edge.class.as_str() {
            "straight" => format!("M {:.2} {:.2} L {:.2} {:.2}", edge.from.x, edge.from.y, edge.to.x, edge.to.y),
            "elbow" | "roundedElbow" => {
                let mx = (edge.from.x + edge.to.x) * 0.5;
                format!(
                    "M {:.2} {:.2} L {:.2} {:.2} L {:.2} {:.2} L {:.2} {:.2}",
                    edge.from.x, edge.from.y, mx, edge.from.y, mx, edge.to.y, edge.to.x, edge.to.y
                )
            }
            "bracket" => {
                let side = if edge.to.x >= edge.from.x { 1. } else { -1. };
                let rail = edge.from.x + side * (16_f32).min((edge.to.x - edge.from.x).abs() * 0.5);
                format!(
                    "M {:.2} {:.2} L {:.2} {:.2} L {:.2} {:.2} L {:.2} {:.2}",
                    edge.from.x, edge.from.y, rail, edge.from.y, rail, edge.to.y, edge.to.x, edge.to.y
                )
            }
            _ => format!(
                "M {:.2} {:.2} C {:.2} {:.2}, {:.2} {:.2}, {:.2} {:.2}",
                edge.from.x, edge.from.y, edge.c1.x, edge.c1.y, edge.c2.x, edge.c2.y, edge.to.x, edge.to.y
            ),
        };
        svg.push_str(&format!(
            "<path d=\"{d}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-linecap=\"round\"{dash}/>\n",
            hex_color(edge.stroke.color), edge.stroke.width
        ));
        let side = if edge.to.x >= edge.from.x { 1. } else { -1. };
        let r = (edge.stroke.width * 2.2).clamp(3., 8.);
        let tip = edge.to;
        let col = hex_color(edge.stroke.color);
        match edge.endpoint.as_str() {
            "triangle" => svg.push_str(&format!(
                "<polygon points=\"{:.2},{:.2} {:.2},{:.2} {:.2},{:.2}\" fill=\"{col}\"/>\n",
                tip.x, tip.y, tip.x - side * r * 1.6, tip.y - r * 0.8, tip.x - side * r * 1.6, tip.y + r * 0.8
            )),
            "dot" => svg.push_str(&format!(
                "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{col}\"/>\n",
                tip.x - side * r * 0.6, tip.y, r * 0.65
            )),
            "square" => svg.push_str(&format!(
                "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{col}\"/>\n",
                tip.x - side * r * 0.6 - r * 0.65, tip.y - r * 0.65, r * 1.3, r * 1.3
            )),
            "diamond" => {
                let cx = tip.x - side * r;
                let cy = tip.y;
                svg.push_str(&format!(
                    "<polygon points=\"{:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2}\" fill=\"{col}\"/>\n",
                    cx, cy - r * 0.85, cx + r, cy, cx, cy + r * 0.85, cx - r, cy
                ));
            }
            "bar" => svg.push_str(&format!(
                "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{col}\" stroke-width=\"{:.2}\"/>\n",
                tip.x, tip.y - r * 0.9, tip.x, tip.y + r * 0.9, edge.stroke.width.max(1.2)
            )),
            "circle" => svg.push_str(&format!(
                "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"#ffffff\" stroke=\"{col}\" stroke-width=\"{:.2}\"/>\n",
                tip.x - side * r * 0.7, tip.y, r * 0.65, edge.stroke.width.max(1.1)
            )),
            _ => {}
        }
    }

    for (pts, tip, stroke) in &scene.summaries {
        let mut d = format!("M {:.2} {:.2}", pts[0].x, pts[0].y);
        for p in &pts[1..] {
            d.push_str(&format!(" L {:.2} {:.2}", p.x, p.y));
        }
        d.push_str(&format!(" M {:.2} {:.2} L {:.2} {:.2}", pts[3].x, pts[3].y, tip.x, tip.y));
        svg.push_str(&format!(
            "<path d=\"{d}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\"/>\n",
            hex_color(stroke.color), stroke.width
        ));
    }

    for rel in &scene.relations {
        let [p0, p1, p2, p3] = rel.points;
        let dash = match rel.line_pattern.as_str() {
            "dash" => " stroke-dasharray=\"6,4\"",
            "longDash" => " stroke-dasharray=\"12,6\"",
            "dot" => " stroke-dasharray=\"2,3\"",
            "dashDot" => " stroke-dasharray=\"10,4,2,4\"",
            _ => "",
        };
        let (d, mid) = match rel.line_class.as_str() {
            "straight" => (
                format!("M {:.2} {:.2} L {:.2} {:.2}", p0.x, p0.y, p3.x, p3.y),
                p0.lerp(p3, 0.5),
            ),
            "elbow" => {
                let mx = (p1.x + p2.x) * 0.5;
                (
                    format!("M {:.2} {:.2} L {:.2} {:.2} L {:.2} {:.2} L {:.2} {:.2}", p0.x, p0.y, mx, p0.y, mx, p3.y, p3.x, p3.y),
                    egui::pos2(mx, (p0.y + p3.y) * 0.5),
                )
            }
            _ => (
                format!("M {:.2} {:.2} C {:.2} {:.2}, {:.2} {:.2}, {:.2} {:.2}", p0.x, p0.y, p1.x, p1.y, p2.x, p2.y, p3.x, p3.y),
                egui::epaint::CubicBezierShape::from_points_stroke(rel.points, false, Color32::TRANSPARENT, egui::Stroke::NONE).sample(0.5),
            ),
        };
        svg.push_str(&format!(
            "<path d=\"{d}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\"{dash}/>\n",
            hex_color(rel.stroke.color), rel.stroke.width
        ));
        if !rel.title.is_empty() {
            svg.push_str(&format!(
                "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-size=\"{:.1}\" font-family=\"sans-serif\" fill=\"{}\">{}</text>\n",
                mid.x, mid.y, rel.font, hex_color(rel.text), xml_escape(&rel.title)
            ));
        }
    }

    for n in &scene.nodes {
        let r = n.rect;
        let fill_op = f32::from(n.fill.a()) / 255.;
        let stroke_attr = if n.border.width > 0. && n.border.color.a() > 0 {
            format!(" stroke=\"{}\" stroke-width=\"{:.2}\"", hex_color(n.border.color), n.border.width)
        } else {
            String::new()
        };
        match n.shape.as_str() {
            "ellipse" => svg.push_str(&format!(
                "<ellipse cx=\"{:.2}\" cy=\"{:.2}\" rx=\"{:.2}\" ry=\"{:.2}\" fill=\"{}\" fill-opacity=\"{fill_op:.3}\"{stroke_attr}/>\n",
                r.center().x, r.center().y, r.width() * 0.5, r.height() * 0.5, hex_color(n.fill)
            )),
            "diamond" => svg.push_str(&format!(
                "<polygon points=\"{:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2}\" fill=\"{}\" fill-opacity=\"{fill_op:.3}\"{stroke_attr}/>\n",
                r.center().x, r.top(), r.right(), r.center().y, r.center().x, r.bottom(), r.left(), r.center().y, hex_color(n.fill)
            )),
            "underline" => svg.push_str(&format!(
                "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"{:.2}\"/>\n",
                r.left(), r.bottom(), r.right(), r.bottom(), hex_color(n.border.color), n.border.width.max(1.5)
            )),
            _ => {
                let rx = match n.shape.as_str() {
                    "rect" => 0.,
                    "ellipserect" | "ellipticrectangle" => r.height() * 0.5,
                    _ => 7.,
                };
                svg.push_str(&format!(
                    "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{rx:.2}\" fill=\"{}\" fill-opacity=\"{fill_op:.3}\"{stroke_attr}/>\n",
                    r.left(), r.top(), r.width(), r.height(), hex_color(n.fill)
                ));
            }
        }
        let lines: Vec<&str> = n.title.lines().collect();
        let line_h = n.font * 1.2;
        let start_y = r.center().y - ((lines.len().saturating_sub(1) as f32) * line_h * 0.5) + n.font * 0.35;
        for (li, line) in lines.iter().enumerate() {
            svg.push_str(&format!(
                "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-size=\"{:.1}\" font-family=\"sans-serif\" fill=\"{}\">{}</text>\n",
                r.center().x, start_y + li as f32 * line_h, n.font, hex_color(n.fg), xml_escape(line)
            ));
        }
    }

    svg.push_str("</g>\n</svg>\n");
    svg
}

fn render_rgba_bounded(sheet: &Value, doc: &Document, layout: usize, palette: usize, max_dim: f32, scale: f32, transparent_bg: bool) -> Result<RgbaImage, String> {
    let offscreen = egui::Context::default();
    offscreen.set_fonts(crate::interface::font_definitions());
    let _ = offscreen.run(Default::default(), |_| {});
    let (shapes, w, h, paper) = canvas::export_shapes_ex(&offscreen, sheet, doc, layout, palette, max_dim, scale, transparent_bg);
    let primitives = offscreen.tessellate(shapes, 1.0);
    let (atlas_w, atlas_h, atlas_pixels) = offscreen.fonts(|f| {
        let img = f.image();
        let px: Vec<Color32> = img.srgba_pixels(None).collect();
        (img.width(), img.height(), px)
    });

    let bg = if transparent_bg { Rgba([0, 0, 0, 0]) } else { Rgba([paper.r(), paper.g(), paper.b(), 255]) };
    let mut img = RgbaImage::from_pixel(w, h, bg);

    let sample_atlas = |u: f32, v: f32| -> [u8; 4] {
        if atlas_w == 0 || atlas_h == 0 || atlas_pixels.is_empty() {
            return [255, 255, 255, 255];
        }
        let x = ((u.clamp(0., 0.9999)) * atlas_w as f32) as usize;
        let y = ((v.clamp(0., 0.9999)) * atlas_h as f32) as usize;
        let c = atlas_pixels[y.min(atlas_h - 1) * atlas_w + x.min(atlas_w - 1)];
        [c.r(), c.g(), c.b(), c.a()]
    };

    let blend = |dst: &mut Rgba<u8>, src: [u8; 4]| {
        let sa = src[3];
        if sa == 0 {
            return;
        }
        if sa == 255 || dst[3] == 0 {
            *dst = Rgba(src);
            return;
        }
        if dst[3] == 255 {
            let sa_u = sa as u32;
            let inv = 255 - sa_u;
            dst[0] = ((src[0] as u32 * sa_u + dst[0] as u32 * inv + 127) / 255) as u8;
            dst[1] = ((src[1] as u32 * sa_u + dst[1] as u32 * inv + 127) / 255) as u8;
            dst[2] = ((src[2] as u32 * sa_u + dst[2] as u32 * inv + 127) / 255) as u8;
            return;
        }
        let sa_f = sa as f32 / 255.0;
        let da_f = dst[3] as f32 / 255.0;
        let out_a = sa_f + da_f * (1.0 - sa_f);
        if out_a <= 0.0 {
            return;
        }
        dst[0] = ((src[0] as f32 * sa_f + dst[0] as f32 * da_f * (1.0 - sa_f)) / out_a).round().clamp(0.0, 255.0) as u8;
        dst[1] = ((src[1] as f32 * sa_f + dst[1] as f32 * da_f * (1.0 - sa_f)) / out_a).round().clamp(0.0, 255.0) as u8;
        dst[2] = ((src[2] as f32 * sa_f + dst[2] as f32 * da_f * (1.0 - sa_f)) / out_a).round().clamp(0.0, 255.0) as u8;
        dst[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
    };

    for cp in primitives {
        let clip = Rect::from_min_max(
            Pos2::new(cp.clip_rect.min.x.max(0.), cp.clip_rect.min.y.max(0.)),
            Pos2::new(cp.clip_rect.max.x.min(w as f32), cp.clip_rect.max.y.min(h as f32)),
        );
        if !clip.is_positive() {
            continue;
        }
        let egui::epaint::Primitive::Mesh(mesh) = cp.primitive else {
            continue;
        };
        let use_atlas = mesh.texture_id == egui::TextureId::Managed(0);
        for tri in mesh.indices.chunks_exact(3) {
            let v0 = mesh.vertices[tri[0] as usize];
            let v1 = mesh.vertices[tri[1] as usize];
            let v2 = mesh.vertices[tri[2] as usize];
            let area = (v1.pos.x - v0.pos.x) * (v2.pos.y - v0.pos.y) - (v1.pos.y - v0.pos.y) * (v2.pos.x - v0.pos.x);
            if area.abs() < 1e-5 {
                continue;
            }
            let min_x = v0.pos.x.min(v1.pos.x).min(v2.pos.x).max(clip.min.x).floor() as i32;
            let max_x = v0.pos.x.max(v1.pos.x).max(v2.pos.x).min(clip.max.x).ceil() as i32;
            let min_y = v0.pos.y.min(v1.pos.y).min(v2.pos.y).max(clip.min.y).floor() as i32;
            let max_y = v0.pos.y.max(v1.pos.y).max(v2.pos.y).min(clip.max.y).ceil() as i32;
            let inv_area = 1.0 / area;

            for py in min_y.max(0)..max_y.min(h as i32) {
                let fy = py as f32 + 0.5;
                for px in min_x.max(0)..max_x.min(w as i32) {
                    let fx = px as f32 + 0.5;
                    let w0 = ((v1.pos.x - fx) * (v2.pos.y - fy) - (v1.pos.y - fy) * (v2.pos.x - fx)) * inv_area;
                    let w1 = ((v2.pos.x - fx) * (v0.pos.y - fy) - (v2.pos.y - fy) * (v0.pos.x - fx)) * inv_area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                        continue;
                    }
                    let c0 = v0.color.to_array();
                    let c1 = v1.color.to_array();
                    let c2 = v2.color.to_array();
                    let mut src = [
                        (c0[0] as f32 * w0 + c1[0] as f32 * w1 + c2[0] as f32 * w2).clamp(0., 255.) as u8,
                        (c0[1] as f32 * w0 + c1[1] as f32 * w1 + c2[1] as f32 * w2).clamp(0., 255.) as u8,
                        (c0[2] as f32 * w0 + c1[2] as f32 * w1 + c2[2] as f32 * w2).clamp(0., 255.) as u8,
                        (c0[3] as f32 * w0 + c1[3] as f32 * w1 + c2[3] as f32 * w2).clamp(0., 255.) as u8,
                    ];
                    if use_atlas {
                        let u = v0.uv.x * w0 + v1.uv.x * w1 + v2.uv.x * w2;
                        let v = v0.uv.y * w0 + v1.uv.y * w1 + v2.uv.y * w2;
                        let tex = sample_atlas(u, v);
                        src[0] = ((src[0] as u16 * tex[0] as u16) / 255) as u8;
                        src[1] = ((src[1] as u16 * tex[1] as u16) / 255) as u8;
                        src[2] = ((src[2] as u16 * tex[2] as u16) / 255) as u8;
                        src[3] = ((src[3] as u16 * tex[3] as u16) / 255) as u8;
                    }
                    let dst = img.get_pixel_mut(px as u32, py as u32);
                    blend(dst, src);
                }
            }
        }
    }
    Ok(img)
}

pub fn to_png_with_bg(_ctx: &egui::Context, sheet: &Value, doc: &Document, layout: usize, palette: usize, scale: f32, transparent_bg: bool) -> Result<Vec<u8>, String> {
    let img = render_rgba_bounded(sheet, doc, layout, palette, 4096., scale, transparent_bg)?;
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

#[allow(dead_code)]
pub fn to_png(ctx: &egui::Context, sheet: &Value, doc: &Document, layout: usize, palette: usize, scale: f32) -> Result<Vec<u8>, String> {
    to_png_with_bg(ctx, sheet, doc, layout, palette, scale, false)
}

pub fn to_thumbnail_png(sheet: &Value, doc: &Document, layout: usize, palette: usize) -> Option<Vec<u8>> {
    let img = render_rgba_bounded(sheet, doc, layout, palette, 480., 1.0, false).ok()?;
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

pub fn to_svg_ex(ctx: &egui::Context, sheet: &Value, layout: usize, palette: usize, expand_folded: bool) -> String {
    if expand_folded {
        let unfolded = expand_folded_sheet(sheet);
        to_svg(ctx, &unfolded, layout, palette)
    } else {
        to_svg(ctx, sheet, layout, palette)
    }
}

pub fn to_png_ex(ctx: &egui::Context, sheet: &Value, doc: &Document, layout: usize, palette: usize, scale: f32, transparent_bg: bool, expand_folded: bool) -> Result<Vec<u8>, String> {
    if expand_folded {
        let unfolded = expand_folded_sheet(sheet);
        to_png_with_bg(ctx, &unfolded, doc, layout, palette, scale, transparent_bg)
    } else {
        to_png_with_bg(ctx, sheet, doc, layout, palette, scale, transparent_bg)
    }
}

pub fn to_pdf(ctx: &egui::Context, sheet: &Value, doc: &Document, layout: usize, palette: usize) -> Result<Vec<u8>, String> {
    crate::pdf_export::to_vector_pdf_pages(ctx, doc, std::slice::from_ref(sheet), layout, palette)
}

pub fn to_pdf_ex(ctx: &egui::Context, sheet: &Value, doc: &Document, layout: usize, palette: usize, expand_folded: bool) -> Result<Vec<u8>, String> {
    if expand_folded {
        let unfolded = expand_folded_sheet(sheet);
        crate::pdf_export::to_vector_pdf_pages(ctx, doc, std::slice::from_ref(&unfolded), layout, palette)
    } else {
        to_pdf(ctx, sheet, doc, layout, palette)
    }
}

pub fn to_pdf_all_sheets(ctx: &egui::Context, doc: &Document, layout: usize, palette: usize, expand_folded: bool) -> Result<Vec<u8>, String> {
    if expand_folded {
        let unfolded: Vec<Value> = doc.sheets.iter().map(expand_folded_sheet).collect();
        crate::pdf_export::to_vector_pdf_pages(ctx, doc, &unfolded, layout, palette)
    } else {
        crate::pdf_export::to_vector_pdf_pages(ctx, doc, &doc.sheets, layout, palette)
    }
}

fn open_for_batch(path: &Path) -> Result<Document, String> {
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("MindCraft");
    match ext.as_str() {
        "xmind" | "mindcraft" | "" => Document::open(path),
        "md" | "markdown" => {
            let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
            Ok(crate::import::import_markdown(&text, stem))
        }
        "opml" => {
            let xml = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
            crate::import::import_opml(&xml, stem)
        }
        "mm" => {
            let xml = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
            crate::import::import_freemind(&xml, stem)
        }
        other => Err(format!("不支持的格式 .{other}")),
    }
}

pub fn batch_export_files(
    ctx: &egui::Context,
    paths: &[PathBuf],
    dest_dir: &Path,
    format: BatchExportFormat,
    opts: &ExportOptions,
) -> BatchExportReport {
    let mut succeeded = 0;
    let mut failed = Vec::new();
    let mut used_stems = BTreeSet::new();

    for path in paths {
        let base_raw = path
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("MindCraft");
        let mut stem = base_raw.to_owned();
        let mut suffix = 2usize;
        while !used_stems.insert(stem.clone()) {
            stem = format!("{base_raw}_{suffix}");
            suffix += 1;
        }

        let doc = match open_for_batch(path) {
            Ok(d) if !d.sheets.is_empty() => d,
            Ok(_) => {
                failed.push((path.clone(), "文件没有画布".into()));
                continue;
            }
            Err(e) => {
                failed.push((path.clone(), e));
                continue;
            }
        };

        let res: Result<(), String> = match format {
            BatchExportFormat::Pdf => to_pdf_all_sheets(ctx, &doc, 0, 0, opts.expand_folded)
                .and_then(|bytes| std::fs::write(dest_dir.join(format!("{stem}.pdf")), bytes).map_err(|e| e.to_string())),
            BatchExportFormat::Png => {
                let multi = doc.sheets.len() > 1;
                let mut err = Ok(());
                for (i, sheet) in doc.sheets.iter().enumerate() {
                    let name = if multi { format!("{stem}_{}.png", i + 1) } else { format!("{stem}.png") };
                    if let Err(e) = to_png_ex(ctx, sheet, &doc, 0, 0, opts.scale, opts.transparent_bg, opts.expand_folded)
                        .and_then(|bytes| std::fs::write(dest_dir.join(name), bytes).map_err(|e| e.to_string()))
                    {
                        err = Err(e);
                        break;
                    }
                }
                err
            }
            BatchExportFormat::Svg => {
                let multi = doc.sheets.len() > 1;
                let mut err = Ok(());
                for (i, sheet) in doc.sheets.iter().enumerate() {
                    let name = if multi { format!("{stem}_{}.svg", i + 1) } else { format!("{stem}.svg") };
                    let svg = to_svg_ex(ctx, sheet, 0, 0, opts.expand_folded);
                    if let Err(e) = std::fs::write(dest_dir.join(name), svg.into_bytes()) {
                        err = Err(e.to_string());
                        break;
                    }
                }
                err
            }
            BatchExportFormat::Markdown => {
                let asset_dir_name = format!("{stem}_assets");
                let (md, assets) = to_markdown_with_assets(&doc, None, &asset_dir_name);
                let mut res = std::fs::write(dest_dir.join(format!("{stem}.md")), md.into_bytes()).map_err(|e| e.to_string());
                if res.is_ok() && !assets.is_empty() {
                    let asset_dir = dest_dir.join(&asset_dir_name);
                    res = std::fs::create_dir_all(&asset_dir).map_err(|e| e.to_string());
                    if res.is_ok() {
                        for (fname, bytes) in assets {
                            if let Err(e) = std::fs::write(asset_dir.join(fname), bytes) {
                                res = Err(e.to_string());
                                break;
                            }
                        }
                    }
                }
                res
            }
        };

        match res {
            Ok(()) => succeeded += 1,
            Err(e) => failed.push((path.clone(), e)),
        }
    }

    BatchExportReport { succeeded, failed }
}

pub fn to_docx(doc: &Document) -> Result<Vec<u8>, String> {
    let mut body = String::new();
    for sheet in &doc.sheets {
        let mut rows = Vec::new();
        descend(&sheet["rootTopic"], 0, &mut rows);
        for (depth, _id, title) in rows {
            let style = match depth {
                0 => "Heading1",
                1 => "Heading2",
                2 => "Heading3",
                _ => "Normal",
            };
            let prefix = if depth >= 3 { "• ".repeat(1) } else { String::new() };
            let indent = if depth >= 3 { (depth - 2) * 360 } else { 0 };
            let ind_xml = if indent > 0 { format!("<w:ind w:left=\"{indent}\"/>") } else { String::new() };
            body.push_str(&format!(
                "<w:p><w:pPr><w:pStyle w:val=\"{style}\"/>{ind_xml}</w:pPr><w:r><w:t xml:space=\"preserve\">{}{}</w:t></w:r></w:p>",
                prefix, xml_escape(&title)
            ));
        }
    }

    let doc_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
        <w:body>{body}<w:sectPr/></w:body></w:document>"
    );
    let styles_xml = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
        <w:style w:type=\"paragraph\" w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/><w:rPr><w:b/><w:sz w:val=\"36\"/></w:rPr></w:style>\
        <w:style w:type=\"paragraph\" w:styleId=\"Heading2\"><w:name w:val=\"heading 2\"/><w:rPr><w:b/><w:sz w:val=\"28\"/></w:rPr></w:style>\
        <w:style w:type=\"paragraph\" w:styleId=\"Heading3\"><w:name w:val=\"heading 3\"/><w:rPr><w:b/><w:sz w:val=\"24\"/></w:rPr></w:style>\
        </w:styles>";
    let content_types = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
        <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
        <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
        <Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
        <Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>\
        </Types>";
    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>\
        </Relationships>";
    let word_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\
        </Relationships>";

    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let opt = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, data) in [
        ("[Content_Types].xml", content_types),
        ("_rels/.rels", rels),
        ("word/_rels/document.xml.rels", word_rels),
        ("word/styles.xml", styles_xml),
        ("word/document.xml", &doc_xml),
    ] {
        zip.start_file(name, opt).map_err(|e| e.to_string())?;
        zip.write_all(data.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(zip.finish().map_err(|e| e.to_string())?.into_inner())
}

fn col_name(mut idx: usize) -> String {
    let mut name = String::new();
    loop {
        name.insert(0, (b'A' + (idx % 26) as u8) as char);
        if idx < 26 { break; }
        idx = idx / 26 - 1;
    }
    name
}

pub fn to_xlsx(doc: &Document) -> Result<Vec<u8>, String> {
    let mut rows_xml = String::new();
    let mut row_num = 1usize;
    let collect_rows = |node: &Value, depth: usize, out: &mut Vec<(usize, String, String, String)>| {
        fn walk(n: &Value, d: usize, out: &mut Vec<(usize, String, String, String)>) {
            let title = n["title"].as_str().filter(|s| !s.is_empty()).unwrap_or("未命名主题").to_owned();
            let note = n.pointer("/notes/plain/content").and_then(Value::as_str).unwrap_or("").to_owned();
            let labels = n["labels"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")).unwrap_or_default();
            out.push((d, title, labels, note));
            for g in ["attached", "detached", "summary", "callout"] {
                if let Some(arr) = n["children"][g].as_array() {
                    for c in arr { walk(c, d + 1, out); }
                }
            }
        }
        walk(node, depth, out);
    };

    let mut flat = Vec::new();
    for s in &doc.sheets {
        collect_rows(&s["rootTopic"], 0, &mut flat);
    }
    let max_depth = flat.iter().map(|r| r.0).max().unwrap_or(0).min(12);
    for (depth, title, labels, note) in flat {
        let col = depth.min(max_depth);
        let mut cells = format!(
            "<c r=\"{}{row_num}\" t=\"inlineStr\"><is><t>{}</t></is></c>",
            col_name(col), xml_escape(&title)
        );
        if !labels.is_empty() {
            cells.push_str(&format!(
                "<c r=\"{}{row_num}\" t=\"inlineStr\"><is><t>{}</t></is></c>",
                col_name(max_depth + 1), xml_escape(&labels)
            ));
        }
        if !note.is_empty() {
            cells.push_str(&format!(
                "<c r=\"{}{row_num}\" t=\"inlineStr\"><is><t>{}</t></is></c>",
                col_name(max_depth + 2), xml_escape(&note)
            ));
        }
        rows_xml.push_str(&format!("<row r=\"{row_num}\">{cells}</row>"));
        row_num += 1;
    }

    let sheet_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\
        <sheetData>{rows_xml}</sheetData></worksheet>"
    );
    let workbook_xml = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">\
        <sheets><sheet name=\"MindCraft\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>";
    let wb_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet1.xml\"/>\
        </Relationships>";
    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/>\
        </Relationships>";
    let content_types = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
        <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
        <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
        <Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>\
        <Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>\
        </Types>";

    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let opt = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, data) in [
        ("[Content_Types].xml", content_types),
        ("_rels/.rels", rels),
        ("xl/_rels/workbook.xml.rels", wb_rels),
        ("xl/workbook.xml", workbook_xml),
        ("xl/worksheets/sheet1.xml", &sheet_xml),
    ] {
        zip.start_file(name, opt).map_err(|e| e.to_string())?;
        zip.write_all(data.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(zip.finish().map_err(|e| e.to_string())?.into_inner())
}

pub fn to_pptx(doc: &Document) -> Result<Vec<u8>, String> {
    let root = &doc.sheets[0]["rootTopic"];
    let title = root["title"].as_str().filter(|s| !s.is_empty()).unwrap_or("MindCraft");
    let mut slides: Vec<(String, Vec<String>)> = vec![(title.to_owned(), vec![])];
    if let Some(arr) = root["children"]["attached"].as_array() {
        for branch in arr {
            let btitle = branch["title"].as_str().filter(|s| !s.is_empty()).unwrap_or("分支").to_owned();
            let mut bullets = Vec::new();
            let mut rows = Vec::new();
            descend(branch, 0, &mut rows);
            for (d, _, t) in rows.into_iter().skip(1) {
                bullets.push(format!("{}{}", "  ".repeat(d.saturating_sub(1)), t));
            }
            slides.push((btitle, bullets));
        }
    }

    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let opt = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let mut ct = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/ppt/presentation.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml\"/>");
    let mut pres_ids = String::new();
    let mut pres_rels = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">");

    for (idx, (stitle, bullets)) in slides.iter().enumerate() {
        let num = idx + 1;
        ct.push_str(&format!("<Override PartName=\"/ppt/slides/slide{num}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slide+xml\"/>"));
        pres_ids.push_str(&format!("<p:sldId id=\"{}\" r:id=\"rId{num}\"/>", 256 + idx));
        pres_rels.push_str(&format!("<Relationship Id=\"rId{num}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide\" Target=\"slides/slide{num}.xml\"/>"));

        let mut paras = format!(
            "<a:p><a:r><a:rPr lang=\"zh-CN\" sz=\"3200\" b=\"1\"/><a:t>{}</a:t></a:r></a:p>",
            xml_escape(stitle)
        );
        for b in bullets {
            paras.push_str(&format!(
                "<a:p><a:r><a:rPr lang=\"zh-CN\" sz=\"2000\"/><a:t>• {}</a:t></a:r></a:p>",
                xml_escape(b)
            ));
        }
        let slide_xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
            <p:sld xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\">\
            <p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>\
            <p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"Text\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr>\
            <p:spPr><a:xfrm><a:off x=\"457200\" y=\"457200\"/><a:ext cx=\"8229600\" cy=\"5943600\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr>\
            <p:txBody><a:bodyPr wrap=\"square\"/><a:lstStyle/>{paras}</p:txBody></p:sp>\
            </p:spTree></p:cSld></p:sld>"
        );
        zip.start_file(format!("ppt/slides/slide{num}.xml"), opt).map_err(|e| e.to_string())?;
        zip.write_all(slide_xml.as_bytes()).map_err(|e| e.to_string())?;
    }
    ct.push_str("</Types>");
    pres_rels.push_str("</Relationships>");
    let pres_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <p:presentation xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\">\
        <p:sldIdLst>{pres_ids}</p:sldIdLst><p:sldSz cx=\"9144000\" cy=\"6858000\"/></p:presentation>"
    );
    let root_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/presentation\" Target=\"ppt/presentation.xml\"/>\
        </Relationships>";

    for (name, data) in [
        ("[Content_Types].xml", ct.as_str()),
        ("_rels/.rels", root_rels),
        ("ppt/_rels/presentation.xml.rels", pres_rels.as_str()),
        ("ppt/presentation.xml", pres_xml.as_str()),
    ] {
        zip.start_file(name, opt).map_err(|e| e.to_string())?;
        zip.write_all(data.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(zip.finish().map_err(|e| e.to_string())?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::ZipArchive;

    #[test]
    fn exports_markdown_opml_svg_png_pdf_and_ooxml() {
        let doc = Document::demo();
        let md = to_markdown(&doc, Some(0));
        assert!(md.contains("# 城市漫步"));
        assert!(md.contains("## 清晨市集"));

        let opml = to_opml(&doc);
        assert!(opml.contains("<opml version=\"2.0\">"));
        assert!(opml.contains("text=\"城市漫步\""));

        let ctx = egui::Context::default();
        crate::interface::style(&ctx);
        let _ = ctx.run(Default::default(), |_| {});

        let svg = to_svg(&ctx, &doc.sheets[0], 0, 0);
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("城市漫步"));
        assert!(svg.contains("<path d="));

        let png = to_png(&ctx, &doc.sheets[0], &doc, 0, 0, 1.5).unwrap();
        let img = image::load_from_memory(&png).unwrap().to_rgba8();
        assert!(img.width() > 100 && img.height() > 100);
        let first = *img.get_pixel(0, 0);
        assert!(img.pixels().any(|p| *p != first));

        let pdf = to_pdf(&ctx, &doc.sheets[0], &doc, 0, 0).unwrap();
        assert!(pdf.starts_with(b"%PDF-1.4"));
        assert!(pdf.ends_with(b"%%EOF\n"));

        for (bytes, member) in [
            (to_docx(&doc).unwrap(), "word/document.xml"),
            (to_xlsx(&doc).unwrap(), "xl/worksheets/sheet1.xml"),
            (to_pptx(&doc).unwrap(), "ppt/slides/slide1.xml"),
        ] {
            let mut z = ZipArchive::new(Cursor::new(bytes)).unwrap();
            assert!(z.by_name(member).is_ok());
        }

        let thumb_png = to_thumbnail_png(&doc.sheets[0], &doc, 0, 0).unwrap();
        let thumb_img = image::load_from_memory(&thumb_png).unwrap().to_rgba8();
        assert!(thumb_img.width() > 40 && thumb_img.width() <= 480, "thumb {}x{}", thumb_img.width(), thumb_img.height());
        assert!(thumb_img.height() > 40 && thumb_img.height() <= 480, "thumb {}x{}", thumb_img.width(), thumb_img.height());

        let trans_png = to_png_with_bg(&ctx, &doc.sheets[0], &doc, 0, 0, 1.0, true).unwrap();
        let trans_img = image::load_from_memory(&trans_png).unwrap().to_rgba8();
        assert_eq!(trans_img.get_pixel(0, 0).0[3], 0);
        assert!(trans_img.pixels().any(|p| p.0[3] > 200));
    }

    #[test]
    fn exported_scenes_never_exceed_the_requested_bound() {
        let doc = Document::demo();
        let ctx = egui::Context::default();
        crate::interface::style(&ctx);
        let _ = ctx.run(Default::default(), |_| {});
        for max_dim in [240_f32, 480., 1024., 4096.] {
            let (_, w, h, _) = canvas::export_shapes_ex(&ctx, &doc.sheets[0], &doc, 0, 0, max_dim, 1.0, false);
            assert!(w > 0 && h > 0, "max_dim {max_dim} gave {w}x{h}");
            assert!(w <= max_dim as u32 && h <= max_dim as u32, "max_dim {max_dim} gave {w}x{h}");
        }
    }

    #[test]
    fn vector_pdf_supports_cjk_and_multiple_pages() {
        let mut doc = Document::demo();
        let mut second = doc.sheets[0].clone();
        second["id"] = serde_json::json!("sheet-2");
        second["rootTopic"]["title"] = serde_json::json!("第二页中文节点");
        doc.sheets.push(second);

        let ctx = egui::Context::default();
        crate::interface::style(&ctx);
        let _ = ctx.run(Default::default(), |_| {});

        let pdf = to_pdf_all_sheets(&ctx, &doc, 0, 0, true).unwrap();
        assert!(pdf.starts_with(b"%PDF-1.4"));
        assert!(pdf.ends_with(b"%%EOF\n"));
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/Count 2"), "multi-page PDF must declare /Count 2");
        assert!(text.contains("/FlateDecode"), "vector streams must be compressed");
        assert!(!text.contains("/Im0"), "pure text map should not fall back to full-page JPEG");
    }

    #[test]
    fn expand_folded_sheet_reveals_collapsed_branches_in_exports() {
        let sheet = serde_json::json!({
            "id": "s1",
            "rootTopic": {
                "id": "r",
                "title": "Root",
                "children": {
                    "attached": [{
                        "id": "a",
                        "title": "FoldedParent",
                        "branch": "folded",
                        "children": {
                            "attached": [{"id": "h", "title": "HiddenChildTitle"}]
                        }
                    }]
                }
            }
        });
        let ctx = egui::Context::default();
        crate::interface::style(&ctx);
        let _ = ctx.run(Default::default(), |_| {});

        let folded_svg = to_svg_ex(&ctx, &sheet, 0, 0, false);
        assert!(!folded_svg.contains("HiddenChildTitle"));

        let expanded_svg = to_svg_ex(&ctx, &sheet, 0, 0, true);
        assert!(expanded_svg.contains("HiddenChildTitle"));
    }

    #[test]
    fn markdown_with_assets_extracts_embedded_images() {
        let mut doc = Document::demo();
        let pixels = image::RgbaImage::from_pixel(4, 4, image::Rgba([217, 70, 78, 255]));
        let src = doc.embed_art(pixels).unwrap();
        doc.sheets[0]["rootTopic"]["image"] = serde_json::json!({ "src": src });

        let (md, assets) = to_markdown_with_assets(&doc, Some(0), "demo_assets");
        assert_eq!(assets.len(), 1);
        assert!(assets[0].0.ends_with(".png"));
        assert!(md.contains("![城市漫步](demo_assets/img_1.png)"));
    }

    #[test]
    fn batch_export_files_writes_unique_outputs_for_all_formats() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("mindcraft-batch-test-{}-{nonce}", std::process::id()));
        let src_a = dir.join("a");
        let src_b = dir.join("b");
        let out_dir = dir.join("out");
        std::fs::create_dir_all(&src_a).unwrap();
        std::fs::create_dir_all(&src_b).unwrap();
        std::fs::create_dir_all(&out_dir).unwrap();

        let mut doc = Document::demo();
        let pixels = image::RgbaImage::from_pixel(3, 3, image::Rgba([10, 20, 30, 255]));
        let img_src = doc.embed_art(pixels).unwrap();
        doc.sheets[0]["rootTopic"]["image"] = serde_json::json!({ "src": img_src });
        let file1 = src_a.join("map.xmind");
        let file2 = src_b.join("map.xmind");
        doc.save(&file1).unwrap();
        doc.save(&file2).unwrap();

        let ctx = egui::Context::default();
        crate::interface::style(&ctx);
        let _ = ctx.run(Default::default(), |_| {});
        let opts = ExportOptions::default();

        let pdf_report = batch_export_files(&ctx, &[file1.clone(), file2.clone()], &out_dir, BatchExportFormat::Pdf, &opts);
        assert_eq!(pdf_report.succeeded, 2);
        assert!(pdf_report.failed.is_empty());
        assert!(out_dir.join("map.pdf").exists());
        assert!(out_dir.join("map_2.pdf").exists());

        let md_report = batch_export_files(&ctx, &[file1], &out_dir, BatchExportFormat::Markdown, &opts);
        assert_eq!(md_report.succeeded, 1);
        assert!(out_dir.join("map.md").exists());
        assert!(out_dir.join("map_assets/img_1.png").exists());
    }
}
