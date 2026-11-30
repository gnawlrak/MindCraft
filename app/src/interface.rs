use crate::{
    canvas::Action,
    editor::{descend, text, Editor, LeftPanel, Panel},
};
use eframe::egui::{self, *};
use std::sync::Arc;

const INK: Color32 = Color32::from_rgb(43, 46, 53);
const MUTED: Color32 = Color32::from_rgb(102, 107, 116);
const LINE: Color32 = Color32::from_rgb(225, 226, 230);
const ACC: Color32 = Color32::from_rgb(217, 70, 78);
const TINT: Color32 = Color32::from_rgb(252, 236, 237);

#[derive(Clone, Copy)]
pub(crate) struct ChromePalette {
    pub ink: Color32,
    pub muted: Color32,
    pub line: Color32,
    pub acc: Color32,
    pub tint: Color32,
    pub bar_bg: Color32,
    pub sidebar_bg: Color32,
    pub pill_bg: Color32,
    pub pill_border: Color32,
    pub hover_bg: Color32,
    pub active_bg: Color32,
    pub disabled: Color32,
    pub card_format: Color32,
    pub menu_hover: Color32,
    pub danger: Color32,
}

impl ChromePalette {
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                ink: Color32::from_rgb(242, 245, 250),
                muted: Color32::from_rgb(176, 184, 198),
                line: Color32::from_rgb(56, 60, 70),
                acc: Color32::from_rgb(235, 94, 102),
                tint: Color32::from_rgb(66, 36, 40),
                bar_bg: Color32::from_rgb(29, 31, 37),
                sidebar_bg: Color32::from_rgb(24, 26, 31),
                pill_bg: Color32::from_rgb(36, 39, 46),
                pill_border: Color32::from_rgb(62, 67, 78),
                hover_bg: Color32::from_rgb(52, 56, 66),
                active_bg: Color32::from_rgb(58, 63, 75),
                disabled: Color32::from_rgb(112, 118, 132),
                card_format: Color32::from_rgb(33, 36, 43),
                menu_hover: Color32::from_rgb(66, 38, 42),
                danger: Color32::from_rgb(248, 113, 113),
            }
        } else {
            Self {
                ink: INK,
                muted: MUTED,
                line: LINE,
                acc: ACC,
                tint: TINT,
                bar_bg: Color32::WHITE,
                sidebar_bg: Color32::from_rgb(247, 247, 249),
                pill_bg: Color32::WHITE,
                pill_border: Color32::from_black_alpha(16),
                hover_bg: Color32::from_gray(239),
                active_bg: Color32::from_gray(237),
                disabled: Color32::from_gray(188),
                card_format: Color32::from_rgb(241, 243, 244),
                menu_hover: Color32::from_rgb(252, 238, 239),
                danger: Color32::from_rgb(211, 47, 47),
            }
        }
    }

    pub fn of(ui: &Ui) -> Self {
        Self::new(ui.visuals().dark_mode)
    }
}

fn icons() -> FontFamily {
    FontFamily::Name("lucide".into())
}
pub(crate) fn shortcut(mac: &'static str, other: &'static str) -> &'static str {
    if cfg!(target_os = "macos") { mac } else { other }
}
pub(crate) fn font_definitions() -> FontDefinitions {
    static FONTS: std::sync::OnceLock<FontDefinitions> = std::sync::OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut f = FontDefinitions::default();
            f.font_data.insert(
                "icons".into(),
                Arc::new(FontData::from_static(include_bytes!("../lucide.ttf"))),
            );
            f.families.insert(icons(), vec!["icons".into()]);
            for path in [
                "/System/Library/Fonts/Hiragino Sans GB.ttc",
                "C:/Windows/Fonts/msyh.ttc",
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            ] {
                if let Ok(bytes) = std::fs::read(path) {
                    let mut face = FontData::from_owned(bytes);
                    // Align Hiragino fallback ink with Latin digits in mixed egui rows.
                    if path.ends_with("Hiragino Sans GB.ttc") {
                        face.tweak.y_offset_factor = 0.24;
                    }
                    f.font_data.insert("cjk".into(), Arc::new(face));
                    for n in [FontFamily::Proportional, FontFamily::Monospace] {
                        f.families.get_mut(&n).unwrap().push("cjk".into());
                    }
                    break;
                }
            }
            for path in [
                "/System/Library/Fonts/Apple Symbols.ttf",
                "/System/Library/Fonts/SFNS.ttf",
                "C:/Windows/Fonts/seguisym.ttf",
                "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf",
            ] {
                if let Ok(bytes) = std::fs::read(path) {
                    f.font_data.insert("symbols".into(), Arc::new(FontData::from_owned(bytes)));
                    for n in [FontFamily::Proportional, FontFamily::Monospace] {
                        f.families.get_mut(&n).unwrap().push("symbols".into());
                    }
                    break;
                }
            }
            f
        })
        .clone()
}

pub fn style(ctx: &Context) {
    ctx.set_fonts(font_definitions());
    apply_theme(ctx, false);
}

pub fn apply_theme(ctx: &Context, dark: bool) {
    let p = ChromePalette::new(dark);
    let mut v = if dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = if dark { Color32::from_rgb(26, 28, 34) } else { Color32::WHITE };
    v.window_fill = if dark { Color32::from_rgb(38, 41, 49) } else { Color32::WHITE };
    v.faint_bg_color = if dark { Color32::from_rgb(34, 37, 44) } else { Color32::from_gray(247) };
    v.extreme_bg_color = if dark { Color32::from_rgb(22, 24, 29) } else { Color32::from_gray(242) };
    v.override_text_color = Some(p.ink);
    v.widgets.noninteractive.fg_stroke.color = p.ink;
    v.widgets.noninteractive.bg_stroke.color = p.line;
    v.widgets.noninteractive.corner_radius = 6.into();
    v.widgets.inactive.fg_stroke.color = p.ink;
    v.widgets.inactive.weak_bg_fill = if dark { Color32::from_rgb(46, 50, 60) } else { Color32::from_gray(245) };
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.line);
    v.widgets.inactive.corner_radius = 6.into();
    v.widgets.hovered.fg_stroke.color = if dark { Color32::WHITE } else { p.ink };
    v.widgets.hovered.weak_bg_fill = p.hover_bg;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, if dark { Color32::from_rgb(80, 88, 104) } else { Color32::from_gray(205) });
    v.widgets.hovered.corner_radius = 6.into();
    v.widgets.active.fg_stroke.color = if dark { Color32::WHITE } else { p.ink };
    v.widgets.active.weak_bg_fill = p.active_bg;
    v.widgets.active.corner_radius = 6.into();
    v.widgets.open.fg_stroke.color = if dark { Color32::WHITE } else { p.ink };
    v.window_corner_radius = 11.into();
    v.menu_corner_radius = 11.into();
    v.window_stroke = Stroke::new(1.0_f32, p.pill_border);
    v.popup_shadow = epaint::Shadow {
        offset: [0, 6],
        blur: 22,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 110 } else { 32 }),
    };
    v.selection.bg_fill = if dark { Color32::from_rgb(168, 52, 60) } else { p.tint };
    v.selection.stroke.color = if dark { Color32::WHITE } else { p.acc };
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(6., 7.);
        s.spacing.button_padding = vec2(9., 5.);
        s.visuals.menu_corner_radius = 11.into();
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(14.));
    });
}
fn pill(dark: bool) -> Frame {
    let p = ChromePalette::new(dark);
    Frame::new()
        .fill(p.pill_bg)
        .corner_radius(19)
        .inner_margin(Margin::symmetric(5, 3))
        .stroke(Stroke::new(0.75_f32, p.pill_border))
        .shadow(epaint::Shadow {
            offset: [0, 3],
            blur: 15,
            spread: 0,
            color: Color32::from_black_alpha(if dark { 64 } else { 16 }),
        })
}

pub(crate) fn menu_sep(ui: &mut Ui) {
    let p = ChromePalette::of(ui);
    ui.add_space(3.);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.), Sense::hover());
    ui.painter().hline(r.left() + 6. ..= r.right() - 6., r.center().y, Stroke::new(1_f32, p.line));
    ui.add_space(3.);
}

