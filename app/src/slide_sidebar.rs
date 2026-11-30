//! Presentation extension settings (`org.xmind.ui.ice-cream-pancake`) and
//! local slide preview.
use super::*;
use egui::{pos2, vec2, Color32 as Color, FontId, Painter, Rect, Stroke, Ui};

const PROVIDER: &str = "org.xmind.ui.ice-cream-pancake";
const THEME: &str = "slide-appearance";
const ASPECT: &str = "slide-aspect-ratio";
const TOPIC: &str = "topic-slide-visibility";
const SUMMARY: &str = "summary-slide-visibility";
const LIST: &str = "list-slide-visibility";
const IMAGE: &str = "topic-slide-image-placement";
const DELIVERY: &str = "list-slide-delivery";
const LAYOUT: &str = "list-slide-layout";
type Choices = &'static [(&'static str, &'static str)];
const THEMES: Choices = &[
    ("light", "浅色"),
    ("default", "深色"),
    ("innocence", "纯真"),
    ("shape-for-you", "几何"),
    ("midnight-rose", "午夜玫瑰"),
    ("hubble-bubble", "泡泡"),
    ("hand-drawn", "速写本"),
];
const ASPECTS: Choices = &[
    ("Auto", "自动"),
    ("16:9", "16:9"),
    ("4:3", "4:3"),
    ("9:16", "9:16"),
    ("3:4", "3:4"),
];
const VISIBILITY: Choices = &[("auto", "自动"), ("show", "显示"), ("skip", "隐藏")];
const PLACEMENTS: Choices = &[
    ("auto", "自动"),
    ("left", "左侧"),
    ("right", "右侧"),
    ("aboveTitle", "上方"),
    ("belowTitle", "下方"),
    ("full", "背景"),
];
const DELIVERIES: Choices = &[
    ("one-by-one-drill-in", "逐一出现并钻入"),
    ("one-by-one", "逐一出现"),
    ("all-at-once", "同时出现"),
];
const LAYOUTS: Choices = &[
    ("brace-list", "括号"),
    ("bullet-list", "项目符号"),
    ("lyric-list", "逐行"),
    ("fishbone", "鱼骨"),
    ("timeline", "时间轴"),
];

pub(crate) fn slide_theme(n: &Value) -> &str {
    option(n, THEME, "default")
}
pub(crate) fn slide_aspect(n: &Value) -> &str {
    option(n, ASPECT, "Auto")
}
/// `all-at-once` lists are not revealed step by step in the player.
pub(crate) fn slide_delivery(n: &Value) -> &str {
    option(n, DELIVERY, "one-by-one-drill-in")
}

fn options(n: &Value) -> Option<&Value> {
    n["extensions"]
        .as_array()?
        .iter()
        .find(|e| e["provider"] == PROVIDER)?
        .get("content")
}
fn option<'a>(n: &'a Value, key: &str, default: &'a str) -> &'a str {
    options(n).and_then(|o| o[key].as_str()).unwrap_or(default)
}

// Return only the changed extensions, preserving unknown properties and order.
fn change(n: &Value, key: &str, val: &str) -> Result<Option<Value>, ()> {
    let mut exts = match n.get("extensions") {
        None => vec![],
        Some(a) => a.as_array().ok_or(())?.clone(),
    };
    let remove = val == "auto" && matches!(key, TOPIC | LIST | SUMMARY | IMAGE);
    let i = match exts.iter().position(|e| e["provider"] == PROVIDER) {
        Some(i) => i,
        None if remove => return Ok(None),
        None => {
            exts.push(json!({"provider": PROVIDER, "content": {}}));
            exts.len() - 1
        }
    };
    let map = exts[i]["content"].as_object_mut().ok_or(())?;
    if remove {
        if map.remove(key).is_none() {
            return Ok(None);
        }
    } else {
        if map.get(key).and_then(Value::as_str) == Some(val) {
            return Ok(None);
        }
        map.insert(key.into(), json!(val));
    }
    Ok(Some(Value::Array(exts)))
}

const INK: Color = Color::from_rgb(31, 34, 38);
const LINE: Color = Color::from_rgb(226, 229, 233);
const ROW: f32 = 24.;
type Edit = Option<(&'static str, &'static str)>;

fn slide_ink(ui: &Ui) -> Color {
    if ui.visuals().dark_mode { Color::from_rgb(236, 240, 246) } else { INK }
}
fn slide_muted(ui: &Ui) -> Color {
    if ui.visuals().dark_mode { Color::from_rgb(176, 184, 198) } else { Color::from_gray(116) }
}
fn slide_line(ui: &Ui) -> Color {
    if ui.visuals().dark_mode { Color::from_rgb(62, 67, 78) } else { LINE }
}

fn divider(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 17.), egui::Sense::hover());
    ui.painter()
        .hline(r.x_range(), r.center().y, Stroke::new(1_f32, slide_line(ui)));
}

