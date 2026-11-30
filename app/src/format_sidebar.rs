use super::{at, at_mut, text, Editor};
use crate::{canvas::PALETTES, document};
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::{json, Value};
include!("topic_inspector.rs");

const SHAPES: &[(&str, &str)] = &[
    ("圆角矩形", "org.xmind.topicShape.roundedRect"),
    ("矩形", "org.xmind.topicShape.rect"),
    ("胶囊形", "org.xmind.topicShape.ellipserect"),
    ("椭圆形", "org.xmind.topicShape.ellipse"),
    ("菱形", "org.xmind.topicShape.diamond"),
    ("六边形", "org.xmind.topicShape.hexagon"),
    ("下划线", "org.xmind.topicShape.underline"),
    ("平行四边形", "org.xmind.topicShape.parallelogram"),
    ("云朵", "org.xmind.topicShape.cloud"),
    ("堆叠", "org.xmind.topicShape.stack"),
];
pub(crate) const BRANCHES: &[(&str, &str)] = &[
    ("曲线", "org.xmind.branchConnection.curve"),
    ("直线", "org.xmind.branchConnection.straight"),
    ("折角", "org.xmind.branchConnection.elbow"),
    ("圆角折角", "org.xmind.branchConnection.roundedElbow"),
    ("方括号", "org.xmind.branchConnection.bracket"),
];
pub(crate) const PATTERNS: &[(&str, &str)] = &[
    ("实线", "solid"),
    ("虚线", "dash"),
    ("长虚线", "longDash"),
    ("点线", "dot"),
    ("点划线", "dashDot"),
    ("无", "none"),
];

fn color(n: u32) -> Color32 {
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
#[derive(Clone, Copy)]
enum MapTarget {
    Sheet,
    Global,
}
fn map_owner(sheet: &Value, target: MapTarget) -> &Value {
    match target {
        MapTarget::Sheet => &sheet["style"],
        MapTarget::Global => &sheet["theme"]["global"],
    }
}
fn palette_text(k: usize) -> String {
    PALETTES[k].map(|n| format!("#{n:06X}")).join(" ")
}

fn clear_override(item: &mut Value, key: &str) {
    if let Some(props) = item
        .get_mut("style")
        .and_then(|s| s.get_mut("properties"))
        .and_then(Value::as_object_mut)
    {
        props.remove(key);
    }
}

fn clear_topic_overrides(topic: &mut Value, key: &str) {
    clear_override(topic, key);
    if key == "fo:font-family" {
        for b in topic
            .get_mut("boundaries")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            clear_override(b, key);
        }
    }
    if let Some(children) = topic.get_mut("children").and_then(Value::as_object_mut) {
        for group in ["attached", "detached", "summary", "callout"] {
            for child in children
                .get_mut(group)
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
            {
                clear_topic_overrides(child, key);
            }
        }
    }
}