fn menu_row(ui: &mut Ui, icon: Option<char>, label: &str, shortcut: Option<&str>, enabled: bool, checked: Option<bool>, danger: bool) -> Response {
    let p = ChromePalette::of(ui);
    let fg = if !enabled {
        p.disabled
    } else if danger {
        p.danger
    } else {
        p.ink
    };
    let prefix_w = 8. + if checked.is_some() { 18. } else if icon.is_some() { 20. } else { 0. };
    let sc_g = shortcut.map(|sc| ui.painter().layout_no_wrap(sc.to_owned(), FontId::proportional(11.5), p.muted));
    let shortcut_reserve = sc_g.as_ref().map_or(0., |g| g.size().x + 14.);
    let natural_label_w = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(13.), fg).size().x;
    let needed_w = prefix_w + natural_label_w + shortcut_reserve + 10.;
    let w = ui.available_width().max(needed_w).max(156.);
    let (r, mut res) = ui.allocate_exact_size(vec2(w, 26.), if enabled { Sense::click() } else { Sense::hover() });
    if enabled && (res.hovered() || res.has_focus()) {
        ui.painter().rect_filled(r, 7., p.menu_hover);
    }
    let mut x = r.left() + 8.;
    if let Some(is_checked) = checked {
        if is_checked {
            ui.painter().text(pos2(x + 6., r.center().y), Align2::CENTER_CENTER, "✓", FontId::proportional(12.5), p.acc);
        }
        x += 18.;
    } else if let Some(ch) = icon {
        ui.painter().text(pos2(x + 7., r.center().y), Align2::CENTER_CENTER, ch, FontId::new(13.5, icons()), if enabled && !danger { p.muted } else { fg });
        x += 20.;
    }
    let max_label_w = (r.right() - 8. - shortcut_reserve - x).max(40.);
    let mut job = egui::text::LayoutJob::simple_singleline(label.to_owned(), FontId::proportional(13.), fg);
    job.wrap.max_width = max_label_w;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let text_g = ui.painter().layout_job(job);
    ui.painter().galley(pos2(x, r.center().y - text_g.size().y * 0.5), text_g, fg);
    if let Some(sc_g) = sc_g {
        ui.painter().galley(pos2(r.right() - 8. - sc_g.size().x, r.center().y - sc_g.size().y * 0.5), sc_g, p.muted);
    }
    res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label));
    if enabled {
        res = res.on_hover_cursor(CursorIcon::PointingHand);
    }
    res
}

pub(crate) fn menu_item(ui: &mut Ui, icon: Option<char>, label: &str, shortcut: Option<&str>, enabled: bool) -> Response {
    menu_row(ui, icon, label, shortcut, enabled, None, false)
}

pub(crate) fn menu_item_danger(ui: &mut Ui, icon: Option<char>, label: &str, enabled: bool) -> Response {
    menu_row(ui, icon, label, None, enabled, None, true)
}

pub(crate) fn menu_check(ui: &mut Ui, label: &str, checked: bool) -> Response {
    menu_row(ui, None, label, None, true, Some(checked), false)
}

fn popup(ui: &Ui, trigger: &Response, above: bool, width: f32, body: impl FnOnce(&mut Ui)) {
    let id = trigger.id.with("menu");
    if trigger.clicked() { ui.memory_mut(|m| m.toggle_popup(id)); }
    egui::popup::popup_above_or_below_widget(ui, id, trigger,
        if above { AboveOrBelow::Above } else { AboveOrBelow::Below },
        egui::popup::PopupCloseBehavior::CloseOnClick, |ui| {
            ui.spacing_mut().item_spacing = vec2(0., 2.);
            ui.set_min_width(width);
            body(ui);
        });
}

fn caption(ui: &mut Ui, text: &str, limit: f32, selected: bool, chevron: bool) -> Response {
    let p = ChromePalette::of(ui);
    let mut job = egui::text::LayoutJob::simple_singleline(text.into(), FontId::proportional(13.), p.ink);
    job.wrap.max_width = limit;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    let width = galley.size().x + if chevron {31.} else {20.};
    let (r, res) = ui.allocate_exact_size(vec2(width, 28.), Sense::click());
    if selected || res.hovered() || res.has_focus() {
        ui.painter().rect_filled(r, 14., if selected { p.active_bg } else { p.hover_bg });
    }
    let center=pos2(r.left()+10.+galley.size().x*0.5,r.center().y);
    paint_centered(ui.painter(),center,galley,p.ink);
    if chevron {ui.painter().text(r.right_center()-vec2(10.,0.), Align2::CENTER_CENTER, '\u{e071}', FontId::new(10.,icons()), p.muted);}
    res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, text));
    res.on_hover_cursor(CursorIcon::PointingHand)
}

fn topic_count(topic: &serde_json::Value) -> usize {
    1 + ["attached", "detached", "summary", "callout"].iter().flat_map(|k| topic["children"][k].as_array().into_iter().flatten()).map(topic_count).sum::<usize>()
}
pub(crate) fn paint_centered(p:&Painter, center:Pos2, galley:Arc<Galley>, color:Color32) {
    let ink=if galley.mesh_bounds.is_positive(){galley.mesh_bounds}else{galley.rect};
    p.galley(center-ink.center().to_vec2(),galley,color);
}
fn tool(ui: &mut Ui, glyph: char, name: &str, tip: &str, on: bool, enabled: bool) -> Response {
    let p = ChromePalette::of(ui);
    let w = if name.is_empty() { 32. } else { 52. };
    let h = if name.is_empty() { 30. } else { 48. };
    let (r, mut res) = ui.allocate_exact_size(
        vec2(w, h),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let fg = if !enabled {
        p.disabled
    } else if on {
        p.acc
    } else {
        p.ink
    };
    if on || res.hovered() && enabled {
        let rad = if name.is_empty() { r.height() * 0.5 } else { 12.0 };
        ui.painter()
            .rect_filled(r, rad, if on { p.tint } else { p.hover_bg });
    }
    let y = if name.is_empty() {
        r.center().y
    } else {
        r.top() + 14.
    };
    ui.painter().text(
        pos2(r.center().x, y),
        Align2::CENTER_CENTER,
        glyph,
        FontId::new(if name.is_empty() { 17. } else { 19. }, icons()),
        fg,
    );
    if !name.is_empty() {
        ui.painter().text(
            pos2(r.center().x, r.bottom() - 11.),
            Align2::CENTER_CENTER,
            name,
            FontId::proportional(12.),
            fg,
        );
    }
    res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, tip));
    if enabled {
        res = res.on_hover_cursor(CursorIcon::PointingHand);
    }
    res.on_hover_text(tip)
}
fn divider(ui: &mut Ui, h: f32) {
    let p = ChromePalette::of(ui);
    let (r, _) = ui.allocate_exact_size(vec2(9., h), Sense::hover());
    ui.painter()
        .vline(r.center().x, r.y_range(), Stroke::new(1_f32, p.line));
}

fn insert_button(ui: &mut Ui) -> Response {
    let p = ChromePalette::of(ui);
    let (r,res)=ui.allocate_exact_size(vec2(40.,28.),Sense::click());
    if res.hovered() || res.has_focus(){ui.painter().rect_filled(r, 8., p.hover_bg);}
    let center=r.center();
    ui.painter().text(center-vec2(6.,0.),Align2::CENTER_CENTER,'\u{e140}',FontId::new(16.,icons()),p.ink);
    ui.painter().text(center+vec2(11.,0.),Align2::CENTER_CENTER,'\u{e071}',FontId::new(10.,icons()),p.muted);
    res.widget_info(||WidgetInfo::labeled(WidgetType::Button,true,"插入"));
    res.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("插入")
}
#[cfg(test)]
mod chrome_tests {
    use super::*;

