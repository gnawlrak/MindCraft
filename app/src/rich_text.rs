use eframe::egui::{self, Color32, FontFamily, RichText, Stroke};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RichSpan {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub highlight: bool,
    pub color: Option<Color32>,
}

impl RichSpan {
    fn plain(text: String) -> Self {
        Self {
            text,
            bold: false,
            italic: false,
            strike: false,
            code: false,
            highlight: false,
            color: None,
        }
    }
}

pub fn parse_inline(input: &str) -> Vec<RichSpan> {
    let mut out = Vec::new();
    let mut plain = String::new();
    let bytes = input.as_bytes();
    let mut i = 0;

    let flush_plain = |plain: &mut String, out: &mut Vec<RichSpan>| {
        if !plain.is_empty() {
            out.push(RichSpan::plain(std::mem::take(plain)));
        }
    };

    while i < bytes.len() {
        let rest = &input[i..];
        // {#RRGGBB|text}
        if rest.starts_with("{#") && rest.len() >= 10 {
            if let Some(bar) = rest[2..].find('|') {
                let hex = &rest[2..2 + bar];
                if (hex.len() == 6 || hex.len() == 8) && hex.chars().all(|c| c.is_ascii_hexdigit()) {
                    if let Some(close) = rest[2 + bar + 1..].find('}') {
                        let inner = &rest[2 + bar + 1..2 + bar + 1 + close];
                        if let Ok(color) = Color32::from_hex(&format!("#{hex}")) {
                            flush_plain(&mut plain, &mut out);
                            let mut span = RichSpan::plain(inner.to_owned());
                            span.color = Some(color);
                            out.push(span);
                            i += 2 + bar + 1 + close + 1;
                            continue;
                        }
                    }
                }
            }
        }
        // ==highlight==
        if let Some(after) = rest.strip_prefix("==") {
            if let Some(end) = after.find("==") {
                if end > 0 {
                    flush_plain(&mut plain, &mut out);
                    let mut span = RichSpan::plain(after[..end].to_owned());
                    span.highlight = true;
                    out.push(span);
                    i += 2 + end + 2;
                    continue;
                }
            }
        }
        // **bold**
        if let Some(after) = rest.strip_prefix("**") {
            if let Some(end) = after.find("**") {
                if end > 0 {
                    flush_plain(&mut plain, &mut out);
                    let mut span = RichSpan::plain(after[..end].to_owned());
                    span.bold = true;
                    out.push(span);
                    i += 2 + end + 2;
                    continue;
                }
            }
        }
        // ~~strike~~
        if let Some(after) = rest.strip_prefix("~~") {
            if let Some(end) = after.find("~~") {
                if end > 0 {
                    flush_plain(&mut plain, &mut out);
                    let mut span = RichSpan::plain(after[..end].to_owned());
                    span.strike = true;
                    out.push(span);
                    i += 2 + end + 2;
                    continue;
                }
            }
        }
        // `code`
        if let Some(after) = rest.strip_prefix('`') {
            if let Some(end) = after.find('`') {
                if end > 0 {
                    flush_plain(&mut plain, &mut out);
                    let mut span = RichSpan::plain(after[..end].to_owned());
                    span.code = true;
                    out.push(span);
                    i += 1 + end + 1;
                    continue;
                }
            }
        }
        // *italic*
        if let Some(after) = rest.strip_prefix('*') {
            if !after.starts_with('*') {
                if let Some(end) = after.find('*') {
                    if end > 0 {
                        flush_plain(&mut plain, &mut out);
                        let mut span = RichSpan::plain(after[..end].to_owned());
                        span.italic = true;
                        out.push(span);
                        i += 1 + end + 1;
                        continue;
                    }
                }
            }
        }

        let ch = rest.chars().next().unwrap();
        plain.push(ch);
        i += ch.len_utf8();
    }

    flush_plain(&mut plain, &mut out);
    if out.is_empty() {
        out.push(RichSpan::plain(String::new()));
    }
    out
}

pub fn strip_inline_markup(input: &str) -> String {
    let spans = parse_inline(input);
    let mut out = String::with_capacity(input.len());
    for s in spans {
        out.push_str(&s.text);
    }
    out
}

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

pub fn append_to_layout_job(
    job: &mut egui::text::LayoutJob,
    text: &str,
    base: &egui::TextFormat,
    cjk_fam: Option<&FontFamily>,
    dark_bg: bool,
) {
    for span in parse_inline(text) {
        let mut fmt = base.clone();
        if span.italic {
            fmt.italics = true;
        }
        if span.strike {
            fmt.strikethrough = Stroke::new(1.0_f32, span.color.unwrap_or(base.color));
        }
        if span.highlight {
            fmt.background = if dark_bg {
                Color32::from_rgb(118, 92, 22)
            } else {
                Color32::from_rgb(255, 240, 150)
            };
            if span.color.is_none() {
                fmt.color = if dark_bg {
                    Color32::from_rgb(250, 248, 240)
                } else {
                    Color32::from_rgb(24, 24, 28)
                };
            }
        }
        if span.code {
            fmt.font_id.family = FontFamily::Monospace;
            if !span.highlight {
                fmt.background = if dark_bg {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 28)
                } else {
                    Color32::from_rgba_unmultiplied(0, 0, 0, 18)
                };
            }
        }
        if span.bold && span.color.is_none() && !span.highlight {
            fmt.underline = Stroke::new(0.8_f32, fmt.color.gamma_multiply(0.45));
        }
        if let Some(c) = span.color {
            fmt.color = c;
        }

        if let Some(cjk) = cjk_fam.filter(|_| !span.code) {
            let mut start = 0;
            let mut prev = false;
            for (idx, ch) in span.text.char_indices() {
                let next = is_cjk(ch);
                if idx > 0 && next != prev {
                    let mut f = fmt.clone();
                    if prev {
                        f.font_id.family = cjk.clone();
                    }
                    job.append(&span.text[start..idx], 0.0, f);
                    start = idx;
                }
                prev = next;
            }
            let mut f = fmt;
            if prev {
                f.font_id.family = cjk.clone();
            }
            job.append(&span.text[start..], 0.0, f);
        } else {
            job.append(&span.text, 0.0, fmt);
        }
    }
}

