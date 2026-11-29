use super::*;
use egui::{pos2, vec2, Align2, FontId, Rect, Response, Sense, Stroke};

const MAP_PALETTE_NAMES: [&str; 4] = ["经典", "柔和", "明快", "石墨"];
const MAP_LINE: Color32 = Color32::from_rgb(224, 227, 230);

fn map_caption(ui: &mut Ui, name: &str) {
    let col = if ui.visuals().dark_mode { Color32::from_rgb(176, 184, 198) } else { Color32::from_gray(116) };
    ui.label(RichText::new(name).size(11.).color(col));
}

fn map_popover(ui: &Ui, trigger: &Response, body: impl FnOnce(&mut Ui)) {
    let id = trigger.id.with("popover");
    if trigger.clicked() {
        ui.memory_mut(|m| m.toggle_popup(id));
    }
    let side = if ui.ctx().screen_rect().bottom() - trigger.rect.bottom() < 230. && trigger.rect.top() > 230. {
        egui::AboveOrBelow::Above
    } else {
        egui::AboveOrBelow::Below
    };
    egui::popup::popup_above_or_below_widget(
        ui,
        id,
        trigger,
        side,
        egui::popup::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.spacing_mut().item_spacing = vec2(5., 5.);
            body(ui);
        },
    );
}

fn map_switch(ui: &mut Ui, name: &str, on: bool) -> bool {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 19.), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), on, name));
    let p = ui.painter();
    p.text(
        r.left_center(),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(13.),
        ui.visuals().text_color(),
    );
    let track = Rect::from_center_size(r.right_center() - vec2(18., 0.), vec2(36., 16.));
    let dark = ui.visuals().dark_mode;
    p.rect(
        track,
        8.,
        if on {
            if dark { Color32::from_rgb(74, 134, 232) } else { color(0x373a3d) }
        } else if dark {
            Color32::from_rgb(68, 74, 86)
        } else {
            color(0xd8dcdd)
        },
        Stroke::new(
            0.8_f32,
            if response.has_focus() {
                color(0x298ace)
            } else if dark {
                Color32::from_rgb(88, 95, 110)
            } else if on {
                color(0x282a2c)
            } else {
                color(0xc5c9ca)
            },
        ),
        egui::StrokeKind::Inside,
    );
    let thumb = Rect::from_center_size(track.center() + vec2(if on { 6. } else { -6. }, 0.), vec2(21., 13.));
    p.rect_filled(thumb.translate(vec2(0., 0.7)), 7., Color32::from_black_alpha(24));
    p.rect_filled(thumb, 7., Color32::WHITE);
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

// Both theme pickers share the small painted preview from picture 3.
fn map_preview(ui: &mut Ui, name: &str, value: &str, colors: &[Color32], w: f32, tall: bool) -> Response {
    let (r, res) = ui.allocate_exact_size(vec2(w, if tall { 62. } else { 31. }), Sense::click());
    res.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, name));
    let dark = ui.visuals().dark_mode;
    let p = ui.painter();
    p.rect(
        r,
        if tall { 11. } else { 7. },
        if dark { Color32::from_rgb(44, 48, 56) } else { Color32::WHITE },
        Stroke::new(
            1_f32,
            if res.hovered() || res.has_focus() {
                if dark { Color32::from_rgb(106, 114, 130) } else { Color32::GRAY }
            } else if dark {
                Color32::from_rgb(64, 69, 80)
            } else {
                MAP_LINE
            },
        ),
        egui::StrokeKind::Inside,
    );
    let sw = Rect::from_center_size(
        pos2(r.left() + 51., r.center().y),
        vec2(86., if tall { 36. } else { 12. }),
    );
    if colors.is_empty() {
        p.rect_filled(sw, 2., if dark { Color32::from_rgb(56, 61, 72) } else { color(0xf2f2f2) });
        p.line_segment([sw.left_bottom(), sw.right_top()], Stroke::new(1_f32, if dark { Color32::from_rgb(92, 98, 112) } else { color(0xdddddd) }));
    } else {
        for (i, c) in colors.iter().enumerate() {
            let x = |j: usize| sw.left() + sw.width() * j as f32 / colors.len() as f32;
            p.rect_filled(
                Rect::from_min_max(pos2(x(i), sw.top()), pos2(x(i + 1), sw.bottom())),
                0.,
                *c,
            );
        }
    }
    p.with_clip_rect(r.intersect(Rect::from_min_max(r.min, r.max - vec2(22., 0.))))
        .text(
            pos2(sw.right() + 8., r.center().y),
            Align2::LEFT_CENTER,
            value,
            FontId::proportional(13.),
            if value == "无" {
                if dark { Color32::from_rgb(170, 178, 192) } else { Color32::GRAY }
            } else {
                ui.visuals().text_color()
            },
        );
    let c = r.right_center() - vec2(14., 0.);
    p.add(egui::Shape::line(
        vec![c - vec2(3.5, 1.5), c + vec2(0., 2.), c + vec2(3.5, -1.5)],
        Stroke::new(1_f32, ui.visuals().text_color()),
    ));
    res.on_hover_text(name)
}