    #[test]
    fn zone_toolbar_gesture_edits_the_map_without_panning_it() {
        let ctx=Context::default();style(&ctx);let mut ed=Editor::new(None,None);
        let frame=|e:&mut Editor,events|ctx.run(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(1180.,760.))),events,..Default::default()},|ctx|{
            e.keys(ctx);e.command_bar(ctx);CentralPanel::default().show(ctx,|ui|e.show_zone_map(ui));
        });
        let button=|p,pressed|Event::PointerButton{pos:p,pressed,button:PointerButton::Primary,modifiers:Modifiers::NONE};
        for _ in 0..3 {frame(&mut ed,vec![]);}
        let out=frame(&mut ed,vec![]);
        let tool=out.shapes.iter().find_map(|s|match &s.shape {Shape::Text(t) if t.galley.text()=="\u{e439}"=>Some(t.pos+t.galley.size()*0.5),_=>None}).unwrap();
        let before=ed.sheet().clone();let pan=ed.canvas.pan;
        frame(&mut ed,vec![Event::PointerMoved(tool),button(tool,true)]);frame(&mut ed,vec![button(tool,false)]);
        assert!(ed.zone_active());
        let (a,b)=(pos2(145.,105.),pos2(295.,180.));
        frame(&mut ed,vec![Event::PointerMoved(a),button(a,true)]);frame(&mut ed,vec![Event::PointerMoved(b)]);frame(&mut ed,vec![button(b,false)]);
        assert_eq!(ed.sheet()["zones"][0]["size"],serde_json::json!({"width":150.,"height":75.}));
        assert_eq!(ed.canvas.pan,pan);ed.history(true);assert_eq!(ed.sheet(),&before);
    }

    #[test]
    fn dragging_priority_from_sidebar_marks_only_the_drop_target() {
        let ctx=Context::default();style(&ctx);let mut ed=Editor::new(None,None);ed.panel=Panel::Markers;
        let original=ed.sheet().clone();
        let frame=|e:&mut Editor,events:Vec<Event>|ctx.run(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(1180.,760.))),events,..Default::default()},|ctx|{
            e.inspector(ctx);CentralPanel::default().show(ctx,|ui|{
                let actions=e.canvas.show_with_selection(ui,&e.doc.sheets[e.index],&e.selected,&e.selection,&mut e.edit,&e.doc);
                for action in actions{e.apply(action);}
            });
        });
        for _ in 0..3 {frame(&mut ed,vec![]);}
        let out=frame(&mut ed,vec![]);
        let glyph=|s:&str|out.shapes.iter().find_map(|c|match &c.shape {Shape::Text(t) if t.galley.text()==s=>Some(t.pos+t.galley.size()*0.5),_=>None}).unwrap_or_else(||panic!("missing {s}"));
        let from=glyph("1");let to=glyph("沿河慢走");
        let press=|pos,pressed|Event::PointerButton{pos,pressed,button:PointerButton::Primary,modifiers:Modifiers::NONE};
        frame(&mut ed,vec![Event::PointerMoved(from),press(from,true)]);
        frame(&mut ed,vec![Event::PointerMoved(from-vec2(12.,0.))]);
        frame(&mut ed,vec![Event::PointerMoved(to)]);frame(&mut ed,vec![press(to,false)]);
        assert_eq!(text(ed.node(),"title"),"沿河慢走");assert_eq!(ed.node()["markers"][0]["markerId"],"priority-1");
        assert!(ed.sheet()["rootTopic"]["markers"].is_null());ed.history(true);assert_eq!(ed.sheet(),&original);
    }

    #[test]
    fn paired_sidebars_keep_canvas_width_over_many_frames() {
        let ctx=Context::default();style(&ctx);let mut ed=Editor::new(None,None);
        ed.panel=Panel::Markers;ed.left=LeftPanel::Search;
        for width in [1180.,760.] { for _ in 0..12 {
            let _=ctx.run(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(width,640.))),..Default::default()}, |ctx| {
                ed.inspector(ctx);let canvas=ctx.available_rect();
                let expected=if width>1000. {280.}else{265.};
                assert!((canvas.left()-expected).abs()<2.,"left at {} vs {expected}",canvas.left());
                assert!((canvas.right()-(width-276.)).abs()<2.,"right at {}",canvas.right());
            });
        }}
        ed.toggle_search();assert_eq!(ed.left,LeftPanel::Closed);assert!(ed.panel==Panel::Markers);
    }

    #[test]
    fn floating_controls_fit_and_receive_pointer_events() {
        let ctx = Context::default();
        style(&ctx);
        let mut editor = Editor::new(None,None);
        fn frame(ctx: &Context, ed: &mut Editor, width: f32, events: Vec<Event>) -> FullOutput {
            let input = RawInput {screen_rect: Some(Rect::from_min_size(Pos2::ZERO,vec2(width,460.))), events, ..Default::default()};
            ctx.run(input, |ctx| {
                ed.command_bar(ctx); ed.footer(ctx);
                CentralPanel::default().show(ctx, |ui| {ui.allocate_response(ui.available_size(),Sense::click_and_drag());});
            })
        }
        fn click(ctx:&Context, ed:&mut Editor, pos:Pos2) {
            for down in [true,false] {
                frame(ctx,ed,760.,vec![Event::PointerMoved(pos),Event::PointerButton{pos,button:PointerButton::Primary,pressed:down,modifiers:Modifiers::NONE}]);
            }
        }
        for w in [1180.,760.] {
            for _ in 0..3 {frame(&ctx,&mut editor,w,vec![]);}
            let output=frame(&ctx,&mut editor,w,vec![]);
            let ink_y=|name:&str| output.shapes.iter().find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.job.text==name => Some(t.pos.y+t.galley.mesh_bounds.center().y), _=>None,
            }).unwrap_or_else(|| panic!("missing text: {name}"));
            assert!((ink_y("\u{e158}")-ink_y("\u{e435}")).abs()<1.5,"file export and inspector must share a baseline");
            let summary_color=output.shapes.iter().find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.job.text=="\u{e36d}" => Some(t.fallback_color), _=>None,
            }).unwrap();
            assert!(summary_color.r()>150,"a range tool must be dimmed on the root");
            let _ = ink_y("\u{e2a0}");
            let _ = ink_y("\u{e29f}");
            assert!((ink_y("\u{e0f8}") - crate::macos_window::TRAFFIC_LIGHT_CENTER_Y as f32).abs() < 2.0, "home icon y {} vs 22.0", ink_y("\u{e0f8}"));
            let pal = ChromePalette::new(false);
            let toolbar_rect = output.shapes.iter().find_map(|s| match &s.shape {
                Shape::Rect(r) if r.fill == pal.bar_bg && r.rect.top() < 1.0 && (r.rect.width() - w).abs() < 1.0 => Some(r.rect),
                _ => None,
            }).expect("editor-toolbar rect");
            assert!((toolbar_rect.center().y - crate::macos_window::TRAFFIC_LIGHT_CENTER_Y as f32).abs() < 0.6, "toolbar center {} vs 22.0", toolbar_rect.center().y);
            assert!((ink_y("主题: 1 / 13")-ink_y("100%")).abs()<1.5,"count/zoom: {} / {}",ink_y("主题: 1 / 13"),ink_y("100%"));
            let tab_rect = output.shapes.iter().find_map(|s| match &s.shape {
                Shape::Rect(r) if r.fill == pal.tint && (r.rect.height() - 22.0).abs() < 1.0 && r.rect.center().y > 400.0 => Some(r.rect),
                _ => None,
            }).expect("active sheet tab pill");
            let top_gap = tab_rect.top() - 430.0;
            let bottom_gap = 460.0 - tab_rect.bottom();
            assert!((top_gap - bottom_gap).abs() < 1.0, "sheet tab not vertically centered: top_gap={top_gap}, bottom_gap={bottom_gap}, {tab_rect:?}");
        }
        let glyph_center=|glyph:&str, output:FullOutput|output.shapes.into_iter().find_map(|s|match s.shape {
            Shape::Text(t) if t.galley.text()==glyph=>Some(t.pos+t.galley.size()*0.5),_=>None
        }).unwrap();
        let preview=glyph_center("\u{e489}",frame(&ctx,&mut editor,760.,vec![]));
        click(&ctx,&mut editor,preview);assert!(editor.panel==Panel::Slide);
        click(&ctx,&mut editor,preview);assert!(editor.panel==Panel::None);
        let home=glyph_center("\u{e0f8}",frame(&ctx,&mut editor,760.,vec![]));
        click(&ctx,&mut editor,home);
        assert_eq!(ctx.data(|d|d.get_temp::<bool>(Id::new("go-home"))),Some(true));
        let count=editor.doc.sheets.len();
        let add_sheet=output_pos(&ctx, &mut editor, 760., "\u{e140}", true);
        click(&ctx,&mut editor,add_sheet);
        assert_eq!(editor.doc.sheets.len(),count+1);
        let format=glyph_center("\u{e435}",frame(&ctx,&mut editor,760.,vec![]));
        click(&ctx,&mut editor,format);
        assert!(editor.panel==Panel::Format);
        let text_center = |label:&str, output:FullOutput| {
            output.shapes.into_iter().find_map(|s| match s.shape {
                Shape::Text(t) if t.galley.job.text==label => Some(t.pos+t.galley.size()*0.5),
                _ => None,
            }).unwrap_or_else(||panic!("missing control: {label}"))
        };
        let zoom=text_center("100%",frame(&ctx,&mut editor,760.,vec![]));
        click(&ctx,&mut editor,zoom);
        frame(&ctx,&mut editor,760.,vec![]);
        let stop=text_center("300%",frame(&ctx,&mut editor,760.,vec![]));
        click(&ctx,&mut editor,stop);
        assert_eq!(editor.canvas.zoom,3.);

        fn output_pos(ctx: &Context, ed: &mut Editor, width: f32, glyph: &str, bottom: bool) -> Pos2 {
            let out = frame(ctx, ed, width, vec![]);
            out.shapes.into_iter().filter_map(|s| match s.shape {
                Shape::Text(t) if t.galley.text() == glyph => Some(t.pos + t.galley.size() * 0.5),
                _ => None,
            }).max_by(|a, b| if bottom { a.y.total_cmp(&b.y) } else { b.y.total_cmp(&a.y) }).unwrap()
        }
    }

    #[test]
    fn the_flexible_floating_toggle_sits_in_the_toolbar_and_warns_when_flipped() {
        let ctx = Context::default();
        style(&ctx);
        let mut editor = Editor::new(None, None);
        fn frame(ctx: &Context, ed: &mut Editor, events: Vec<Event>) -> FullOutput {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(760., 460.))),
                events,
                ..Default::default()
            };
            ctx.run(input, |ctx| {
                ed.command_bar(ctx);
                ed.canvas_notice(ctx);
                ed.footer(ctx);
                CentralPanel::default().show(ctx, |ui| {
                    ui.allocate_response(ui.available_size(), Sense::click_and_drag());
                });
            })
        }
        let glyph = |out: &FullOutput| {
            out.shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.text() == "\u{e124}" => Some(t.pos + t.galley.size() * 0.5),
                    _ => None,
                })
                .expect("the toolbar must carry the flexible-floating toggle")
        };
        assert!(!editor.floating_flexible());
        for _ in 0..3 {
            let _ = frame(&ctx, &mut editor, vec![]);
        }
        let at = glyph(&frame(&ctx, &mut editor, vec![]));
        assert!(at.y < 44., "the toggle belongs in the 44pt toolbar, got {at:?}");
        for down in [true, false] {
            let _ = frame(
                &ctx,
                &mut editor,
                vec![
                    Event::PointerMoved(at),
                    Event::PointerButton {
                        pos: at,
                        button: PointerButton::Primary,
                        pressed: down,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
        assert!(editor.floating_flexible(), "clicking the toolbar toggle must switch it on");
        assert_eq!(editor.doc.sheets[0]["floatingTopicFlexible"], serde_json::json!(true));
        let on = frame(&ctx, &mut editor, vec![]);
        let texts: Vec<String> = on
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) => Some(t.galley.text().to_owned()),
                _ => None,
            })
            .collect();
        assert!(texts.iter().any(|t| t == "注意"), "no warning heading after switching on: {texts:?}");
        assert!(
            texts.iter().any(|t| t.contains("不再自动避让")),
            "the warning has to say what stops happening: {texts:?}"
        );

        for down in [true, false] {
            let _ = frame(
                &ctx,
                &mut editor,
                vec![
                    Event::PointerMoved(at),
                    Event::PointerButton {
                        pos: at,
                        button: PointerButton::Primary,
                        pressed: down,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
        assert!(!editor.floating_flexible(), "the same click must switch it back off");
        assert!(editor.doc.sheets[0]["floatingTopicFlexible"].is_null());
        let (off, _) = editor.notice.clone().expect("closing warns as well");
        assert!(off.contains("恢复自动避让"), "{off}");
    }

    #[test]
    fn pill_tool_and_insert_hover_radius_matches_capsule_container() {
        let ctx = Context::default();
        style(&ctx);
        let mut tool_rect = Rect::NOTHING;
        let _ = ctx.run(RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800., 600.))),
            ..Default::default()
        }, |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                pill(false).show(ui, |ui| ui.horizontal(|ui| {
                    tool_rect = tool(ui, '\u{e0f8}', "", "测试", false, true).rect;
                    let _ = insert_button(ui);
                }));
            });
        });
        let out = ctx.run(RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800., 600.))),
            events: vec![Event::PointerMoved(tool_rect.center())],
            ..Default::default()
        }, |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                pill(false).show(ui, |ui| ui.horizontal(|ui| {
                    let _ = tool(ui, '\u{e0f8}', "", "测试", false, true);
                    let _ = insert_button(ui);
                }));
            });
        });
        let hover_rects: Vec<_> = out.shapes.iter().filter_map(|s| match &s.shape {
            Shape::Rect(r) if r.fill == ChromePalette::new(false).hover_bg => Some(r),
            _ => None,
        }).collect();
        assert!(!hover_rects.is_empty());
        for r in hover_rects {
            assert_eq!(r.corner_radius, epaint::CornerRadius::same(15));
        }
    }

    #[test]
    fn macos_shortcut_glyphs_and_long_menu_rows_render_within_bounds() {
        let ctx = Context::default();
        style(&ctx);
        if cfg!(target_os = "macos") {
            let _ = ctx.run(RawInput::default(), |ctx| {
                ctx.fonts(|f| {
                    let fid = FontId::proportional(12.0);
                    let missing_uv = f.layout_no_wrap("\u{10FFFE}".into(), fid.clone(), Color32::WHITE).rows[0].glyphs[0].uv_rect;
                    for ch in ['⇧', '⌥', '⌘'] {
                        let g = f.layout_no_wrap(ch.to_string(), fid.clone(), Color32::WHITE);
                        assert_ne!(g.rows[0].glyphs[0].uv_rect, missing_uv, "missing glyph for {ch:?}");
                    }
                });
            });
        }
        let mut row_rect = Rect::NOTHING;
        let out = ctx.run(RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400., 300.))),
            ..Default::default()
        }, |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                ui.set_width(180.);
                row_rect = menu_item(ui, Some('\u{e0cd}'), "导入 Markdown / OPML / FreeMind…", Some("⇧⌘S"), true).rect;
            });
        });
        for s in &out.shapes {
            if let Shape::Text(t) = &s.shape {
                assert!(t.pos.x + t.galley.size().x <= row_rect.right() + 0.5, "text overflowed row: {:?}", t.galley.text());
            }
        }
    }
}