fn surface(ui: &Ui, resp: &egui::Response, radius: u8) {
    let dark = ui.visuals().dark_mode;
    let fill = if resp.is_pointer_button_down_on() {
        if dark { Color::from_rgb(62, 68, 80) } else { LINE }
    } else if resp.hovered() {
        if dark { Color::from_rgb(54, 59, 69) } else { Color::from_gray(250) }
    } else if dark {
        Color::from_rgb(44, 48, 56)
    } else {
        Color::WHITE
    };
    ui.painter().rect(
        resp.rect,
        radius,
        fill,
        Stroke::new(1_f32, if resp.has_focus() { slide_ink(ui) } else { slide_line(ui) }),
        egui::StrokeKind::Inside,
    );
}

fn popup(ui: &Ui, resp: &egui::Response, body: impl FnOnce(&mut Ui)) {
    let id = resp.id.with("choices");
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(id));
    }
    egui::popup_below_widget(
        ui,
        id,
        resp,
        egui::popup::PopupCloseBehavior::CloseOnClick,
        |ui| {
            ui.spacing_mut().item_spacing = vec2(4., 3.);
            body(ui);
        },
    );
}

fn row(ui: &mut Ui, key: &'static str, label: &str, current: &str, choices: Choices) -> Edit {
    let mut changed = None;
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), egui::Sense::hover());
    let mut control = r;
    let ink = slide_ink(ui);
    if key != DELIVERY {
        ui.painter().text(
            r.left_center(),
            egui::Align2::LEFT_CENTER,
            label,
            FontId::proportional(13.),
            ink,
        );
        control.min.x = control.right() - 72.;
    }
    let resp = ui.interact(control, ui.make_persistent_id(key), egui::Sense::click());
    let name = choices
        .iter()
        .find(|c| c.0 == current)
        .map_or(current, |c| c.1);
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, format!("{label}: {name}"))
    });
    surface(ui, &resp, 8);
    let c = control.right_center() - vec2(15., 0.);
    let mut txt = control.shrink2(vec2(9., 0.));
    txt.max.x = c.x - 7.;
    caption(ui.painter(), txt, name, 13., ink, 1);
    ui.painter().add(egui::Shape::line(
        vec![c - vec2(3.5, 1.5), c + vec2(0., 2.), c + vec2(3.5, -1.5)],
        Stroke::new(1_f32, ink),
    ));
    popup(ui, &resp, |ui| {
        for &(val, name) in choices {
            if ui.selectable_label(val == current, name).clicked() && val != current {
                changed = Some((key, val));
            }
        }
    });
    changed
}

fn labeled_control(ui: &mut Ui, label: &str, body: impl FnOnce(&mut Ui) -> Edit) -> Edit {
    let muted = slide_muted(ui);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 4.;
        ui.label(
            egui::RichText::new(label)
                .size(11.5)
                .color(muted),
        );
        body(ui)
    })
    .inner
}

fn layout_picker(ui: &mut Ui, preview: &Preview<'_>) -> Edit {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW + 2.), egui::Sense::hover());
    let dark = ui.visuals().dark_mode;
    let line = slide_line(ui);
    let p = ui.painter();
    p.rect(
        r,
        7,
        if dark { Color::from_rgb(44, 48, 56) } else { Color::WHITE },
        Stroke::new(1_f32, line),
        egui::StrokeKind::Inside,
    );
    let mut changed = None;
    for (i, &(val, name)) in LAYOUTS.iter().enumerate() {
        let w = r.width() / LAYOUTS.len() as f32;
        let cell = Rect::from_min_size(r.min + vec2(i as f32 * w, 0.), vec2(w, r.height()));
        let enabled = val != "lyric-list" || preview.delivery != "all-at-once";
        let resp = ui.interact(
            cell,
            ui.make_persistent_id((LAYOUT, val)),
            if enabled {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            },
        );
        let active = val == preview.layout;
        resp.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, enabled, active, name)
        });
        if i > 0 {
            p.vline(
                cell.left(),
                (cell.top() + 7.)..=(cell.bottom() - 7.),
                Stroke::new(0.75_f32, slide_line(ui)),
            );
        }
        if active || enabled && (resp.hovered() || resp.has_focus()) {
            p.rect_filled(
                cell.shrink(0.75),
                6,
                if active {
                    if dark { Color::from_rgb(66, 74, 90) } else { Color::from_gray(226) }
                } else if dark {
                    Color::from_rgb(54, 59, 69)
                } else {
                    Color::from_gray(244)
                },
            );
        }
        let c = cell.center();
        let ink = if enabled { slide_ink(ui) } else if dark { Color::from_rgb(100, 108, 122) } else { Color::from_gray(184) };
        let st = Stroke::new(1.45_f32, ink);
        let path = |points: &[(f32, f32)]| {
            p.add(egui::Shape::line(
                points.iter().map(|&(x, y)| c + vec2(x, y)).collect(),
                st,
            ));
        };
        match val {
            "fishbone" => {
                path(&[(-8., 0.), (8., 0.)]);
                path(&[(-6., 0.), (-3., -5.), (0., -5.)]);
                path(&[(2., 0.), (4., -5.), (7., -5.)]);
                path(&[(-1., 0.), (2., 5.), (5., 5.)]);
            }
            "timeline" => {
                path(&[(-8., 0.), (8., 0.)]);
                path(&[(-5., -6.), (-5., -2.)]);
                path(&[(3., -6.), (3., -2.)]);
                path(&[(-1., 2.), (-1., 6.)]);
            }
            _ => {
                for y in [-5., 0., 5.] {
                    path(&[(-2., y), (7., y)]);
                }
                match val {
                    "brace-list" => path(&[
                        (-4., -5.5),
                        (-6., -5.),
                        (-6., -1.5),
                        (-7.5, 0.),
                        (-6., 1.5),
                        (-6., 5.),
                        (-4., 5.5),
                    ]),
                    "bullet-list" => {
                        for y in [-5., 0., 5.] {
                            p.circle_filled(c + vec2(-5.7, y), 1., ink);
                        }
                    }
                    _ => {
                        path(&[(-7., -5.), (-2., -5.)]);
                        p.add(egui::Shape::convex_polygon(
                            vec![c + vec2(-6.5, -2.), c + vec2(-3., 0.), c + vec2(-6.5, 2.)],
                            ink,
                            Stroke::NONE,
                        ));
                    }
                }
            }
        }
        if resp.clicked() && !active && enabled {
            changed = Some((LAYOUT, val));
        }
        resp.on_hover_text(if enabled {
            name
        } else {
            "逐行布局不支持同时出现"
        });
    }
    changed
}