fn map_select(ui: &mut Ui, label: &str, raw: &str, opts: &[(&str, &str)]) -> Option<String> {
    let mut result = None;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.;
        map_caption(ui, label);
        result = field_menu(
            ui,
            label,
            ui.available_width(),
            opts.iter().find(|o| o.1 == raw).map_or(raw, |o| o.0),
            raw,
            opts,
        );
    });
    result
}

fn map_swatch(ui: &mut Ui, label: &str, current: Color32) -> Option<String> {
    let mut result = None;
    ui.horizontal(|ui| {
        ui.label(label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let button = ui
                .add_sized(
                    [71., 24.],
                    egui::Button::new("")
                        .fill(current)
                        .stroke(Stroke::new(1_f32, MAP_LINE))
                        .corner_radius(7),
                )
                .on_hover_text(label);
            map_popover(ui, &button, |ui| {
                let id = button.id.with("draft");
                let mut c = ui.data(|d| d.get_temp::<Color32>(id)).unwrap_or(current);
                egui::color_picker::color_picker_color32(ui, &mut c, egui::color_picker::Alpha::Opaque);
                ui.data_mut(|d| d.insert_temp(id, c));
                if ui.button("应用").clicked() {
                    result = Some(format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b()));
                    ui.data_mut(|d| d.remove::<Color32>(id));
                    ui.memory_mut(|m| m.close_popup());
                }
            });
            if button.clicked() {
                ui.data_mut(|d| d.remove::<Color32>(button.id.with("draft")));
            }
        });
    });
    result
}

impl Editor {
    fn map_set_attr(&mut self, key: &str, value: Value) {
        if self.sheet()[key] == value {
            return;
        }
        self.mark();
        let sheet = &mut self.doc.sheets[self.index];
        if key == "topicNotesDisplay" {
            fn update_notes(topic: &mut Value, display: &Value) {
                if topic["notes"].is_object() {
                    topic["notesDisplay"] = display.clone();
                }
                if let Some(groups) = topic.get_mut("children").and_then(Value::as_object_mut) {
                    for group in ["attached", "detached", "summary", "callout"] {
                        if let Some(items) = groups.get_mut(group).and_then(Value::as_array_mut) {
                            for t in items {
                                update_notes(t, display);
                            }
                        }
                    }
                }
            }
            update_notes(&mut sheet["rootTopic"], &value);
        }
        if key == "topicPositioning" && value.is_null() {
            if let Some(kids) = sheet
                .pointer_mut("/rootTopic/children/attached")
                .and_then(Value::as_array_mut)
            {
                for topic in kids {
                    if let Some(o) = topic.as_object_mut() {
                        o.remove("position");
                    }
                }
            }
        }
        if value.is_null() {
            sheet.as_object_mut().unwrap().remove(key);
        } else {
            sheet[key] = value;
        }
    }

    fn map_root_style(&mut self, key: &str, value: &str) {
        if self.root()["style"]["properties"][key] == value {
            return;
        }
        let root = self.root();
        if !(root["style"].is_object() || root["style"].is_null())
            || !(root["style"]["properties"].is_object() || root["style"]["properties"].is_null())
        {
            return;
        }
        self.mark();
        let style = &mut self.root_mut()["style"];
        if style["id"].is_null() {
            style["id"] = document::topic("")["id"].clone();
        }
        style["properties"][key] = json!(value);
    }

    fn map_attr_switch(&mut self, ui: &mut Ui, label: &str, key: &str, on: Value, off: Value) {
        let active = self.sheet()[key] == on;
        if map_switch(ui, label, active) {
            self.map_set_attr(key, if active { off } else { on });
        }
    }