pub(crate) fn sidebar_tabs(ui:&mut Ui, labels:&[&str],selected:usize)->usize {
    let pal = ChromePalette::of(ui);
    let width=ui.available_width();let height=29.;let mut next=selected;
    let (track,_)=ui.allocate_exact_size(vec2(width,height),Sense::hover());
    ui.painter().rect_filled(track,7.,pal.hover_bg);
    for (i,&name) in labels.iter().enumerate(){
        let part=(width-4.)/labels.len() as f32;
        let r=Rect::from_min_size(track.min+vec2(2.+part*i as f32,2.),vec2(part,height-4.));
        let response=ui.interact(r,ui.id().with(("panel-tab",name)),Sense::click());
        response.widget_info(||WidgetInfo::selected(WidgetType::SelectableLabel,true,i==selected,name));
        if i==selected||response.hovered()||response.has_focus(){ui.painter().rect_filled(r,5.,if i==selected{pal.pill_bg}else{pal.active_bg});}
        let g=ui.painter().layout_no_wrap(name.into(),FontId::proportional(13.),pal.ink);paint_centered(ui.painter(),r.center(),g,pal.ink);
        if response.on_hover_cursor(CursorIcon::PointingHand).clicked(){next=i;}
    }
    next
}
fn subhead(ui: &mut Ui, name: &str) {
    ui.add_space(4.);
    ui.label(RichText::new(name).size(17.).strong());
}
impl Editor {
    fn command_bar(&mut self, ctx: &Context) {
        let p = ChromePalette::new(self.dark_mode);
        let width = ctx.screen_rect().width();
        let native_inset = if cfg!(target_os = "macos") { 84.0 } else { 0.0 };
        let range = !self.selection.is_empty() && !self.selection.iter().any(|id| id == text(&self.sheet()["rootTopic"], "id"));
        let show_center = width >= 660.0;
        let center_w = 256.0_f32;

        TopBottomPanel::top("editor-toolbar")
            .exact_height(44.0)
            .frame(Frame::new().fill(p.bar_bg).inner_margin(Margin::symmetric(10, 0)))
            .show_separator_line(false)
            .show(ctx, |ui| {
                let bar = ui.max_rect();
                ui.painter().hline(0.0..=width, bar.bottom() - 0.5, Stroke::new(1.0_f32, p.line));
                let center_rect = Rect::from_center_size(pos2(width * 0.5, bar.center().y), vec2(center_w, bar.height()));

                // Left Zone (after macOS traffic lights)
                let left_start = bar.left() + native_inset;
                let left_end = if show_center { (center_rect.left() - 6.0).max(left_start + 80.0) } else { bar.right() - 140.0 };
                let left_rect = Rect::from_min_max(pos2(left_start, bar.top()), pos2(left_end, bar.bottom()));
                ui.scope_builder(UiBuilder::new().max_rect(left_rect), |ui| {
                    ui.spacing_mut().item_spacing = vec2(2., 0.);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        if tool(ui, '\u{e0f8}', "", "返回首页", false, true).clicked() {
                            ctx.data_mut(|d| d.insert_temp(Id::new("go-home"), true));
                        }

                        let title = self.path.as_ref().and_then(|p| p.file_stem()).and_then(|s| s.to_str())
                            .unwrap_or(text(&self.sheet()["rootTopic"], "title"));
                        let title = if title.is_empty() { "未命名导图" } else { title };
                        let reserve = if left_rect.width() >= 250.0 { 150.0 } else { 112.0 };
                        let title_cap = (left_rect.width() - reserve).clamp(32.0, 170.0);
                        let doc_label = if self.dirty { format!("● {title}") } else { title.to_owned() };
                        let doc_btn = caption(ui, &doc_label, title_cap, false, true)
                            .on_hover_text(format!("{} · 文件与历史记录", title));
                        popup(ui, &doc_btn, false, 260., |ui| {
                            if menu_item(ui, Some('\u{e140}'), "新建导图", Some("⌘N"), true).clicked() { self.new_doc(); }
                            if menu_item(ui, Some('\u{e063}'), "从模板新建…", None, true).clicked() { ctx.data_mut(|d| d.insert_temp(egui::Id::new("open-templates"), true)); }
                            if menu_item(ui, Some('\u{e140}'), "新建标签页", Some("⌘T"), true).clicked() { ctx.data_mut(|d| d.insert_temp(egui::Id::new("new-tab"), true)); }
                            if menu_item(ui, Some('\u{e0cd}'), "打开…", Some("⌘O"), true).clicked() { self.open(); }
                            if menu_item(ui, Some('\u{e0cd}'), "导入 Markdown / OPML / FreeMind…", None, true).clicked() { self.import_external(); }
                            if menu_item(ui, Some('\u{e150}'), "保存", Some("⌘S"), true).clicked() { self.save(false); }
                            if menu_item(ui, Some('\u{e150}'), "另存为…", Some("⇧⌘S"), true).clicked() { self.save(true); }
                            menu_sep(ui);
                            if menu_item(ui, Some('\u{e154}'), "查找与替换…", Some("⌘F"), true).clicked() { self.toggle_search(); }
                            if menu_item(ui, Some('\u{e132}'), "重命名画布…", None, true).clicked() { self.field("画布名称"); }
                            let mode_label = ctx.data(|d| d.get_temp::<String>(Id::new("theme-label"))).unwrap_or_else(|| if self.dark_mode { "深色".into() } else { "浅色".into() });
                            if menu_item(ui, Some('\u{e157}'), &format!("外观：{mode_label}"), None, true).clicked() {
                                ctx.data_mut(|d| d.insert_temp(Id::new("cycle-theme"), true));
                            }
                            if menu_item(ui, Some('\u{e157}'), "偏好设置…", Some("⌘,"), true).clicked() {
                                ctx.data_mut(|d| d.insert_temp(Id::new("open-settings"), true));
                            }
                            menu_sep(ui);
                            for (back, text, sc) in [(true, "撤销", "⌘Z"), (false, "重做", "⇧⌘Z")] {
                                if menu_item(ui, Some(if back { '\u{e2a0}' } else { '\u{e29f}' }), text, Some(sc), self.history_available(back)).clicked() { self.history(back); }
                            }
                        });

                        divider(ui, 16.);
                        if tool(ui, '\u{e2a0}', "", "撤销 (⌘Z)", false, self.history_available(true)).clicked() { self.history(true); }
                        if tool(ui, '\u{e29f}', "", "重做 (⇧⌘Z)", false, self.history_available(false)).clicked() { self.history(false); }
                        if left_rect.width() >= 250.0 {
                            if tool(ui, '\u{e154}', "", "查找与替换 (⌘F)", self.left == LeftPanel::Search, true).clicked() {
                                self.toggle_search();
                            }
                        }
                        if !show_center {
                            divider(ui, 16.);
                            let more = tool(ui, '\u{e0ba}', "", "导图操作", false, true);
                            popup(ui, &more, false, 150., |ui| {
                                if menu_item(ui, Some('\u{e140}'), "子主题", Some("Tab"), true).clicked() { self.apply(Action::Child(self.selected.clone())); }
                                if menu_item(ui, Some('\u{e140}'), "同级主题", Some("Return"), true).clicked() { self.apply(Action::Sibling(self.selected.clone())); }
                                if menu_item(ui, Some('\u{e140}'), "自由主题", None, true).clicked() { self.apply(Action::Float(0., 155.)); }
                                menu_sep(ui);
                                if menu_item(ui, Some('\u{e429}'), "联系线", None, true).clicked() { self.relation(); }
                                if menu_item(ui, Some('\u{e36d}'), "概要", None, range).clicked() { self.structure("summary"); }
                                if menu_item(ui, Some('\u{e1ca}'), "外框", None, range).clicked() { self.structure("boundary"); }
                                if menu_item(ui, Some('\u{e439}'), "专区", None, self.can_begin_zone()).clicked() { self.begin_zone(); }
                                if menu_item(ui, Some('\u{e182}'), "标签", None, true).clicked() { self.field("标签"); }
                                if menu_item(ui, Some('\u{e1cf}'), "任务", None, true).clicked() { self.open_task(); }
                                if menu_item(ui, Some('\u{e132}'), "备注", None, true).clicked() { self.field("备注"); }
                            });
                        }
                    });
                });

                // Center Zone: Xmind-style centered Mind Map Editing Tools
                if show_center {
                    ui.scope_builder(UiBuilder::new().max_rect(center_rect), |ui| {
                        ui.spacing_mut().item_spacing = vec2(2., 0.);
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            if tool(ui, '\u{e429}', "", "联系线", self.rel.is_some(), true).clicked() { self.relation(); }
                            if tool(ui, '\u{e36d}', "", "概要", false, range).clicked() { self.structure("summary"); }
                            if tool(ui, '\u{e1ca}', "", "外框", false, range).clicked() { self.structure("boundary"); }
                            if tool(ui, '\u{e439}', "", "专区", self.zone_active(), self.can_begin_zone()).clicked() { self.begin_zone(); }
                            if tool(ui, '\u{e182}', "", "标签", self.panel == Panel::Notes && self.field == "标签", true).clicked() { self.field("标签"); }
                            if tool(ui, '\u{e1cf}', "", "任务", self.left == LeftPanel::Task, true).clicked() { self.open_task(); }
                            let insert = insert_button(ui);
                            popup(ui, &insert, false, 176., |ui| {
                                if menu_item(ui, Some('\u{e140}'), "子主题", Some("Tab"), true).clicked() { self.apply(Action::Child(self.selected.clone())); }
                                if menu_item(ui, Some('\u{e140}'), "同级主题", Some("Return"), true).clicked() { self.apply(Action::Sibling(self.selected.clone())); }
                                if menu_item(ui, Some('\u{e140}'), "自由主题", None, true).clicked() {
                                    let n = self.sheet()["rootTopic"]["children"]["detached"].as_array().map_or(0, Vec::len);
                                    self.apply(Action::Float(0., 155. + n as f32 * 58.));
                                }
                                if menu_item(ui, Some('\u{e077}'), "标注", None, true).clicked() { self.apply(Action::AddCallout(self.selected.clone())); }
                                menu_sep(ui);
                                if menu_item(ui, Some('\u{e0f0}'), "本地图片…", None, true).clicked() { self.insert_local_image(); }
                                if menu_item(ui, Some('\u{e130}'), "附件…", None, true).clicked() { self.attach_file(); }
                                if menu_item(ui, Some('\u{e105}'), "超链接…", None, true).clicked() { self.field("超链接"); }
                                if menu_item(ui, Some('\u{e164}'), "公式 (LaTeX)…", None, true).clicked() { self.field("公式"); }
                                if menu_item(ui, Some('\u{e132}'), "备注…", None, true).clicked() { self.field("备注"); }
                            });
                            let freeform = self.is_freeform();
                            let free_tip = if freeform {
                                "自由模式已开启（点击恢复树形自动排版）"
                            } else {
                                "切换到自由模式（无法导出 .xmind，默认保存为 .mindcraft）"
                            };
                            if tool(ui, '\u{e126}', "", free_tip, freeform, true).clicked() {
                                if freeform {
                                    self.set_freeform_mode(ctx, false);
                                } else {
                                    self.freeform_warn_open = true;
                                }
                            }
                            let flexible = self.floating_flexible();
                            let flex_tip = if flexible {
                                "灵活自由主题：开｜浮动主题可停在任意位置，可能重叠（点击关闭自动避让）"
                            } else {
                                "灵活自由主题：关｜浮动主题自动避让（点击允许自由摆放）"
                            };
                            if tool(ui, '\u{e124}', "", flex_tip, flexible, true).clicked() {
                                self.toggle_floating_flexible();
                            }
                        });
                    });
                }

                // Right Zone: Export, Markers, Format, Settings
                let right_start = if show_center { (center_rect.right() + 6.0).min(bar.right() - 140.0) } else { bar.right() - 150.0 };
                let right_rect = Rect::from_min_max(pos2(right_start, bar.top()), bar.right_bottom());
                ui.scope_builder(UiBuilder::new().max_rect(right_rect), |ui| {
                    ui.spacing_mut().item_spacing = vec2(2., 0.);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if tool(ui, '\u{e157}', "", &format!("偏好设置 ({})", shortcut("⌘,", "Ctrl+,")), false, true).clicked() {
                            ctx.data_mut(|d| d.insert_temp(Id::new("open-settings"), true));
                        }
                        for (panel, glyph, name) in [(Panel::Format, '\u{e435}', "格式"), (Panel::Markers, '\u{e167}', "标记与贴纸")] {
                            let active = self.panel == panel;
                            if tool(ui, glyph, "", name, active, true).clicked() {
                                let close = active && (panel != Panel::Markers || self.marker_tab == 0);
                                self.panel = if close { Panel::None } else { panel };
                                if panel == Panel::Markers { self.marker_tab = 0; }
                            }
                        }
                        let export = tool(ui, '\u{e158}', "", "分享与导出", false, true);
                        popup(ui, &export, false, 244., |ui| {
                            if self.doc_has_freeform() {
                                if menu_item(ui, Some('\u{e150}'), "另存为 .mindcraft…", None, true).clicked() { self.save(true); }
                                menu_item(ui, Some('\u{e150}'), "另存为 .xmind（自由模式不可用）", None, false)
                                    .on_disabled_hover_text("自由模式使用自由坐标，无法导出兼容 Xmind 的 .xmind 文件");
                            } else if menu_item(ui, Some('\u{e150}'), "另存为 .xmind…", None, true).clicked() {
                                self.save(true);
                            }
                            menu_sep(ui);
                            if menu_check(ui, "导出时自动展开折叠", self.export_expand_folded).clicked() {
                                self.export_expand_folded = !self.export_expand_folded;
                                ctx.data_mut(|d| d.insert_temp(Id::new("toggle-export-expand-folded"), true));
                            }
                            menu_sep(ui);
                            for (label, ext) in [
                                ("导出 PNG 图片…", "png"),
                                ("导出 SVG 矢量图…", "svg"),
                                ("导出 PDF…", "pdf"),
                                ("导出全部画布为 PDF…", "pdf-all"),
                                ("导出 Markdown (.md)…", "md"),
                                ("导出 Word (.docx)…", "docx"),
                                ("导出 Excel (.xlsx)…", "xlsx"),
                                ("导出 PowerPoint (.pptx)…", "pptx"),
                                ("导出 OPML…", "opml"),
                            ] {
                                if menu_item(ui, Some('\u{e158}'), label, None, true).clicked() { self.export_file(ctx, ext); }
                            }
                            menu_sep(ui);
                            if menu_item(ui, Some('\u{e0a3}'), "复制画布大纲", None, true).clicked() {
                                let mut rows = Vec::new();
                                descend(&self.sheet()["rootTopic"], 0, &mut rows);
                                let outline = rows.into_iter().map(|(depth, _, title)| format!("{}{}", "\t".repeat(depth), title)).collect::<Vec<_>>().join("\n");
                                ctx.copy_text(outline);
                            }
                        });
                    });
                });
            });
    }

    fn footer(&mut self, ctx: &Context) {
        let p = ChromePalette::new(self.dark_mode);
        let width = ctx.screen_rect().width();
        TopBottomPanel::bottom("editor-statusbar")
            .exact_height(30.0)
            .frame(Frame::new().fill(p.bar_bg).inner_margin(Margin::symmetric(10, 0)))
            .show_separator_line(false)
            .show(ctx, |ui| {
                let bar = ui.max_rect();
                ui.painter().hline(0.0..=width, bar.top() + 0.5, Stroke::new(1.0_f32, p.line));
                ui.spacing_mut().item_spacing = vec2(2., 0.);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let cap = (width - 360.).clamp(70., 540.);
                    ui.allocate_ui_with_layout(vec2(cap, 30.), Layout::left_to_right(Align::Center), |ui| {
                        ScrollArea::horizontal().id_salt("sheet-tabs").max_width(cap).min_scrolled_width(0.)
                            .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                            ui.horizontal_centered(|ui| {
                                for i in 0..self.doc.sheets.len() {
                                    let name = text(&self.doc.sheets[i], "title");
                                    let name = if name.is_empty() { format!("画布 {}", i + 1) } else { name.to_owned() };
                                    let active = i == self.index;
                                    let mut job = egui::text::LayoutJob::simple_singleline(name.clone(), FontId::proportional(11.5), if active { p.acc } else { p.muted });
                                    job.wrap.max_width = 104.;
                                    job.wrap.max_rows = 1;
                                    job.wrap.break_anywhere = true;
                                    let galley = ui.painter().layout_job(job);
                                    let (r, tab) = ui.allocate_exact_size(vec2(galley.size().x + 14., 22.), Sense::click());
                                    if active {
                                        ui.painter().rect_filled(r, 5., p.tint);
                                    } else if tab.hovered() {
                                        ui.painter().rect_filled(r, 5., p.hover_bg);
                                    }
                                    paint_centered(ui.painter(), r.center(), galley, if active { p.acc } else { p.muted });
                                    let tab = tab.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(name);
                                    if tab.clicked() && self.index != i { self.activate_sheet(i); }
                                    if tab.double_clicked() { self.field("画布名称"); }
                                    let sheet_count = self.doc.sheets.len();
                                    tab.context_menu(|ui| {
                                        ui.spacing_mut().item_spacing = vec2(0., 2.);
                                        ui.set_min_width(156.);
                                        if menu_item(ui, Some('\u{e132}'), "重命名画布", None, true).clicked() {
                                            if self.index != i { self.activate_sheet(i); }
                                            self.field("画布名称");
                                            ui.close_menu();
                                        }
                                        if menu_item(ui, Some('\u{e0a3}'), "复制画布", None, true).clicked() {
                                            self.duplicate_sheet(i);
                                            ui.close_menu();
                                        }
                                        if menu_item(ui, None, "向左移动", None, i > 0).clicked() {
                                            self.move_sheet(i, i - 1);
                                            ui.close_menu();
                                        }
                                        if menu_item(ui, None, "向右移动", None, i + 1 < sheet_count).clicked() {
                                            self.move_sheet(i, i + 1);
                                            ui.close_menu();
                                        }
                                        menu_sep(ui);
                                        if menu_item_danger(ui, Some('\u{e18d}'), "删除画布", sheet_count > 1).clicked() {
                                            self.delete_sheet(i);
                                            ui.close_menu();
                                        }
                                    });
                                    if i == self.index && ui.data(|d| d.get_temp::<usize>(Id::new("last-sheet-tab"))) != Some(i) {
                                        tab.scroll_to_me(Some(Align::Center));
                                    }
                                }
                                ui.data_mut(|d| d.insert_temp(Id::new("last-sheet-tab"), self.index));
                            });
                        });
                    });
                    if tool(ui, '\u{e140}', "", "新建画布", false, true).clicked() { self.add_sheet(); }

                    // Right side: Xmind-style Topic Count | Zoom | View Toggles (Map, Outliner, Gantt, Focus, Slide)
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let slides = self.panel == Panel::Slide;
                        if tool(ui, '\u{e489}', "", "演说预览", slides, true).clicked() {
                            if slides {
                                self.panel = Panel::None;
                            } else {
                                self.panel = Panel::Slide;
                                self.outline = false;
                                self.gantt = false;
                            }
                        }
                        if tool(ui, '\u{e256}', "", "专注模式", self.focus, true).clicked() {
                            self.focus = true;
                            self.zen_started = Some(std::time::Instant::now());
                        }
                        if tool(ui, '\u{e07d}', "", "甘特图", self.gantt, true).clicked() {
                            self.gantt = true;
                            self.outline = false;
                            self.edit = None;
                            if self.panel == Panel::Slide { self.panel = Panel::None; }
                        }
                        if tool(ui, '\u{e10b}', "", "大纲", self.outline, true).clicked() {
                            self.outline = true;
                            self.gantt = false;
                            self.edit = None;
                            if self.panel == Panel::Slide { self.panel = Panel::None; }
                        }
                        if tool(ui, '\u{e379}', "", "导图", !self.outline && !self.gantt && !slides, true).clicked() {
                            self.outline = false;
                            self.gantt = false;
                            if self.panel == Panel::Slide { self.panel = Panel::None; }
                        }
                        divider(ui, 12.);
                        let pct = self.canvas.zoom * 100.;
                        if ui.add(Button::new(RichText::new("＋").size(12.).color(p.muted)).frame(false)).on_hover_text("放大 (⌘+)").clicked() {
                            self.zoom_step(true);
                        }
                        let zoom = caption(ui, &format!("{pct:.0}%"), 44., false, false).on_hover_text("缩放");
                        popup(ui, &zoom, true, 136., |ui| {
                            for (up, label, sc, enabled) in [(true, "放大", "⌘+", pct < 500.), (false, "缩小", "⌘-", pct > 10.)] {
                                if menu_item(ui, None, label, Some(sc), enabled).clicked() { self.zoom_step(up); }
                            }
                            menu_sep(ui);
                            if menu_item(ui, Some('\u{e256}'), "适应画布", Some("⌘0"), true).clicked() { self.outline = false; self.canvas.fit(); }
                            menu_sep(ui);
                            for stop in [10, 20, 50, 80, 100, 120, 150, 200, 300, 400, 500] {
                                if menu_check(ui, &format!("{stop}%"), (pct - stop as f32).abs() < 0.01).clicked() {
                                    let z = stop as f32 / 100.;
                                    self.canvas.pan *= z / self.canvas.zoom;
                                    self.canvas.zoom = z;
                                }
                            }
                        });
                        if ui.add(Button::new(RichText::new("－").size(12.).color(p.muted)).frame(false)).on_hover_text("缩小 (⌘-)").clicked() {
                            self.zoom_step(false);
                        }
                        divider(ui, 12.);
                        let count = topic_count(&self.sheet()["rootTopic"]);
                        let count_label = format!("主题: {} / {}", self.selection.len(), count);
                        ui.label(RichText::new(count_label).size(11.5).color(p.muted));
                        if self.is_freeform() {
                            divider(ui, 10.);
                            ui.label(RichText::new("自由模式 · .mindcraft").size(11.).color(p.acc));
                        } else if self.md_sync.is_some() {
                            divider(ui, 10.);
                            ui.label(RichText::new("MD 双向同步").size(11.).color(p.acc));
                        }
                    });
                });
            });
    }

    fn inspector(&mut self, ctx: &Context) {
        let p = ChromePalette::new(self.dark_mode);
        let w = ctx.screen_rect().width();
        let both = self.left != LeftPanel::Closed && self.panel != Panel::None;
        if self.left != LeftPanel::Closed {
            let min = if both && w < 950. { (w - 495.).clamp(220., 280.) } else { 280. };
            let max = if both { (w - 495.).clamp(min, 440.) } else { (w - 240.).clamp(min, 440.) };
            let panel = if self.left == LeftPanel::Search {
                SidePanel::left("search-navigation").default_width(min).width_range(min..=max).resizable(true)
            } else {
                SidePanel::left("task-properties").exact_width(min).resizable(false)
            };
            panel.frame(Frame::new().fill(p.sidebar_bg))
                .show_separator_line(true)
                .show(ctx, |outer| {
                    outer.allocate_space(outer.available_size());
                    let rect = outer.max_rect().shrink2(vec2(12., 10.));
                    let mut body = outer.new_child(UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min)));
                    body.set_clip_rect(rect);
                    let ui = &mut body;
                    if self.left == LeftPanel::Search {
                        self.search_sidebar(ui);
                    } else {
                        ui.horizontal(|ui| {
                            subhead(ui, "任务");
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if tool(ui, '\u{e21b}', "", "关闭任务栏", false, true).clicked() { self.left = LeftPanel::Closed; }
                            });
                        });
                        ui.separator();
                        ScrollArea::vertical().id_salt("task-scroll").show(ui, |ui| self.task_sidebar(ui));
                    }
                });
        }
        if self.panel != Panel::None {
            let fill = if self.panel == Panel::Format { p.card_format } else { p.sidebar_bg };
            SidePanel::right("properties")
                .exact_width(276.)
                .resizable(false)
                .show_separator_line(true)
                .frame(Frame::new().fill(fill).inner_margin(Margin::symmetric(12, 10)))
                .show(ctx, |ui| {
                    if self.panel == Panel::Format {
                        self.format_sidebar(ui);
                        return;
                    }
                    let title = match self.panel {
                        Panel::Format => "格式",
                        Panel::Markers => "图标",
                        Panel::Slide => "演说",
                        _ => self.field,
                    };
                    ui.horizontal(|ui| {
                        subhead(ui, title);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if tool(ui, '\u{e436}', "", "关闭右侧栏", false, true).clicked() { self.panel = Panel::None; }
                        });
                    });
                    ui.add_space(4.);
                    match self.panel {
                        Panel::Format => self.format_sidebar(ui),
                        Panel::Markers => self.marker_sidebar(ui),
                        Panel::Slide => {
                            ScrollArea::vertical().id_salt("slide-scroll").auto_shrink([false, false]).show(ui, |ui| {
                                self.slide_sidebar(ui);
                            });
                        }
                        Panel::Notes => {
                            if self.field == "备注" {
                                ui.horizontal(|ui| {
                                    if ui.selectable_label(!self.notes_preview, "编辑").clicked() {
                                        self.notes_preview = false;
                                    }
                                    if ui.selectable_label(self.notes_preview, "Markdown 预览").clicked() {
                                        self.notes_preview = true;
                                    }
                                });
                                ui.add_space(4.);
                                if self.notes_preview {
                                    ScrollArea::vertical().id_salt("notes-md-preview").max_height(260.).show(ui, |ui| {
                                        crate::rich_text::render_markdown_notes(ui, &self.draft, self.dark_mode);
                                    });
                                    ui.add_space(6.);
                                    ui.horizontal(|ui| {
                                        if ui.button("返回编辑").clicked() { self.notes_preview = false; }
                                        if ui.button("完成").clicked() { self.apply_field(); }
                                    });
                                } else {
                                    ui.horizontal(|ui| {
                                        for (label, tok) in [("标题", "\n# 标题\n"), ("列表", "\n- "), ("代码", "\n```\n\n```\n"), ("高亮", "==重点==")] {
                                            if ui.small_button(label).clicked() { self.draft.push_str(tok); }
                                        }
                                    });
                                    ui.add(TextEdit::multiline(&mut self.draft).desired_width(f32::INFINITY).desired_rows(8));
                                    if ui.button("完成").clicked() { self.apply_field(); }
                                }
                            } else {
                                ui.add(TextEdit::multiline(&mut self.draft).desired_width(f32::INFINITY).desired_rows(5));
                                if ui.button("完成").clicked() { self.apply_field(); }
                            }
                        }
                        Panel::None => (),
                    }
                });
        }
    }
}