fn visible(n: &Value, key: &str, auto: bool) -> bool {
    match option(n, key, "auto") {
        "skip" => false,
        "show" => true,
        _ => auto,
    }
}
fn single_chain(root: &Value, path: &Path) -> bool {
    let mut up = 0;
    let mut n = root;
    for &(group, index) in path {
        up = if group == "attached" && kids(n, group).len() == 1 {
            up + 1
        } else {
            0
        };
        n = &kids(n, group)[index];
    }
    while up < 3 && kids(n, "attached").len() == 1 {
        up += 1;
        n = &kids(n, "attached")[0];
    }
    up >= 3
}
fn summary_members<'a>(parent: &'a Value, n: &Value) -> &'a [Value] {
    let children = kids(parent, "attached");
    let range = parent["summaries"]
        .as_array()
        .and_then(|ss| ss.iter().find(|s| s["topicId"] == n["id"]))
        .and_then(|s| s["range"].as_str());
    if range == Some("master") {
        return children;
    }
    range
        .and_then(|s| s.strip_prefix('(')?.strip_suffix(')')?.split_once(','))
        .and_then(|(a, b)| {
            children.get(a.trim().parse::<usize>().ok()?..=b.trim().parse::<usize>().ok()?)
        })
        .unwrap_or_default()
}
fn title(n: &Value) -> &str {
    let t = text(n, "title");
    if t.is_empty() {
        "无标题主题"
    } else {
        t
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Frame {
    Topic,
    Summary,
    List(usize),
    Drill(usize),
}
struct Preview<'a> {
    n: &'a Value,
    members: &'a [Value],
    frames: Vec<Frame>,
    delivery: &'a str,
    layout: &'a str,
    show_list: bool,
}
impl<'a> Preview<'a> {
    fn new(root: &'a Value, path: &Path) -> Self {
        let n = at(root, path);
        let children = kids(n, "attached");
        let chain = single_chain(root, path);
        let parent = path
            .iter()
            .take(path.len().saturating_sub(1))
            .fold(root, |n, &(group, i)| &kids(n, group)[i]);
        let group = path.last().map_or("", |p| p.0);
        let summary = group == "summary";
        let members = if summary {
            summary_members(parent, n)
        } else {
            &[]
        };
        let delivery = option(n, DELIVERY, "one-by-one-drill-in");
        let all = delivery == "all-at-once";
        let layout_default = if text(n, "structureClass").contains("fishbone") {
            "fishbone"
        } else if text(n, "structureClass").contains("timeline") {
            "timeline"
        } else if path.is_empty()
            || path.len() == 1
                && children.len() > 1
                && title(n).chars().count() <= 24
                && children.iter().all(|c| title(c).chars().count() <= 24)
        {
            "brace-list"
        } else if all {
            "bullet-list"
        } else {
            "lyric-list"
        };
        let mut layout = option(n, LAYOUT, layout_default);
        if all && layout == "lyric-list" {
            layout = layout_default;
        }
        let show_list = !children.is_empty() && visible(n, LIST, !chain);
        let topic_auto = path.len() <= 1
            || group == "detached"
            || chain
            || option(parent, LIST, "auto") == "skip"
            || n["image"].is_object()
            || n["href"].is_string()
            || summary && !visible(n, SUMMARY, true);
        let mut frames = vec![];
        if summary && visible(n, SUMMARY, true) {
            frames.push(Frame::Summary);
        }
        if visible(n, TOPIC, topic_auto) {
            frames.push(Frame::Topic);
        }
        if show_list {
            if all {
                frames.push(Frame::List(children.len() - 1));
            } else {
                for (i, child) in children.iter().enumerate() {
                    frames.push(Frame::List(i));
                    if delivery == "one-by-one-drill-in"
                        && visible(
                            child,
                            TOPIC,
                            !kids(child, "attached").is_empty() || child["image"].is_object(),
                        )
                    {
                        frames.push(Frame::Drill(i));
                    }
                }
            }
        }
        Self {
            n,
            members,
            frames,
            delivery,
            layout,
            show_list,
        }
    }
}

// The fullscreen player renders with the same palette as this preview, so the
// theme chosen here is exactly what the audience sees.
pub(crate) fn palette(theme: &str) -> (Color, Color, Color) {
    let (bg, fg, accent) = match theme {
        "light" => (0xf4f4f4, 0x282828, 0x505962),
        "innocence" => (0xecf4e9, 0x28352a, 0x497a56),
        "shape-for-you" => (0xf5d8dd, 0x382b33, 0xa1425c),
        "midnight-rose" => (0x010518, 0xffffff, 0x9eaeff),
        "hubble-bubble" => (0x1d663a, 0xffffff, 0xcde48f),
        "hand-drawn" => (0xdce2d4, 0x25375d, 0x2f4db5),
        _ => (0x000000, 0xffffff, 0xbcbcbc),
    };
    let c = |x: u32| Color::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8);
    (c(bg), c(fg), c(accent))
}
fn caption(p: &Painter, r: Rect, s: &str, size: f32, color: Color, rows: usize) {
    caption_aligned(p, r, s, size, color, rows, false);
}
fn caption_aligned(
    p: &Painter,
    r: Rect,
    s: &str,
    size: f32,
    color: Color,
    rows: usize,
    centered: bool,
) {
    if !r.is_positive() {
        return;
    }
    let mut j = egui::text::LayoutJob::simple(
        s.chars().take(256).collect(),
        FontId::proportional(size),
        color,
        r.width(),
    );
    j.wrap.max_rows = rows;
    if centered {
        j.halign = egui::Align::Center;
    }
    let p = p.with_clip_rect(r.intersect(p.clip_rect()));
    let g = p.layout_job(j);
    let pos = pos2(
        if centered { r.center().x } else { r.left() },
        r.center().y - g.size().y / 2.,
    );
    if centered {
        p.galley(pos + vec2(0.45, 0.), g.clone(), color);
    }
    p.galley(pos, g, color);
}