pub fn render_markdown_notes(ui: &mut egui::Ui, markdown: &str, dark: bool) {
    let ink = if dark {
        Color32::from_rgb(232, 236, 244)
    } else {
        Color32::from_rgb(36, 40, 48)
    };
    let muted = if dark {
        Color32::from_rgb(156, 164, 178)
    } else {
        Color32::from_rgb(106, 114, 128)
    };
    let code_bg = if dark {
        Color32::from_rgb(32, 36, 44)
    } else {
        Color32::from_rgb(245, 246, 249)
    };
    let accent = if dark {
        Color32::from_rgb(235, 94, 102)
    } else {
        Color32::from_rgb(217, 70, 78)
    };

    let mut in_code = false;
    let mut code_buf = String::new();
    let max_w = ui.available_width().max(120.0);

    let paint_rich = |ui: &mut egui::Ui, text: &str, size: f32, col: Color32, width: f32| {
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = width;
        let base = egui::TextFormat {
            font_id: egui::FontId::proportional(size),
            color: col,
            ..Default::default()
        };
        append_to_layout_job(&mut job, text, &base, None, dark);
        ui.label(job);
    };

    for line in markdown.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            if in_code {
                egui::Frame::new()
                    .fill(code_bg)
                    .corner_radius(6.0)
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(code_buf.trim_end_matches('\n'))
                                .monospace()
                                .size(12.0)
                                .color(ink),
                        );
                    });
                ui.add_space(4.0);
                code_buf.clear();
                in_code = false;
            } else {
                in_code = true;
            }
            continue;
        }
        if in_code {
            code_buf.push_str(line);
            code_buf.push('\n');
            continue;
        }
        if trimmed.is_empty() {
            ui.add_space(4.0);
            continue;
        }
        if let Some(h) = trimmed.strip_prefix("### ") {
            paint_rich(ui, h, 13.5, ink, max_w);
        } else if let Some(h) = trimmed.strip_prefix("## ") {
            paint_rich(ui, h, 15.0, ink, max_w);
        } else if let Some(h) = trimmed.strip_prefix("# ") {
            paint_rich(ui, h, 17.0, ink, max_w);
        } else if let Some(q) = trimmed.strip_prefix("> ") {
            ui.horizontal(|ui| {
                let (bar, _) = ui.allocate_exact_size(egui::vec2(3.0, 18.0), egui::Sense::hover());
                ui.painter().rect_filled(bar, 1.5, accent);
                paint_rich(ui, q, 12.5, muted, (max_w - 14.0).max(80.0));
            });
        } else if let Some(item) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
            ui.horizontal(|ui| {
                ui.label(RichText::new("•").size(12.5).color(accent));
                paint_rich(ui, item, 12.5, ink, (max_w - 18.0).max(80.0));
            });
        } else {
            paint_rich(ui, line, 12.5, ink, max_w);
        }
    }
    if in_code && !code_buf.is_empty() {
        egui::Frame::new()
            .fill(code_bg)
            .corner_radius(6.0)
            .inner_margin(8.0)
            .show(ui, |ui| {
                ui.label(RichText::new(code_buf.trim_end()).monospace().size(12.0).color(ink));
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_inline_highlight_bold_code_color_and_strips_cleanly() {
        let input = "普通 ==重点高亮== 与 `rust_fn()` 以及 {#D9464E|红字} **粗体** *斜体* ~~删除~~";
        let spans = parse_inline(input);
        assert!(spans.iter().any(|s| s.highlight && s.text == "重点高亮"));
        assert!(spans.iter().any(|s| s.code && s.text == "rust_fn()"));
        assert!(spans.iter().any(|s| s.color == Some(Color32::from_rgb(0xD9, 0x46, 0x4E)) && s.text == "红字"));
        assert!(spans.iter().any(|s| s.bold && s.text == "粗体"));
        assert!(spans.iter().any(|s| s.italic && s.text == "斜体"));
        assert!(spans.iter().any(|s| s.strike && s.text == "删除"));

        let stripped = strip_inline_markup(input);
        assert_eq!(stripped, "普通 重点高亮 与 rust_fn() 以及 红字 粗体 斜体 删除");
    }

    #[test]
    fn renders_markdown_notes_headings_lists_and_code_blocks() {
        let ctx = egui::Context::default();
        let md = "# 标题\n- 项目 ==高亮==\n> 引用\n```rust\nlet x = 1;\n```\n";
        let out = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                render_markdown_notes(ui, md, false);
            });
        });
        assert!(!out.shapes.is_empty());
    }
}