pub(crate) fn set_window_title(ctx: &Context, title: String) {
    let id = Id::new("last-window-title");
    let changed = ctx.data(|d| d.get_temp::<String>(id).as_ref() != Some(&title));
    if changed {
        ctx.data_mut(|d| {
            d.insert_temp(id, title.clone());
            d.insert_temp(Id::new("reposition-traffic-lights"), true);
        });
        ctx.send_viewport_cmd(ViewportCommand::Title(title));
        ctx.request_repaint();
    }
}

impl Editor {
    /// The warning band under the toolbar: canvas switches that change where
    /// topics may land deserve a sentence, not a three-second toast.
    fn canvas_notice(&mut self, ctx: &Context) {
        let Some((text, at)) = self.notice.clone() else { return };
        if at.elapsed() >= std::time::Duration::from_secs(9) {
            self.notice = None;
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
        let p = ChromePalette::new(self.dark_mode);
        let mut dismiss = false;
        Area::new(Id::new("canvas-notice"))
            .anchor(Align2::CENTER_TOP, [0., 56.])
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                Frame::popup(ui.style())
                    .stroke(Stroke::new(1.0_f32, p.acc))
                    .corner_radius(10)
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.set_max_width(430.);
                                ui.label(RichText::new("注意").size(12.5).strong().color(p.acc));
                                ui.add_space(3.);
                                ui.label(RichText::new(&text).size(12.5));
                            });
                            if ui.small_button("×").clicked() {
                                dismiss = true;
                            }
                        });
                    });
            });
        if dismiss {
            self.notice = None;
        }
    }

    pub(crate) fn update_workspace(&mut self, ctx: &Context, tab_bar: impl FnOnce(&Context)) {
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        if let Some(p) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone())) {
            self.load(p);
        }
        self.poll_markdown_sync();
        self.keys(ctx);
        let title = self
            .path
            .as_ref()
            .and_then(|p| p.file_stem())
            .and_then(|s| s.to_str())
            .unwrap_or(text(&self.sheet()["rootTopic"], "title"));
        set_window_title(
            ctx,
            format!(
                "{}{} · {}",
                title,
                if self.dirty { " *" } else { "" },
                crate::APP_NAME
            ),
        );
        if self.pitch.active {
            crate::pitch::show(ctx, &self.doc.sheets[self.index], &mut self.pitch);
            self.finish_frame(ctx);
            return;
        }
        if !self.focus {
            if cfg!(target_os = "macos") && !ctx.wants_pointer_input() {
                let drag_top = ctx.input(|i| {
                    i.pointer.primary_pressed()
                        && i.pointer.interact_pos().is_some_and(|p| p.y < 44.0 && p.x >= 84.0)
                });
                if drag_top {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
            }
            self.command_bar(ctx);
            tab_bar(ctx);
            self.footer(ctx);
            self.inspector(ctx);
        }
        let mut canvas_rect = ctx.available_rect();
        CentralPanel::default()
            .frame(Frame::new().fill(if self.dark_mode { Color32::from_rgb(24, 26, 30) } else { Color32::WHITE }))
            .show(ctx, |ui| {
                canvas_rect = ui.max_rect();
                if self.gantt {
                    if let Some(id) = crate::gantt::show(ui, self.sheet(), &self.selected) {
                        self.pick(id);
                        self.open_task();
                    }
                } else if self.outline {
                    crate::outliner::show(self, ui);
                } else {
                    self.show_zone_map(ui);
                    self.map_legend(ctx, ui.max_rect());
                }
            });
        if self.canvas.highlight_ids.is_some() && !self.focus {
            Area::new(Id::new("filter-highlight-pill"))
                .pivot(Align2::CENTER_TOP)
                .fixed_pos(canvas_rect.center_top() + vec2(0., 44.))
                .show(ctx, |ui| {
                    pill(self.dark_mode).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("画布筛选高亮中").size(12.));
                            if ui.small_button("清除").clicked() {
                                self.filter_highlight = false;
                                self.canvas.highlight_ids = None;
                            }
                        });
                    });
                });
        }
        if self.scope.is_some() && !self.focus {
            let scope_title = self.scoped_sheet().map(|s| text(&s["rootTopic"], "title").to_owned()).unwrap_or_default();
            Area::new(Id::new("drill-down-banner"))
                .pivot(Align2::CENTER_TOP)
                .fixed_pos(canvas_rect.center_top() + vec2(0., 10.))
                .show(ctx, |ui| {
                    pill(self.dark_mode).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("聚焦分支：{scope_title}")).size(12.));
                            if ui.small_button("退出聚焦").clicked() {
                                let sid = self.scope.clone().unwrap_or_default();
                                self.apply(Action::ToggleScope(sid));
                            }
                        });
                    });
                });
        }
        if self.focus {
            let start = *self.zen_started.get_or_insert_with(std::time::Instant::now);
            let secs = start.elapsed().as_secs();
            let mut rows = Vec::new();
            descend(&self.sheet()["rootTopic"], 0, &mut rows);
            let chars: usize = rows.iter().map(|(_, _, t)| t.chars().count()).sum();
            Area::new(Id::new("exit-focus"))
                .anchor(Align2::RIGHT_TOP, [-12., 12.])
                .show(ctx, |ui| {
                    let muted = ChromePalette::of(ui).muted;
                    pill(self.dark_mode).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{:02}:{:02} · {} 主题 · {} 字", secs / 60, secs % 60, rows.len(), chars)).size(12.).color(muted));
                            if tool(ui, '\u{e29d}', "", "退出专注模式", true, true).clicked() {
                                self.focus = false;
                                self.zen_started = None;
                            }
                        });
                    });
                });
        }
        if self.message != self.last_message {
            self.last_message = self.message.clone();
            self.message_at = (!self.message.is_empty()).then(std::time::Instant::now);
        }
        if !self.message.is_empty() && self.rel.is_none() {
            if self.message_at.is_some_and(|t| t.elapsed() >= std::time::Duration::from_secs(3)) {
                self.message.clear();
                self.last_message.clear();
                self.message_at = None;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(300));
            }
        }
        if !self.message.is_empty() {
            Area::new(Id::new("message"))
                .anchor(Align2::CENTER_BOTTOM, [0., -38.])
                .show(ctx, |ui| {
                    Frame::popup(ui.style()).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(&self.message);
                            if ui.small_button("×").clicked() {
                                self.message.clear();
                                self.last_message.clear();
                                self.message_at = None;
                                self.rel = None;
                            }
                        });
                    });
                });
        }
        self.canvas_notice(ctx);
        self.maybe_autosave();
        self.finish_frame(ctx);
        if let Some((ext_text, mtime, hash)) = self.md_conflict.clone() {
            let p = ChromePalette::new(self.dark_mode);
            egui::Window::new("Markdown 外部已修改")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_TOP, [0.0, 54.0])
                .show(ctx, |ui| {
                    ui.set_max_width(360.0);
                    ui.label("检测到外部程序修改了当前同步的 Markdown 文件，且你当前有未保存的画布改动。");
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("保留本地修改").clicked() {
                            if let Some(src) = self.md_sync.as_mut() {
                                src.last_mtime = mtime;
                                src.last_hash = hash;
                            }
                            self.md_conflict = None;
                        }
                        if ui.add(egui::Button::new(RichText::new("加载外部版本").color(Color32::WHITE)).fill(p.acc)).clicked() {
                            self.apply_external_markdown(ext_text, mtime, hash);
                            self.md_conflict = None;
                            self.message = "已加载外部 Markdown 版本".into();
                        }
                    });
                });
        }
        if self.freeform_warn_open {
            let p = ChromePalette::new(self.dark_mode);
            egui::Window::new("切换到自由模式？")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.set_max_width(360.0);
                    ui.label("自由模式下所有主题均可自由拖拽定位，不再受树形结构约束。");
                    ui.add_space(6.0);
                    ui.colored_label(
                        p.acc,
                        "注意：自由模式下无法保存或导出兼容 Xmind 的 .xmind 文件，将默认保存为自有 .mindcraft 格式（仍可导出 PDF / PNG / SVG / Markdown）。",
                    );
                    ui.add_space(4.0);
                    ui.label("你也可以随时再次点击「自由」恢复树形自动排版（不会丢失节点内容）。");
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("取消").clicked() {
                            self.freeform_warn_open = false;
                        }
                        if ui.add(egui::Button::new(RichText::new("确认进入自由模式").color(Color32::WHITE)).fill(p.acc)).clicked() {
                            self.freeform_warn_open = false;
                            self.set_freeform_mode(ctx, true);
                        }
                    });
                });
        }
    }
}