fn shadow(ui: &Ui, rect: Rect, radius: u8, blur: u8, dy: i8) {
    ui.painter().add(
        egui::epaint::Shadow {
            offset: [0, dy],
            blur,
            spread: 0,
            color: Color::from_black_alpha(30),
        }
        .as_shape(rect, radius),
    );
}

fn theme_picker(ui: &mut Ui, current: &str, sample: &str) -> Edit {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "更换风格"));
    shadow(ui, r, 7, 4, 1);
    surface(ui, &resp, 7);
    let ink = slide_ink(ui);
    caption_aligned(ui.painter(), r, "更换风格", 13., ink, 1, true);
    let mut changed = None;
    popup(ui, &resp, |ui| {
        let popup_ink = slide_ink(ui);
        for pair in THEMES.chunks(2) {
            ui.horizontal(|ui| {
                let w = (ui.available_width() - ui.spacing().item_spacing.x) * 0.5;
                for &(val, name) in pair {
                    let (tile, response) =
                        ui.allocate_exact_size(vec2(w, 51.), egui::Sense::click());
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::SelectableLabel,
                            true,
                            val == current,
                            name,
                        )
                    });
                    let (bg, fg, _) = palette(val);
                    let slide = Rect::from_min_size(tile.min, vec2(w, 32.));
                    ui.painter().rect_filled(slide, 4, bg);
                    caption_aligned(ui.painter(), slide.shrink(3.), sample, 10., fg, 1, true);
                    let legend = Rect::from_min_max(slide.left_bottom(), tile.max);
                    caption_aligned(ui.painter(), legend, name, 11., popup_ink, 1, false);
                    if val == current || response.hovered() || response.has_focus() {
                        ui.painter().rect_stroke(
                            slide,
                            4,
                            Stroke::new(2_f32, ui.visuals().selection.stroke.color),
                            egui::StrokeKind::Inside,
                        );
                        if val == current {
                            ui.painter().text(
                                legend.right_center(),
                                egui::Align2::RIGHT_CENTER,
                                "✓",
                                FontId::proportional(12.),
                                popup_ink,
                            );
                        }
                    }
                    if response.clicked() && current != val {
                        changed = Some((THEME, val));
                    }
                }
            });
        }
    });
    changed
}