impl Editor {
    pub(crate) fn format_sidebar(&mut self, ui: &mut egui::Ui) {
        inspector_skin(ui);
        ui.spacing_mut().item_spacing = egui::vec2(8.,8.);
        let order = [1, 0];
        let i = order.iter().position(|&n| n == self.inspector_tab).unwrap_or(0);
        self.inspector_tab = order[inspector_tabs(ui, i)];
        egui::ScrollArea::vertical()
            .id_salt(("format-scroll", self.inspector_tab))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::NONE.inner_margin(egui::Margin{left:8,right:8,top:16,bottom:12}).show(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8., 12.);
                ui.set_width(ui.available_width().min(228.));
                if self.inspector_tab == 1 {
                    self.topic_inspector(ui);
                } else {
                    self.map_style_controls(ui);
                }
                });
            });
    }

    fn selected_property(&self, key: &str) -> String {
        self.path_to(&self.selected)
            .and_then(|p| self.effective_at(&p, key))
            .map(|v| v.as_str().map(str::to_owned).unwrap_or_else(|| v.to_string()))
            .unwrap_or_default()
    }
    fn topic_width(&mut self, width: Option<f32>) {
        if width.is_some_and(|n| !n.is_finite()) { return; }
        let value = width.map(|n| json!(n.round().max(1.)));
        let paths: Vec<_> = self
            .selection
            .iter()
            .filter_map(|id| self.path_to(id))
            .filter(|p| {
                let old = at(self.root(), p)["customWidth"].as_f64();
                match &value {
                    Some(v) => old != v.as_f64(),
                    None => old.is_some_and(|n| n != 0.),
                }
            })
            .collect();
        if paths.is_empty() {
            return;
        }
        self.mark();
        for p in paths {
            let n = at_mut(self.root_mut(), &p);
            if let Some(v) = &value {
                n["customWidth"] = v.clone();
            } else if let Some(o) = n.as_object_mut() {
                o.remove("customWidth");
            }
        }
    }
    fn map_prop(&self, target: MapTarget, key: &str) -> &str {
        let raw = text(&map_owner(self.sheet(), target)["properties"], key);
        if raw.is_empty() && matches!(target, MapTarget::Sheet) {
            text(&self.sheet()["theme"]["map"]["properties"], key)
        } else {
            raw
        }
    }
    fn map_property(&mut self, target: MapTarget, key: &str, value: &str) -> bool {
        if matches!(target, MapTarget::Global) && !matches!(&self.sheet()["theme"], Value::Object(_) | Value::Null) {
            return false;
        }
        let old = map_owner(self.sheet(), target);
        if !matches!(old, Value::Object(_) | Value::Null)
            || !matches!(&old["properties"], Value::Object(_) | Value::Null)
            || old["properties"][key] == value
        {
            return false;
        }
        self.mark();
        let sheet = &mut self.doc.sheets[self.index];
        if matches!(target, MapTarget::Global) {
            let disabled = format!("global_{key}");
            for role in sheet
                .get_mut("theme")
                .and_then(Value::as_object_mut)
                .into_iter()
                .flat_map(|t| t.values_mut())
            {
                if let Some(p) = role.get_mut("properties").and_then(Value::as_object_mut) {
                    p.remove(&disabled);
                }
            }
            clear_topic_overrides(&mut sheet["rootTopic"], key);
            if key == "fo:font-family" {
                for r in sheet
                    .get_mut("relationships")
                    .and_then(Value::as_array_mut)
                    .into_iter()
                    .flatten()
                {
                    clear_override(r, key);
                }
            }
        }
        let style = match target {
            MapTarget::Sheet => &mut sheet["style"],
            MapTarget::Global => &mut sheet["theme"]["global"],
        };
        if style["id"].is_null() {
            style["id"] = document::topic("")["id"].clone();
        }
        style["properties"][key] = json!(value);
        true
    }
    fn choose_palette(&mut self, k: usize) {
        if self.map_property(MapTarget::Sheet, "multi-line-colors", &palette_text(k)) {
            self.canvas.palette = k;
            self.doc.sheets[self.index]["branchbookPalette"] = json!(k);
        }
    }
}