    pub(super) fn map_style_controls(&mut self, ui: &mut Ui) {
        let w = ui.available_width();
        let skeleton = self.sheet()["theme"]["skeletonThemeId"].as_str().unwrap_or("无");
        let name = match skeleton {
            "mindcraft.round" => "圆润",
            "mindcraft.rect" => "方正",
            s => s,
        };
        let preview = map_preview(
            ui,
            "风格",
            name,
            if skeleton == "无" {
                &[]
            } else {
                &[Color32::LIGHT_GRAY, Color32::GRAY]
            },
            w,
            true,
        );
        map_popover(ui, &preview, |ui| {
            for (name, id, shape) in [
                ("无", "", ""),
                ("圆润", "mindcraft.round", "org.xmind.topicShape.ellipserect"),
                ("方正", "mindcraft.rect", "org.xmind.topicShape.rect"),
            ] {
                if ui.button(name).clicked() {
                    self.map_skeleton(id, shape);
                    ui.memory_mut(|m| m.close_popup());
                }
            }
        });
        rule(ui);
        let raw = self.map_prop(MapTarget::Sheet, "multi-line-colors").to_owned();
        let rainbow = !raw.is_empty() && raw != "none";
        let scheme = self.map_prop(MapTarget::Sheet, "color-list").to_owned();
        let visible = if scheme.is_empty() { &raw } else { &scheme };
        let colors: Vec<_> = visible
            .split_whitespace()
            .filter_map(|s| Color32::from_hex(s).ok())
            .collect();
        let index = (0..4).find(|&n| visible.eq_ignore_ascii_case(&palette_text(n)));
        let palette_name = index.map_or(if colors.is_empty() { "无" } else { "自定义" }, |k| {
            MAP_PALETTE_NAMES[k]
        });
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.;
            map_caption(ui, "配色方案");
            ui.horizontal(|ui| {
                let preview = map_preview(
                    ui,
                    "配色方案",
                    palette_name,
                    &colors,
                    w - 38. - ui.spacing().item_spacing.x,
                    false,
                );
                map_popover(ui, &preview, |ui| {
                    if ui.selectable_label(colors.is_empty(), "无").clicked() {
                        self.map_scheme(None, "");
                        ui.memory_mut(|m| m.close_popup());
                    }
                    for (k, name) in MAP_PALETTE_NAMES.iter().enumerate() {
                        ui.horizontal(|ui| {
                            if ui.selectable_label(index == Some(k), *name).clicked() {
                                self.map_scheme(Some(k), &palette_text(k));
                                ui.memory_mut(|m| m.close_popup());
                            }
                            for n in PALETTES[k] {
                                let (r, _) = ui.allocate_exact_size(vec2(10., 10.), Sense::hover());
                                ui.painter().rect_filled(r, 2., color(n));
                            }
                        });
                    }
                });
                let add = ui
                    .add_sized([38., 31.], egui::Button::new(RichText::new("＋").size(19.)))
                    .on_hover_text("添加配色方案");
                map_popover(ui, &add, |ui| {
                    let id = add.id.with(("colors", text(self.sheet(), "id")));
                    let mut draft = ui.data(|d| d.get_temp::<[Color32; 4]>(id)).unwrap_or_else(|| {
                        std::array::from_fn(|i| colors.get(i).copied().unwrap_or(color(PALETTES[0][i])))
                    });
                    ui.label("自定义配色");
                    let mut selected = ui.data(|d| d.get_temp::<usize>(id.with("slot"))).unwrap_or(0);
                    ui.horizontal(|ui| {
                        for (i, c) in draft.iter().enumerate() {
                            if ui
                                .add_sized(
                                    [36., 22.],
                                    egui::Button::new("").fill(*c).stroke(Stroke::new(
                                        if i == selected { 2_f32 } else { 0.5 },
                                        Color32::DARK_GRAY,
                                    )),
                                )
                                .on_hover_text(format!("颜色 {}", i + 1))
                                .clicked()
                            {
                                selected = i;
                            }
                        }
                    });
                    ui.data_mut(|d| d.insert_temp(id.with("slot"), selected));
                    egui::color_picker::color_picker_color32(
                        ui,
                        &mut draft[selected],
                        egui::color_picker::Alpha::Opaque,
                    );
                    ui.data_mut(|d| d.insert_temp(id, draft));
                    if ui.button("应用配色").clicked() {
                        self.map_scheme(
                            None,
                            &draft
                                .map(|c| format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b()))
                                .join(" "),
                        );
                        ui.memory_mut(|m| m.close_popup());
                    }
                });
            });
        });
        rule(ui);
        if let Some(s) = map_swatch(
            ui,
            "背景颜色",
            Color32::from_hex(self.map_prop(MapTarget::Sheet, "svg:fill")).unwrap_or(Color32::WHITE),
        ) {
            self.map_property(MapTarget::Sheet, "svg:fill", &s);
        }
        rule(ui);
        for (label, key, opts) in [
            (
                "全局字体",
                "fo:font-family",
                &[("默认", ""), ("无衬线", "sans-serif"), ("等宽", "monospace")][..],
            ),
            (
                "分支线粗细",
                "line-width",
                &[
                    ("默认", ""),
                    ("细 · 1 pt", "1pt"),
                    ("标准 · 2 pt", "2pt"),
                    ("粗 · 4 pt", "4pt"),
                    ("特粗 · 8 pt", "8pt"),
                ][..],
            ),
        ] {
            if let Some(s) = map_select(ui, label, self.map_prop(MapTarget::Global, key), opts) {
                self.map_update_property(MapTarget::Global, key, &s);
            }
        }
        if map_switch(ui, "彩虹分支", rainbow) {
            if rainbow {
                self.map_property(MapTarget::Sheet, "multi-line-colors", "none");
            } else if !scheme.is_empty() && scheme != "none" {
                self.map_property(MapTarget::Sheet, "multi-line-colors", &scheme);
            } else {
                self.choose_palette(self.canvas.palette.min(3));
            }
        }
        if !rainbow {
            let value = text(&self.root()["style"]["properties"], "line-color");
            if let Some(c) = map_swatch(ui, "颜色", Color32::from_hex(value).unwrap_or(color(0x141414))) {
                self.map_root_style("line-color", &c);
            }
        }
        rule(ui);
        ui.label(RichText::new("导图样式").strong());
        let structure = text(self.root(), "structureClass");
        let balanced = structure.is_empty() || structure == "org.xmind.ui.map.clockwise";
        ui.add_enabled_ui(balanced || structure == "org.xmind.ui.map.unbalanced", |ui| {
            if map_switch(ui, "平衡导图", balanced) {
                self.mark();
                self.root_mut()["structureClass"] = json!(if balanced {
                    "org.xmind.ui.map.unbalanced"
                } else {
                    "org.xmind.ui.map.clockwise"
                });
                self.canvas.fit();
            }
        });
        self.map_attr_switch(
            ui,
            "紧凑型布局",
            "compactLayoutModeLevel",
            json!("Second"),
            json!("Third"),
        );
        rule(ui);
        ui.label(RichText::new("主题显示").strong());
        let uniform = self.root()["style"]["properties"]["alignment-by-level"] == "actived";
        if map_switch(ui, "统一同级主题长度", uniform) {
            self.map_root_style("alignment-by-level", if uniform { "inactived" } else { "actived" });
        }
        self.map_attr_switch(
            ui,
            "显示所有笔记",
            "topicNotesDisplay",
            json!("block"),
            json!("icon"),
        );
        self.map_attr_switch(
            ui,
            "自动着色自由主题",
            "floatingTopicAutoColor",
            json!("follow-color-theme"),
            Value::Null,
        );
        rule(ui);
        ui.label(RichText::new("联系").strong());
        self.map_attr_switch(
            ui,
            "线条颜色跟随主题",
            "relationshipAutoColor",
            json!("follow-target-topic"),
            Value::Null,
        );
        rule(ui);
        ui.label(RichText::new("高级选项").strong());
        self.map_attr_switch(
            ui,
            "分支自由布局",
            "topicPositioning",
            json!("free"),
            Value::Null,
        );
        self.map_attr_switch(
            ui,
            "灵活自由主题",
            "floatingTopicFlexible",
            json!(true),
            Value::Null,
        );
        self.map_attr_switch(ui, "主题层叠", "topicOverlapping", json!("overlap"), Value::Null);
        let mut tapered = self.map_prop(MapTarget::Sheet, "line-tapered") == "tapered";
        if map_switch(ui, "渐细分支", tapered) {
            tapered = !tapered;
            self.map_property(MapTarget::Sheet, "line-tapered", if tapered { "tapered" } else { "none" });
        }
        self.map_attr_switch(ui, "手绘风格", "mindcraftHandDrawn", json!(true), Value::Null);
        rule(ui);
        if let Some(s) = map_select(
            ui,
            "中日韩字体",
            self.map_prop(MapTarget::Sheet, "cjk-font-family"),
            &[("默认", ""), ("宋体", "Songti SC")],
        ) {
            self.map_update_property(MapTarget::Sheet, "cjk-font-family", &s);
        }
        let sys_fonts = system_fonts();
        if !sys_fonts.is_empty() {
            let cur_sys = self.sheet()["mindcraftSystemFont"].as_str().unwrap_or("").to_owned();
            let preview = if cur_sys.is_empty() { "系统默认" } else { cur_sys.as_str() };
            ui.horizontal(|ui| {
                ui.label("系统字体");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::ComboBox::from_id_salt("system-font-picker")
                        .width(126.)
                        .selected_text(preview)
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(cur_sys.is_empty(), "系统默认").clicked() {
                                self.map_set_attr("mindcraftSystemFont", Value::Null);
                                crate::interface::style(ui.ctx());
                            }
                            for (name, path) in sys_fonts {
                                if ui.selectable_label(cur_sys == *name, name.as_str()).clicked() {
                                    if apply_system_font(ui.ctx(), name, path) {
                                        self.map_set_attr("mindcraftSystemFont", json!(name));
                                    }
                                }
                            }
                        });
                });
            });
        }
        ui.label(
            RichText::new("中日韩字体，设置后将优化与西文字体混合排版的字体效果。")
                .size(10.5)
                .color(Color32::GRAY),
        );
        rule(ui);
        let custom = ui.add_sized([w, 25.], egui::Button::new(RichText::new("自定义风格").strong()));
        map_popover(ui, &custom, |ui| {
            if ui.button("保存当前风格").clicked() {
                self.map_set_attr("mindcraftSavedStyle", json!({"style":self.sheet()["style"],"theme":self.sheet()["theme"],"palette":self.sheet()["branchbookPalette"]}));
                ui.memory_mut(|m| m.close_popup());
            }
            let saved: Vec<_> = self
                .doc
                .sheets
                .iter()
                .filter_map(|s| {
                    s.get("mindcraftSavedStyle")
                        .filter(|v| v.is_object())
                        .map(|v| (text(s, "title").to_owned(), v.clone()))
                })
                .collect();
            for (name, v) in saved {
                if ui.button(format!("应用：{name}")).clicked() {
                    self.mark();
                    let sheet = &mut self.doc.sheets[self.index];
                    for (key, src) in [("theme", "theme"), ("style", "style"), ("branchbookPalette", "palette")] {
                        if v[src].is_null() {
                            sheet.as_object_mut().unwrap().remove(key);
                        } else {
                            sheet[key] = v[src].clone();
                        }
                    }
                    self.sync_settings();
                    ui.memory_mut(|m| m.close_popup());
                }
            }
        });
    }

    fn map_scheme(&mut self, k: Option<usize>, colors: &str) {
        let rainbow = if colors.is_empty() { "none" } else { colors };
        if self.map_prop(MapTarget::Sheet, "multi-line-colors") != rainbow {
            if let Some(k) = k {
                self.choose_palette(k);
            } else if !self.map_property(MapTarget::Sheet, "multi-line-colors", rainbow) {
                return;
            }
        } else if self.map_prop(MapTarget::Sheet, "color-list") == rainbow {
            return;
        } else {
            self.mark();
        }
        let sheet = &mut self.doc.sheets[self.index];
        if let Some(p) = sheet.pointer_mut("/style/properties").and_then(Value::as_object_mut) {
            p.insert("color-list".into(), json!(rainbow));
        }
        if k.is_none() {
            sheet.as_object_mut().unwrap().remove("branchbookPalette");
            self.canvas.palette = 0;
        }
    }

    fn map_update_property(&mut self, target: MapTarget, key: &str, value: &str) {
        if !value.is_empty() {
            self.map_property(target, key, value);
            return;
        }
        if self.map_prop(target, key).is_empty() {
            return;
        }
        if self.map_property(target, key, "inherited") {
            let s = &mut self.doc.sheets[self.index];
            let owner = match target {
                MapTarget::Sheet => &mut s["style"],
                MapTarget::Global => &mut s["theme"]["global"],
            };
            owner["properties"].as_object_mut().unwrap().remove(key);
        }
    }

    fn map_skeleton(&mut self, id: &str, shape: &str) {
        let theme = &self.sheet()["theme"];
        if theme["skeletonThemeId"].as_str().unwrap_or("") == id || !(theme.is_null() || theme.is_object()) {
            return;
        }
        let roles = ["centralTopic", "mainTopic", "subTopic", "floatingTopic"];
        if roles.iter().any(|r| {
            !(theme[r].is_object() || theme[r].is_null())
                || !(theme[r]["properties"].is_object() || theme[r]["properties"].is_null())
        }) {
            return;
        }
        self.mark();
        let theme = &mut self.doc.sheets[self.index]["theme"];
        if id.is_empty() {
            theme.as_object_mut().unwrap().remove("skeletonThemeId");
        } else {
            theme["skeletonThemeId"] = json!(id);
        }
        for r in roles {
            if shape.is_empty() {
                if let Some(p) = theme[r]["properties"].as_object_mut() {
                    p.remove("shape-class");
                }
            } else {
                if theme[r]["id"].is_null() {
                    theme[r]["id"] = document::topic("")["id"].clone();
                }
                theme[r]["properties"]["shape-class"] = json!(shape);
            }
        }
    }
}