fn pager(ui: &mut Ui, r: Rect, id: egui::Id, page: &mut usize, len: usize) {
    let nav = Rect::from_center_size(r.center_bottom() - vec2(0., 15.), vec2(88., 22.));
    let left = Rect::from_min_size(nav.min, vec2(23., nav.height()));
    let right = Rect::from_min_size(nav.right_top() - vec2(23., 0.), left.size());
    let prev = ui.interact(left, id.with("prev"), egui::Sense::click());
    let next = ui.interact(right, id.with("next"), egui::Sense::click());
    prev.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, *page > 0, "上一张预览")
    });
    next.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, *page + 1 < len, "下一张预览")
    });
    if prev.clicked() {
        *page = page.saturating_sub(1);
    }
    if next.clicked() {
        *page = (*page + 1).min(len - 1);
    }
    if ui.rect_contains_pointer(r) || prev.has_focus() || next.has_focus() {
        let p = ui.painter();
        p.rect_filled(nav, 11, Color::from_black_alpha(185));
        for (resp, glyph, enabled) in [
            (&prev, '\u{e072}', *page > 0),
            (&next, '\u{e073}', *page + 1 < len),
        ] {
            if resp.has_focus() || resp.hovered() && enabled {
                p.circle_filled(resp.rect.center(), 9., Color::from_white_alpha(35));
            }
            p.text(
                resp.rect.center(),
                egui::Align2::CENTER_CENTER,
                glyph,
                FontId::new(12., egui::FontFamily::Name("lucide".into())),
                if enabled { Color::WHITE } else { Color::GRAY },
            );
        }
        p.text(
            nav.center(),
            egui::Align2::CENTER_CENTER,
            format!("{} / {}", *page + 1, len),
            FontId::proportional(10.),
            Color::WHITE,
        );
    }
    ui.data_mut(|d| d.insert_temp(id, *page));
}