impl eframe::App for Editor {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.update_workspace(ctx, |_| {});
    }
}

impl Editor {
    fn map_legend(&self, ctx: &Context, canvas: Rect) {
        use crate::editor::marker_sidebar::{legend_entries, paint_document_marker};
        let items = legend_entries(self.sheet());
        if items.is_empty() { return; }
        Area::new(Id::new("map-marker-legend")).movable(false).pivot(Align2::LEFT_BOTTOM)
            .fixed_pos(canvas.left_bottom() + vec2(14., -14.)).show(ctx, |ui| {
                Frame::popup(ui.style()).show(ui, |ui| {
                    ui.strong("图例");
                    ScrollArea::vertical().max_height((canvas.height() * 0.3).min(230.)).show(ui, |ui| {
                        for (id, name) in items {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(vec2(16., 16.), Sense::hover());
                                paint_document_marker(ui.painter(), r, id, self.sheet(), &self.doc);
                                ui.label(name);
                            });
                        }
                    });
                });
            });
    }
    pub(crate) fn finish_frame(&mut self, ctx: &Context) {
        self.frames += 1;
        if let Some(dest) = self.shot.clone() {
            if self.frames == 120 {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            let img = ctx.input(|i| {
                i.events.iter().find_map(|e| {
                    if let Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            });
            if let Some(img) = img {
                if let Some(dir) = dest.parent().filter(|p| !p.as_os_str().is_empty()) {
                    std::fs::create_dir_all(dir).unwrap();
                }
                let pixels: Vec<u8> = img.pixels.iter().flat_map(|p| p.to_array()).collect();
                image::save_buffer(
                    &dest,
                    &pixels,
                    img.size[0] as u32,
                    img.size[1] as u32,
                    image::ColorType::Rgba8,
                )
                .expect("PNG save failed");
                self.close_ok = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            ctx.request_repaint();
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.close_ok && !self.confirm() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
    }
}