#[path="map_inspector.rs"]
mod map_inspector;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_style_before_canvas_measurement_never_changes_workbook() {
        let mut e=Editor::new(None,None);e.inspector_tab=1;let before=e.sheet().clone();
        let ctx=egui::Context::default();let _=ctx.run(Default::default(),|ctx|{egui::CentralPanel::default().show(ctx,|ui|e.format_sidebar(ui));});
        assert_eq!(e.root()["customWidth"],Value::Null);assert_eq!(e.sheet(),&before);assert!(!e.dirty);
    }

    #[test]
    fn width_inspector_displays_only_a_shared_figure_width() {
        let mut e = Editor::new(None, None);
        e.doc.sheets[0] = json!({"id":"sheet","rootTopic":{"id":"root","children":{"attached":[
            {"id":"a","title":"A","customWidth":312}, {"id":"b","title":"B","customWidth":487},
            {"id":"c","title":"C","customWidth":312}]}}});
        e.selected = "a".into();
        e.inspector_tab = 1;
        let ctx = egui::Context::default();
        for (other, shared) in [("c", true), ("b", false)] {
            e.selection = vec!["a".into(), other.into()];
            let _ = ctx.run(Default::default(), |ctx| { egui::CentralPanel::default().show(ctx, |ui| {
                e.canvas.show_with_selection(ui, &e.doc.sheets[0], &e.selected, &e.selection, &mut None, &e.doc);
            }); });
            let panel = ctx.run(Default::default(), |ctx| { egui::CentralPanel::default().show(ctx, |ui| e.format_sidebar(ui)); });
            let shows_width = panel.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text().contains("312")));
            assert_eq!(shows_width, shared, "selection a + {other}");
        }
        assert!(!e.dirty);
        let before = e.sheet().clone();
        let mut frame = |events| ctx.run(egui::RawInput { events, ..Default::default() }, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| e.format_sidebar(ui));
        });
        let pos = frame(vec![]).shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == "PX" => Some(t.pos + egui::vec2(-20., 6.)), _ => None,
        }).unwrap();
        for pressed in [true, false] {
            frame(vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton { pos, button:egui::PointerButton::Primary, pressed, modifiers:egui::Modifiers::NONE }]);
        }
        frame(vec![egui::Event::Paste("511.5".into())]);
        frame(vec![egui::Event::Paste("e2".into())]); // rejected, keep the valid draft
        frame(vec![egui::Event::Key { key:egui::Key::Enter, pressed:true, modifiers:egui::Modifiers::NONE, repeat:false, physical_key:None }]);
        let children = &e.root()["children"]["attached"];
        for i in [0,1] { assert_eq!(children[i]["customWidth"].as_f64(), Some(511.)); }
        assert_eq!(children[2]["customWidth"], 312);
        e.history(true);
        assert_eq!(e.sheet(), &before);
    }

    #[test]
    fn width_inspector_arrows_commit_before_leaving_the_field() {
        let mut e = Editor::new(None, None);
        e.inspector_tab = 1;
        let ctx = egui::Context::default();
        let frame = |ed: &mut Editor, events| ctx.run(egui::RawInput { events, ..Default::default() }, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| ed.format_sidebar(ui));
        });
        let pos = frame(&mut e, vec![]).shapes.into_iter().find_map(|s| match s.shape {
            egui::Shape::Text(t) if t.galley.text() == "PX" => Some(t.pos + egui::vec2(-20., 6.)), _ => None,
        }).unwrap();
        for pressed in [true, false] {
            frame(&mut e, vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }]);
        }
        let key = |key| egui::Event::Key { key, pressed:true, modifiers:egui::Modifiers::NONE, repeat:false, physical_key:None };
        frame(&mut e, vec![key(egui::Key::ArrowUp)]);
        assert!(e.node().get("customWidth").is_none());
        frame(&mut e, vec![egui::Event::Paste("012.9".into())]);
        frame(&mut e, vec![key(egui::Key::ArrowUp)]);
        assert_eq!(e.node()["customWidth"].as_f64(), Some(13.));
        frame(&mut e, vec![key(egui::Key::ArrowDown)]);
        assert_eq!(e.node()["customWidth"].as_f64(), Some(12.));
    }

    #[test]
    fn width_inspector_fit_handles_mixed_selection_and_undo() {
        let mut e = Editor::new(None, None);
        e.doc.sheets[0] = json!({"id":"sheet","rootTopic":{"id":"a","children":{"attached":[{"id":"b","customWidth":1200},{"id":"c","customWidth":235}]}}});
        e.selected = "a".into();
        e.selection = vec!["a".into(), "b".into()];
        e.inspector_tab = 1;
        let before = e.sheet().clone();
        let ctx = egui::Context::default();
        let frame = |e: &mut Editor, events| ctx.run(egui::RawInput { events, ..Default::default() }, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| e.format_sidebar(ui));
        });
        let pos = frame(&mut e, vec![]).shapes.into_iter().find_map(|s| match s.shape {
            egui::Shape::Text(t) if t.galley.text() == "适应" => Some(t.pos + t.galley.size()*0.5), _ => None,
        }).expect("Fit button");
        for pressed in [true, false] {
            frame(&mut e, vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton { pos, button:egui::PointerButton::Primary, pressed, modifiers:egui::Modifiers::NONE }]);
        }
        let children = &e.root()["children"]["attached"];
        assert!(children[0].get("customWidth").is_none());
        assert_eq!(children[1]["customWidth"], 235);
        e.history(true);
        assert_eq!(e.sheet(), &before);
    }

    #[test]
    fn width_inspector_commits_integer_pixels_and_layout_uses_wide_values() {
        let mut e = Editor::new(None, None);
        for (input, expected) in [(-2., 1.), (1200.5, 1201.)] {
            e.topic_width(Some(input));
            assert_eq!(e.node()["customWidth"].as_f64(), Some(expected));
        }
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| egui::CentralPanel::default().show(ctx, |ui| {
            e.canvas.show(ui, &e.doc.sheets[0], &e.selected, &mut None, &e.doc);
            assert_eq!(e.canvas.inspector_sample.as_ref().unwrap().1.width, 1201.);
        }).inner);
    }

    #[test]
    fn clicking_map_tab_and_palette_edits_sheet_then_undo_restores_it() {
        use egui::{pos2, vec2, Event, FullOutput, Modifiers, PointerButton, Pos2, RawInput, Rect};
        let ctx=egui::Context::default();
        let mut e=Editor::new(None,None);
        let before=e.sheet().clone(); e.inspector_tab=1;
        let frame=|ed:&mut Editor,events:Vec<Event>| ctx.run(RawInput{screen_rect:Some(Rect::from_min_size(pos2(0.,0.),vec2(268.,640.))),events,..Default::default()},|ctx|{
            egui::CentralPanel::default().show(ctx,|ui|ed.format_sidebar(ui));
        });
        let locate=|output:FullOutput,label:&str| output.shapes.into_iter().find_map(|item|match item.shape {
            egui::Shape::Text(t) if t.galley.text()==label=>Some(t.pos+t.galley.size()*0.5),_=>None,
        }).unwrap_or_else(||panic!("missing control: {label}"));
        let click=|e:&mut Editor,pos:Pos2|for pressed in [true,false]{frame(e,vec![Event::PointerMoved(pos),Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE}]);};
        let map=locate(frame(&mut e,vec![]),"画布");click(&mut e,map);
        assert_eq!(e.inspector_tab,0); assert!(!e.dirty);
        let caption=locate(frame(&mut e,vec![]),"配色方案");click(&mut e,caption+vec2(22.,25.));
        let palette=locate(frame(&mut e,vec![]),"柔和");click(&mut e,palette);
        assert_eq!(e.sheet()["style"]["properties"]["multi-line-colors"],palette_text(1));
        assert_eq!(e.canvas.palette,1);e.history(true);assert_eq!(e.sheet(),&before);
    }

    #[test]
    fn formatting_preserves_imported_properties_and_undo_boundaries() {
        let mut e = Editor::new(None, None);
        e.doc.sheets[0] = json!({"id":"sheet","style":{"id":"paper","properties":{"extension":"keep"}},"theme":{"global":{"id":"global","properties":{"fo:font-size":"15pt"}}},"rootTopic":{"id":"a","children":{"attached":[{"id":"b","customWidth":75,"style":{"id":"s","properties":{"line-width":"12pt","extension":"kept"}}},{"id":"c","foreign":12}]}}});
        e.selected = "b".into();
        e.selection = vec!["b".into(), "c".into()];
        let before = e.sheet().clone();
        e.topic_width(Some(220.));
        let children = &e.root()["children"]["attached"];
        assert_eq!(children[0]["customWidth"], 220.);
        assert_eq!(children[1]["customWidth"], 220.);
        assert_eq!(children[1]["foreign"], 12);
        e.history(true);
        assert_eq!(e.sheet(), &before);
        e.choose_palette(2);
        assert_eq!(e.sheet()["style"]["properties"]["multi-line-colors"], palette_text(2));
        assert_eq!(e.sheet()["style"]["id"], "paper");
        assert_eq!(e.sheet()["style"]["properties"]["extension"], "keep");
        assert!(e.map_property(MapTarget::Global, "line-width", "4pt"));
        assert_eq!(e.node()["style"], json!({"id":"s","properties":{"extension":"kept"}}));
        assert!(!e.map_property(MapTarget::Global, "line-width", "4pt"));
        assert_eq!(
            e.sheet()["theme"]["global"]["properties"],
            json!({"fo:font-size":"15pt","line-width":"4pt"})
        );
        e.history(true);
        e.history(true);
        assert_eq!(e.sheet(), &before);
    }

    #[test]
    fn structure_icons_paint_vector_shapes_for_all_layouts() {
        let ctx = egui::Context::default();
        crate::interface::style(&ctx);
        for &(_, class) in std::iter::once(&("跟随上级", "")).chain(crate::layouts::ALL.iter()) {
            let out = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    paint_structure_icon(ui.painter(), egui::Rect::from_min_size(egui::pos2(10., 10.), egui::vec2(28., 22.)), class, Color32::WHITE);
                });
            });
            assert!(out.shapes.len() >= 2, "expected vector icon shapes for {class}");
        }
    }
    #[test]
    fn the_branch_shape_button_paints_a_glyph_for_each_shape() {
        let ctx = egui::Context::default();
        let mut glyphs: Vec<(&str, Vec<String>)> = Vec::new();
        for (_, code) in BRANCHES {
            let out = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let _ = field_menu(ui, "分支形状", 72., "", code, BRANCHES);
                });
            });
            let mut glyph = Vec::new();
            for shape in &out.shapes {
                match &shape.shape {
                    egui::Shape::LineSegment { points, .. } => glyph.push(format!(
                        "L{:?}",
                        points.map(|p| (p.x.round() as i32, p.y.round() as i32))
                    )),
                    egui::Shape::Path(p) => glyph.push(format!(
                        "P{:?}",
                        p.points
                            .iter()
                            .map(|q| (q.x.round() as i32, q.y.round() as i32))
                            .collect::<Vec<_>>()
                    )),
                    egui::Shape::CubicBezier(b) => glyph.push(format!(
                        "C{:?}",
                        b.points.map(|p| (p.x.round() as i32, p.y.round() as i32))
                    )),
                    _ => {}
                }
            }
            assert!(!glyph.is_empty(), "no glyph painted for {code}");
            glyphs.push((code, glyph));
        }
        // Compare the painted glyph alone, so copying one shape's arm fails here.
        for (i, (code_a, glyph_a)) in glyphs.iter().enumerate() {
            for (code_b, glyph_b) in glyphs.iter().skip(i + 1) {
                assert_ne!(glyph_a, glyph_b, "{code_a} and {code_b} paint the same glyph");
            }
        }
    }
}