// One local thumbnail per inspector, decoded on demand using Document's bounded loader.
fn thumbnail(ui: &Ui, doc: &Document, src: &str) -> Option<egui::TextureHandle> {
    let member = Document::image_member(src)?;
    let key = (doc.resource_id, member.to_owned());
    let id = ui.id().with("slide-thumbnail");
    type Cache = ((u64, String), Option<egui::TextureHandle>);
    if let Some((old, texture)) = ui.data(|d| d.get_temp::<Cache>(id)) {
        if old == key {
            return texture;
        }
    }
    ui.data_mut(|d| d.insert_temp(id, (key.clone(), None::<egui::TextureHandle>)));
    let job = doc.image_job(member)?;
    let ctx = ui.ctx().clone();
    std::thread::spawn(move || {
        if let Some(im) = job() {
            let tex = ctx.load_texture(
                "slide-thumbnail",
                egui::ColorImage::from_rgba_unmultiplied(
                    [im.width() as usize, im.height() as usize],
                    im.as_raw(),
                ),
                egui::TextureOptions::LINEAR,
            );
            ctx.data_mut(|d| {
                if d.get_temp::<Cache>(id).is_some_and(|(old, _)| old == key) {
                    d.insert_temp(id, (key, Some(tex)));
                }
            });
            ctx.request_repaint();
        }
    });
    None
}
fn draw_topic(ui: &Ui, p: &Painter, r: Rect, n: &Value, doc: &Document, fg: Color, accent: Color) {
    let src = text(&n["image"], "src");
    let mut title_box = r.shrink(10.);
    if !src.is_empty() {
        let img = &n["image"];
        let wide = img["width"]
            .as_f64()
            .zip(img["height"].as_f64())
            .is_some_and(|(w, h)| h > 0. && w >= 2. * h);
        let default = if r.height() > r.width() || wide || src.ends_with(".svg") {
            "aboveTitle"
        } else {
            "left"
        };
        let placement = option(n, IMAGE, default);
        let mut slot = title_box;
        let center = title_box.center();
        match placement {
            "right" => {
                slot.min.x = center.x + 3.;
                title_box.max.x = center.x - 3.;
            }
            "aboveTitle" => {
                slot.max.y = center.y + 9.;
                title_box.min.y = slot.bottom() + 2.;
            }
            "belowTitle" => {
                slot.min.y = center.y - 9.;
                title_box.max.y = slot.top() - 2.;
            }
            "full" => slot = r,
            _ => {
                slot.max.x = center.x - 3.;
                title_box.min.x = center.x + 3.;
            }
        }
        if let Some(tex) = thumbnail(ui, doc, src) {
            let size = tex.size_vec2();
            let scale = if placement == "full" {
                (slot.width() / size.x).max(slot.height() / size.y)
            } else {
                (slot.width() / size.x).min(slot.height() / size.y)
            };
            p.with_clip_rect(slot.intersect(p.clip_rect())).image(
                tex.id(),
                Rect::from_center_size(slot.center(), size * scale),
                Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                Color::WHITE,
            );
        } else {
            p.rect_filled(slot, 2., accent.gamma_multiply(0.25));
            caption(p, slot.shrink(4.), "图片", 11., fg, 1);
        }
        if placement == "full" {
            p.rect_filled(r, 0., Color::from_black_alpha(125));
            caption_aligned(p, title_box, title(n), 19., Color::WHITE, 3, true);
            return;
        }
    }
    caption_aligned(p, title_box, title(n), 19., fg, 3, true);
}
fn draw_list(
    p: &Painter,
    r: Rect,
    n: &Value,
    items: &[Value],
    active: usize,
    layout: &str,
    all: bool,
    fg: Color,
    accent: Color,
) {
    let box_ = r.shrink(9.);
    let heading = Rect::from_min_max(box_.min, pos2(box_.right(), box_.top() + 24.));
    caption(p, heading, title(n), 14., fg, 1);
    if items.is_empty() {
        return;
    }
    let area = Rect::from_min_max(pos2(box_.left(), heading.bottom() + 3.), box_.max);
    let count = (area.height() / 17.).floor().max(1.) as usize;
    let end = if all {
        items.len().min(count)
    } else {
        (active + 1).min(items.len())
    };
    let start = end.saturating_sub(count);
    let step = area.height() / (end - start).max(1) as f32;
    let x = area.left() + 7.;
    let mut last_y = None;
    for (idx, item) in items[start..end].iter().enumerate() {
        let y = area.top() + (idx as f32 + 0.5) * step;
        let c = if all || idx + start == active {
            fg
        } else {
            fg.gamma_multiply(0.65)
        };
        let st = Stroke::new(1.4_f32, accent);
        match layout {
            "timeline" => {
                if let Some(old) = last_y {
                    p.line_segment([pos2(x, old), pos2(x, y)], st);
                }
                p.circle_filled(pos2(x, y), 3., accent);
            }
            "fishbone" => {
                p.line_segment([pos2(x, area.top()), pos2(x, area.bottom())], st);
                p.line_segment([pos2(x, y + 5.), pos2(x + 9., y - 3.)], st);
            }
            "brace-list" => {
                p.line_segment([pos2(x, y), pos2(x + 8., y)], st);
                if let Some(old) = last_y {
                    p.line_segment([pos2(x, old), pos2(x, y)], st);
                }
            }
            "lyric-list" => {
                if idx + start == active {
                    p.rect_filled(
                        Rect::from_center_size(pos2(x, y), vec2(3., 12.)),
                        1.,
                        accent,
                    );
                }
            }
            _ => {
                p.circle_filled(pos2(x, y), 2.5, accent);
            }
        }
        last_y = Some(y);
        let more = all && idx + 1 == end && end < items.len();
        let s = if more {
            format!("{}　+{}", title(item), items.len() - end)
        } else {
            title(item).to_owned()
        };
        caption(
            p,
            Rect::from_min_max(
                pos2(x + 13., y - step / 2.),
                pos2(area.right(), y + step / 2.),
            ),
            &s,
            12.,
            c,
            1,
        );
    }
}

impl Editor {
    fn apply_slide(&mut self, key: &str, val: &str) {
        let path = if matches!(key, THEME | ASPECT) {
            vec![]
        } else if let Some(p) = self.path_to(&self.selected) {
            p
        } else {
            return;
        };
        match change(at(self.root(), &path), key, val) {
            Ok(Some(v)) => {
                self.mark();
                at_mut(self.root_mut(), &path)["extensions"] = v;
            }
            Ok(None) => {}
            Err(()) => self.message = "无法编辑原有演说扩展".into(),
        }
    }
    pub(crate) fn slide_sidebar(&mut self, ui: &mut Ui) {
        ui.vertical(|ui| {
            ui.set_width(ui.available_width().min(228.));
            self.slide_body(ui);
        });
    }