fn system_fonts() -> &'static [(String, std::path::PathBuf)] {
    static FONTS: std::sync::OnceLock<Vec<(String, std::path::PathBuf)>> = std::sync::OnceLock::new();
    FONTS.get_or_init(|| {
        let mut out = Vec::new();
        let mut dirs = vec![
            std::path::PathBuf::from("/System/Library/Fonts"),
            std::path::PathBuf::from("/Library/Fonts"),
            std::path::PathBuf::from("/usr/share/fonts"),
            std::path::PathBuf::from("C:/Windows/Fonts"),
        ];
        if let Some(h) = std::env::var_os("HOME") {
            dirs.push(std::path::PathBuf::from(h).join("Library/Fonts"));
        }
        let mut seen = std::collections::BTreeSet::new();
        for dir in dirs {
            let Ok(entries) = std::fs::read_dir(dir) else { continue; };
            for entry in entries.flatten() {
                let p = entry.path();
                let Some(ext) = p.extension().and_then(|s| s.to_str()) else { continue; };
                if !matches!(ext.to_ascii_lowercase().as_str(), "ttf" | "otf") { continue; }
                let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else { continue; };
                if seen.insert(stem.to_owned()) {
                    out.push((stem.to_owned(), p));
                }
                if out.len() >= 48 { return out; }
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    })
}

fn apply_system_font(ctx: &egui::Context, name: &str, path: &std::path::Path) -> bool {
    let Ok(bytes) = std::fs::read(path) else { return false; };
    crate::interface::style(ctx);
    ctx.fonts(|_| {});
    let mut defs = egui::FontDefinitions::default();
    defs.font_data.insert(
        "icons".into(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!("../lucide.ttf"))),
    );
    defs.families.insert(egui::FontFamily::Name("lucide".into()), vec!["icons".into()]);
    defs.font_data.insert(name.to_owned(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
    if let Some(fam) = defs.families.get_mut(&egui::FontFamily::Proportional) {
        fam.insert(0, name.to_owned());
    }
    ctx.set_fonts(defs);
    true
}

#[cfg(test)]
mod map_inspector_tests {
    use super::*;

    #[test]
    fn note_switch_repaints_canvas_and_undo_restores_sheet() {
        let ctx = egui::Context::default();
        let mut ed = Editor::new(None, None);
        ed.root_mut()["notes"] = json!({"plain":{"content":"Inspector note proof"}});
        let before = ed.sheet().clone();
        let label = |out: &egui::FullOutput, text: &str| {
            out.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == text => Some(t.pos + t.galley.size() * 0.5),
                _ => None,
            })
        };
        let frame = |e: &mut Editor, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1024., 1500.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::SidePanel::right("inspector-test")
                        .exact_width(244.)
                        .show(ctx, |ui| e.map_style_controls(ui));
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let sheet = &e.doc.sheets[e.index];
                        e.canvas.show_with_selection(ui, sheet, "", &[], &mut None, &e.doc);
                    });
                },
            )
        };
        let initial = frame(&mut ed, vec![]);
        assert!(label(&initial, "Inspector note proof").is_none());
        let pos = label(&initial, "显示所有笔记").expect("note display control");
        for pressed in [true, false] {
            frame(
                &mut ed,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        pressed,
                        button: egui::PointerButton::Primary,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
        assert_eq!(ed.sheet()["topicNotesDisplay"], "block");
        assert_eq!(ed.root()["notesDisplay"], "block");
        assert!(label(&frame(&mut ed, vec![]), "Inspector note proof").is_some());
        ed.history(true);
        assert_eq!(ed.sheet(), &before);
        assert!(label(&frame(&mut ed, vec![]), "Inspector note proof").is_none());
    }
}
