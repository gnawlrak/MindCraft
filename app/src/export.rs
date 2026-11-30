use crate::canvas::{self, ExportScene};
use crate::document::Document;
use crate::editor::{descend, text};
use eframe::egui::{self, Color32, Pos2, Rect};
use image::{ImageFormat, Rgba, RgbaImage};
use serde_json::Value;
use std::io::{Cursor, Write};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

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

fn collect_markdown(node: &Value, depth: usize, out: &mut String) {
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
    if let Some(note) = node.pointer("/notes/plain/content").and_then(Value::as_str).filter(|s| !s.is_empty()) {
        for nl in note.lines() {
            out.push_str(&format!("> {nl}\n"));
        }
    }
    for group in ["attached", "detached", "summary", "callout"] {
        if let Some(arr) = node["children"][group].as_array() {
            for child in arr {
                collect_markdown(child, depth + 1, out);
            }
        }
    }
}

pub fn to_markdown(doc: &Document, sheet_index: Option<usize>) -> String {
    let mut out = String::new();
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
        collect_markdown(&doc.sheets[idx]["rootTopic"], 0, &mut out);
        if idx + 1 < doc.sheets.len() && sheet_index.is_none() {
            out.push('\n');
        }
    }
    out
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
        let dash = if rel.dashed { " stroke-dasharray=\"5,4\"" } else { "" };
        svg.push_str(&format!(
            "<path d=\"M {:.2} {:.2} C {:.2} {:.2}, {:.2} {:.2}, {:.2} {:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\"{dash}/>\n",
            p0.x, p0.y, p1.x, p1.y, p2.x, p2.y, p3.x, p3.y,
            hex_color(rel.stroke.color), rel.stroke.width
        ));
        if !rel.title.is_empty() {
            let mid = egui::epaint::CubicBezierShape::from_points_stroke(rel.points, false, Color32::TRANSPARENT, egui::Stroke::NONE).sample(0.5);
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

pub fn to_pdf(_ctx: &egui::Context, sheet: &Value, doc: &Document, layout: usize, palette: usize) -> Result<Vec<u8>, String> {
    let rgba = render_rgba_bounded(sheet, doc, layout, palette, 4096., 2.0, false)?;
    let px_w = rgba.width();
    let px_h = rgba.height();
    let pt_w = (px_w as f32 * 0.5).max(72.);
    let pt_h = (px_h as f32 * 0.5).max(72.);
    let rgb = image::DynamicImage::ImageRgba8(rgba).to_rgb8();
    let mut jpg = Cursor::new(Vec::new());
    rgb.write_to(&mut jpg, ImageFormat::Jpeg).map_err(|e| e.to_string())?;
    let jpg_bytes = jpg.into_inner();

    let mut pdf = Vec::<u8>::new();
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
    let mut offsets = Vec::new();
    let push_obj = |pdf: &mut Vec<u8>, offsets: &mut Vec<usize>, body: &[u8]| {
        offsets.push(pdf.len());
        let id = offsets.len();
        pdf.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
        pdf.extend_from_slice(body);
        pdf.extend_from_slice(b"\nendobj\n");
    };

    push_obj(&mut pdf, &mut offsets, b"<< /Type /Catalog /Pages 2 0 R >>");
    push_obj(&mut pdf, &mut offsets, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    push_obj(&mut pdf, &mut offsets, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pt_w:.2} {pt_h:.2}] /Resources << /XObject << /Im0 4 0 R >> >> /Contents 5 0 R >>").as_bytes());

    offsets.push(pdf.len());
    pdf.extend_from_slice(format!("4 0 obj\n<< /Type /XObject /Subtype /Image /Width {px_w} /Height {px_h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n", jpg_bytes.len()).as_bytes());
    pdf.extend_from_slice(&jpg_bytes);
    pdf.extend_from_slice(b"\nendstream\nendobj\n");

    let content = format!("q {pt_w:.2} 0 0 {pt_h:.2} 0 0 cm /Im0 Do Q\n");
    push_obj(&mut pdf, &mut offsets, format!("<< /Length {} >>\nstream\n{content}endstream", content.len()).as_bytes());

    let xref_pos = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes());
    for off in &offsets {
        pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n", offsets.len() + 1).as_bytes());
    Ok(pdf)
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
        assert!(thumb_img.width() > 40 && thumb_img.width() <= 480);
        assert!(thumb_img.height() > 40 && thumb_img.height() <= 480);

        let trans_png = to_png_with_bg(&ctx, &doc.sheets[0], &doc, 0, 0, 1.0, true).unwrap();
        let trans_img = image::load_from_memory(&trans_png).unwrap().to_rgba8();
        assert_eq!(trans_img.get_pixel(0, 0).0[3], 0);
        assert!(trans_img.pixels().any(|p| p.0[3] > 200));
    }
}