    fn slide_body(&mut self, ui: &mut Ui) {
        let Some(path) = self.path_to(&self.selected) else {
            ui.weak("请选择主题");
            return;
        };
        let root = &self.doc.sheets[self.index]["rootTopic"];
        let theme = option(root, THEME, "default");
        let aspect = option(root, ASPECT, "Auto");
        let preview = Preview::new(root, &path);
        let n = preview.n;
        let multi = self.selection.len() > 1;
        let mut edit = None;
        ui.spacing_mut().item_spacing.y = 12.;
        let mut start_pitch = false;
        ui.horizontal(|ui| {
            let (heading, _) = ui.allocate_exact_size(vec2(ui.available_width() - 96., 22.), egui::Sense::hover());
            caption(ui.painter(), heading, "演说模式预览", 13.5, slide_ink(ui), 1);
            if ui.button("全屏播放").clicked() {
                start_pitch = true;
            }
        });
        let ratio = match aspect {
            "4:3" => 4. / 3.,
            "9:16" => 9. / 16.,
            "3:4" => 3. / 4.,
            _ => 16. / 9.,
        };
        if start_pitch {
            self.pitch.start();
        }
        let w = ui.available_width().max(1.).min(196. * ratio);
        let id = ui
            .id()
            .with(("slide-page", self.doc.resource_id, &self.selected));
        let len = preview.frames.len();
        let mut page = ui
            .data(|d| d.get_temp::<usize>(id))
            .unwrap_or(0)
            .min(len.saturating_sub(1));
        ui.vertical_centered(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(w, w / ratio), egui::Sense::hover());
            let p = ui.painter_at(r);
            let (bg, fg, accent) = palette(theme);
            shadow(ui, r, 9, 13, 4);
            p.rect_filled(r, 9, bg);
            match preview.frames.get(page).filter(|_| !multi) {
                Some(Frame::Topic) => draw_topic(ui, &p, r, n, &self.doc, fg, accent),
                Some(Frame::Drill(i)) => {
                    draw_topic(ui, &p, r, &kids(n, "attached")[*i], &self.doc, fg, accent)
                }
                Some(Frame::List(i)) => draw_list(
                    &p,
                    r,
                    n,
                    kids(n, "attached"),
                    *i,
                    preview.layout,
                    preview.delivery == "all-at-once",
                    fg,
                    accent,
                ),
                Some(Frame::Summary) => {
                    draw_list(&p, r, n, preview.members, 0, "brace-list", true, fg, accent)
                }
                None => caption_aligned(
                    &p,
                    r.shrink(12.),
                    if multi {
                        "已选择多个主题"
                    } else {
                        "当前幻灯片不可见"
                    },
                    13.,
                    fg,
                    2,
                    true,
                ),
            }
            if !multi && len > 1 {
                pager(ui, r, id, &mut page, len);
            }
        });
        ui.add_space(4.);
        edit = theme_picker(ui, theme, title(n)).or(edit);
        ui.add_space(4.);
        edit = row(ui, ASPECT, "长宽比", aspect, ASPECTS).or(edit);
        if !multi {
            divider(ui);
            if path.last().is_some_and(|p| p.0 == "summary") {
                edit = row(
                    ui,
                    SUMMARY,
                    "概要幻灯片",
                    option(n, SUMMARY, "auto"),
                    VISIBILITY,
                )
                .or(edit);
            }
            edit = row(
                ui,
                TOPIC,
                "主题幻灯片",
                option(n, TOPIC, "auto"),
                VISIBILITY,
            )
            .or(edit);
            if !text(&n["image"], "src").is_empty() {
                edit = row(ui, IMAGE, "图片位置", option(n, IMAGE, "auto"), PLACEMENTS).or(edit);
            }
            if !kids(n, "attached").is_empty() {
                divider(ui);
                edit = row(ui, LIST, "列表幻灯片", option(n, LIST, "auto"), VISIBILITY).or(edit);
                if preview.show_list {
                    edit = labeled_control(ui, "演说方式", |ui| {
                        row(ui, DELIVERY, "演说方式", preview.delivery, DELIVERIES)
                    })
                    .or(edit);
                    edit = labeled_control(ui, "布局", |ui| layout_picker(ui, &preview)).or(edit);
                }
            }
        }
        if let Some((key, val)) = edit {
            self.apply_slide(key, val);
            let next = Preview::new(self.root(), &path);
            let page = match key {
                LIST | LAYOUT | DELIVERY => next
                    .frames
                    .iter()
                    .position(|f| matches!(f, Frame::List(_)))
                    .unwrap_or(0),
                TOPIC | IMAGE => next
                    .frames
                    .iter()
                    .position(|f| *f == Frame::Topic)
                    .unwrap_or(0),
                SUMMARY => 0,
                _ => page,
            };
            ui.data_mut(|d| d.insert_temp(id, page));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_body_centers_topic_and_keeps_navigation_inside_preview() {
        let ctx = egui::Context::default();
        crate::interface::style(&ctx);
        let mut e = Editor::new(None, None);
        e.root_mut()["title"] = json!("城市漫步");
        e.root_mut()["children"] = json!({"attached":[{"id":"c","title":"公园"}]});
        let out = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.set_width(228.);
                e.slide_sidebar(ui);
            });
        });
        let label = |s: &str| {
            out.shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(t) if t.galley.text() == s => {
                        Some(t.galley.rect.translate(t.pos.to_vec2()))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {s}"))
        };
        let slide = out
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Rect(r)
                    if (r.rect.width() - 228.).abs() < 1.
                        && (r.rect.height() - 128.25).abs() < 1.
                        && r.fill == Color::BLACK =>
                {
                    Some(r.rect)
                }
                _ => None,
            })
            .expect("228pt black title slide");
        assert!(slide.center().distance(label("城市漫步").center()) < 1.);
        assert!((label("更换风格").center().y - slide.bottom() - 28.).abs() < 1.);
        assert!(label("演说方式").bottom() < label("逐一出现并钻入").top());
    }

    #[test]
    fn theme_tile_and_layout_segment_apply_to_their_own_scopes() {
        let ctx = egui::Context::default();
        crate::interface::style(&ctx);
        let mut e = Editor::new(None, None);
        e.selected = text(&kids(e.root(), "attached")[0], "id").to_owned();
        let frame = |events: Vec<egui::Event>, e: &mut Editor| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(264., 800.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| e.slide_sidebar(ui));
                },
            )
        };
        let center = |out: &egui::FullOutput, s: &str| {
            out.shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(t) if t.galley.text() == s => {
                        Some(t.pos + t.galley.rect.center().to_vec2())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {s}"))
        };
        let out = frame(vec![], &mut e);
        let change_style = center(&out, "更换风格");
        let layout = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Rect(r)
                    if (r.rect.width() - 228.).abs() < 1. && (r.rect.height() - 26.).abs() < 1. =>
                {
                    Some(r.rect)
                }
                _ => None,
            })
            .expect("five-segment strip");
        let click = |p: egui::Pos2, e: &mut Editor| {
            frame(vec![egui::Event::PointerMoved(p)], e);
            for pressed in [true, false] {
                frame(
                    vec![egui::Event::PointerButton {
                        pos: p,
                        pressed,
                        button: egui::PointerButton::Primary,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    e,
                );
            }
            frame(vec![], e)
        };
        let menu = click(change_style, &mut e);
        click(center(&menu, "午夜玫瑰"), &mut e);
        assert_eq!(option(e.root(), THEME, ""), "midnight-rose");
        click(
            layout.right_center() - vec2(layout.width() / 10., 0.),
            &mut e,
        );
        assert_eq!(option(e.node(), LAYOUT, ""), "timeline");
        assert_eq!(option(e.root(), LAYOUT, ""), "");
        assert_eq!(option(e.node(), THEME, ""), "");
    }

    #[test]
    fn topic_and_sheet_edits_round_trip_without_overwriting_extensions() {
        let mut e = Editor::new(None, None);
        e.root_mut()["children"] = json!({"attached":[{"id":"child","extensions":[{"provider":"example","content":42},{"provider":PROVIDER,"extra":1,"content":{"future":[1]}}]}]});
        e.selected = "child".into();
        let original = e.sheet().clone();
        let history = e.undo.len();
        e.apply_slide(TOPIC, "auto");
        assert_eq!(e.undo.len(), history);
        e.apply_slide(TOPIC, "skip");
        e.apply_slide(THEME, "light");
        e.apply_slide(ASPECT, "9:16");
        assert_eq!(option(e.node(), TOPIC, "auto"), "skip");
        assert_eq!(
            options(e.root()).unwrap(),
            &json!({THEME:"light",ASPECT:"9:16"})
        );
        assert_eq!(
            e.node()["extensions"][0],
            json!({"provider":"example","content":42})
        );
        let saved = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("slide-sidebar-{}.xmind", root_id(e.sheet())));
        e.doc.save(&saved).unwrap();
        assert_eq!(Document::open(&saved).unwrap().sheets, e.doc.sheets);
        e.apply_slide(TOPIC, "auto");
        assert_eq!(
            e.node()["extensions"][1],
            json!({"provider":PROVIDER,"extra":1,"content":{"future":[1]}})
        );
        for _ in 0..4 {
            e.history(true);
        }
        assert_eq!(e.sheet(), &original);
        e.history(false);
        assert_eq!(option(e.node(), TOPIC, "auto"), "skip");
    }

    #[test]
    fn delivery_changes_local_preview_sequence_without_rewriting_layout() {
        let mut e = Editor::new(None, None);
        e.root_mut()["children"] =
            json!({"attached":[{"id":"a","children":{"attached":[{"id":"nested"}]}},{"id":"b"}]});
        e.apply_slide(LAYOUT, "lyric-list");
        let root = vec![];
        assert_eq!(
            Preview::new(e.root(), &root).frames,
            [
                Frame::Topic,
                Frame::List(0),
                Frame::Drill(0),
                Frame::List(1)
            ]
        );
        e.apply_slide(DELIVERY, "one-by-one");
        assert_eq!(
            Preview::new(e.root(), &root).frames,
            [Frame::Topic, Frame::List(0), Frame::List(1)]
        );
        e.apply_slide(DELIVERY, "all-at-once");
        let p = Preview::new(e.root(), &root);
        assert_eq!(p.frames, [Frame::Topic, Frame::List(1)]);
        assert_eq!(p.layout, "brace-list");
        assert_eq!(option(e.root(), LAYOUT, ""), "lyric-list");
        e.apply_slide(LIST, "skip");
        e.apply_slide(TOPIC, "skip");
        assert!(Preview::new(e.root(), &root).frames.is_empty());
    }
}
