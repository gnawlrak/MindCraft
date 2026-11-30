use egui::{vec2, Align2, Button, FontId, Rect, Sense, Stroke, StrokeKind};

fn ti_ink(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode { Color32::from_rgb(236, 240, 246) } else { color(0x202328) }
}
fn ti_line(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode { Color32::from_rgb(56, 60, 70) } else { color(0xe2e5e8) }
}
fn ti_btn_fill(ui: &Ui, active: bool) -> Color32 {
    if ui.visuals().dark_mode {
        if active { Color32::from_rgb(66, 74, 90) } else { Color32::from_rgb(44, 48, 56) }
    } else if active {
        color(0xe2e4e6)
    } else {
        Color32::WHITE
    }
}

fn inspector_skin(ui: &mut Ui) {
    let dark = ui.visuals().dark_mode;
    let s = ui.style_mut();
    s.override_text_style = Some(egui::TextStyle::Body);
    s.text_styles
        .insert(egui::TextStyle::Body, FontId::proportional(13.));
    s.spacing.interact_size = vec2(20., 24.);
    s.spacing.button_padding = vec2(7., 2.);
    s.spacing.combo_width = 60.;
    s.spacing.scroll.floating_width = 5.;
    s.spacing.scroll.bar_width = 6.;
    s.spacing.scroll.dormant_handle_opacity = 0.42;
    s.spacing.scroll.foreground_color = true;
    s.visuals.override_text_color = Some(if dark { Color32::from_rgb(232, 236, 242) } else { color(0x202328) });
    for w in [
        &mut s.visuals.widgets.inactive,
        &mut s.visuals.widgets.hovered,
        &mut s.visuals.widgets.active,
    ] {
        w.corner_radius = 7.into();
        w.bg_stroke = Stroke::new(1_f32, if dark { Color32::from_rgb(62, 67, 78) } else { color(0xe2e5e9) });
    }
    if dark {
        s.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(44, 48, 56);
        s.visuals.widgets.inactive.bg_fill = Color32::from_rgb(44, 48, 56);
        s.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(54, 59, 69);
        s.visuals.widgets.active.weak_bg_fill = Color32::from_rgb(62, 68, 80);
    } else {
        s.visuals.widgets.inactive.weak_bg_fill = Color32::WHITE;
        s.visuals.widgets.inactive.bg_fill = Color32::WHITE;
        s.visuals.widgets.hovered.weak_bg_fill = color(0xf8fafb);
        s.visuals.widgets.active.weak_bg_fill = color(0xe8eaec);
    }
}

fn inspector_tabs(ui: &mut Ui, active: usize) -> usize {
    let dark = ui.visuals().dark_mode;
    let (track, _) = ui.allocate_exact_size(vec2(ui.available_width(), 33.), Sense::hover());
    ui.painter().rect_filled(track, 17., if dark { Color32::from_rgb(44, 48, 56) } else { color(0xe4e7eb) });
    let width = (track.width() - 8.) / 2.;
    let mut next = active;
    for (i, label) in ["样式", "画布"].iter().enumerate() {
        let r = Rect::from_min_size(
            track.min + vec2(4. + i as f32 * width, 4.),
            vec2(width, 25.),
        );
        let hit = ui.interact(r, ui.id().with(("inspector-tab", i)), Sense::click());
        hit.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, i == active, *label)
        });
        if i == active || hit.hovered() || hit.has_focus() {
            ui.painter().rect_filled(
                r,
                13.,
                if i == active {
                    if dark { Color32::from_rgb(64, 70, 82) } else { color(0xfafafb) }
                } else if dark {
                    Color32::from_rgb(52, 56, 66)
                } else {
                    color(0xeff0f2)
                },
            );
        }
        if i > 0 && i != active && i - 1 != active {
            ui.painter().vline(
                r.left(),
                r.center().y - 8. ..=r.center().y + 8.,
                Stroke::new(1_f32, if dark { Color32::from_rgb(68, 74, 86) } else { color(0xcdd1d5) }),
            );
        }
        let ink = if i == active {
            if dark { Color32::from_rgb(240, 243, 248) } else { color(0x181b20) }
        } else if dark {
            Color32::from_rgb(168, 175, 188)
        } else {
            color(0x484a4d)
        };
        let galley = ui
            .painter()
            .layout_no_wrap((*label).into(), FontId::proportional(13.), ink);
        crate::interface::paint_centered(ui.painter(), r.center(), galley, ink);
        if hit
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            next = i;
        }
    }
    next
}

fn field_menu(
    ui: &mut Ui,
    id: &str,
    w: f32,
    face: &str,
    current: &str,
    items: &[(&str, &str)],
) -> Option<String> {
    let mut result = None;
    let symbol = matches!(
        id,
        "主题形状" | "填充方式" | "边框线型" | "导图结构" | "分支形状"
    );
    let response = egui::ComboBox::from_id_salt(id)
        .width(w)
        .height(260.)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .selected_text(if symbol { "" } else { face })
        .icon(|ui, r, _, _, _| {
            let c = r.center();
            ui.painter().add(egui::Shape::line(
                vec![c + vec2(-3.5, -1.5), c + vec2(0., 2.), c + vec2(3.5, -1.5)],
                Stroke::new(1_f32, ti_ink(ui)),
            ));
        })
        .show_ui(ui, |ui| {
            for &(name, val) in items {
                if ui.selectable_label(current == val, name).clicked() {
                    result = Some(val.to_owned());
                    ui.memory_mut(|m|m.close_popup());
                }
            }
            if matches!(id,"字号" | "line-width" | "border-line-width") {
                ui.separator();
                let draft_id=ui.make_persistent_id(("exact-px",id,current));
                let mut px=ui.data(|d|d.get_temp::<f32>(draft_id)).unwrap_or_else(||{
                    current.strip_suffix("pt").and_then(|n|n.parse::<f32>().ok()).map(|n|n*4./3.)
                        .or_else(||current.trim_end_matches("px").parse::<f32>().ok()).unwrap_or(1.)
                });
                ui.horizontal(|ui|{
                    ui.add(egui::DragValue::new(&mut px).range(if id=="字号"{4. ..=160.}else{0. ..=64.}).speed(0.25).suffix(" px"));
                    if ui.small_button("应用").clicked(){result=Some(format!("{px}px"));ui.memory_mut(|m|m.close_popup());}
                });
                ui.data_mut(|d|d.insert_temp(draft_id,px));
            }
        })
        .response
        .on_hover_text(id);
    if symbol {
        let c = response.rect.center() - vec2(8., 0.);
        let p = ui.painter();
        let ink = ti_ink(ui);
        let st = Stroke::new(1.35_f32, ink);
        let box_ = Rect::from_center_size(c, vec2(15., 10.));
        match id {
            "填充方式" if current == "solid" => {
                p.rect_filled(box_, 2., ink);
            }
            "填充方式" => {
                p.line_segment([box_.left_bottom(), box_.right_top()], st);
            }
            "主题形状" if current.ends_with("ellipse") => {
                p.add(egui::epaint::EllipseShape::stroke(c, vec2(8., 5.), st));
            }
            "主题形状" if current.ends_with("diamond") => {
                p.add(egui::Shape::closed_line(
                    vec![
                        box_.center_top(),
                        box_.right_center(),
                        box_.center_bottom(),
                        box_.left_center(),
                    ],
                    st,
                ));
            }
            "分支形状" => {
                // The button shows the shape that is actually selected, so five options stay tellable apart.
                let (x0, x1) = (c.x - 9., c.x + 9.);
                let (up, down) = (c.y - 6., c.y + 6.);
                p.hline(x0..=c.x + 1., c.y, st);
                let bend = |from: egui::Pos2, to: egui::Pos2| {
                    p.add(egui::epaint::CubicBezierShape::from_points_stroke(
                        [from, from + vec2(4., 0.), to - vec2(4., 0.), to],
                        false,
                        Color32::TRANSPARENT,
                        st,
                    ));
                };
                match current.rsplit('.').next().unwrap_or("") {
                    "straight" => {
                        p.line_segment([c, egui::pos2(x1, up)], st);
                        p.line_segment([c, egui::pos2(x1, down)], st);
                    }
                    "elbow" => {
                        let xj = c.x + 3.;
                        p.line_segment([c, egui::pos2(xj, c.y)], st);
                        p.line_segment([egui::pos2(xj, up), egui::pos2(xj, down)], st);
                        p.line_segment([egui::pos2(xj, up), egui::pos2(x1, up)], st);
                        p.line_segment([egui::pos2(xj, down), egui::pos2(x1, down)], st);
                    }
                    "roundedElbow" => {
                        // Quarter turns, not an S: the corner leaves the spine and arrives vertical.
                        let xj = c.x + 3.;
                        for y in [up, down] {
                            let dir = if y < c.y { -1.0_f32 } else { 1.0 };
                            p.add(egui::epaint::CubicBezierShape::from_points_stroke(
                                [
                                    egui::pos2(xj - 3., c.y),
                                    egui::pos2(xj, c.y),
                                    egui::pos2(xj, y + dir * 3.),
                                    egui::pos2(xj, y),
                                ],
                                false,
                                Color32::TRANSPARENT,
                                st,
                            ));
                            p.line_segment([egui::pos2(xj, y), egui::pos2(x1, y)], st);
                        }
                    }
                    "bracket" => {
                        // A brace overhangs its two stubs, which is what tells it apart from a plain elbow.
                        let xj = c.x + 2.;
                        p.line_segment([egui::pos2(xj, up - 2.5), egui::pos2(xj, down + 2.5)], st);
                        p.line_segment([egui::pos2(xj, up), egui::pos2(x1, up)], st);
                        p.line_segment([egui::pos2(xj, down), egui::pos2(x1, down)], st);
                    }
                    _ => {
                        for y in [up, down] {
                            bend(c, egui::pos2(x1, y));
                        }
                    }
                }
            }
            "导图结构" => {
                p.hline(c.x - 8. ..=c.x, c.y, st);
                for dir in [-1., 1.] {
                    p.add(egui::Shape::line(
                        vec![c, c + vec2(3., dir * 4.), c + vec2(8., dir * 5.)],
                        st,
                    ));
                }
                p.rect_filled(Rect::from_center_size(c, vec2(9., 5.)), 1., ink);
            }
            _ => {
                p.rect_stroke(box_, 2., st, StrokeKind::Inside);
            }
        }
    }
    result
}

fn font_menu(ui: &mut Ui, id: &str, w: f32, current: &str, default_val: &str) -> Option<String> {
    let mut result = None;
    let face = crate::fonts::display_label(if current.is_empty() { default_val } else { current });
    egui::ComboBox::from_id_salt(id)
        .width(w)
        .height(320.)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .selected_text(face)
        .icon(|ui, r, _, _, _| {
            let c = r.center();
            ui.painter().add(egui::Shape::line(
                vec![c + vec2(-3.5, -1.5), c + vec2(0., 2.), c + vec2(3.5, -1.5)],
                Stroke::new(1_f32, ti_ink(ui)),
            ));
        })
        .show_ui(ui, |ui| {
            for &(name, val) in &[
                ("默认", default_val),
                ("无衬线", "sans-serif"),
                ("等宽", "monospace"),
            ] {
                let active = current == val || (val == default_val && current.is_empty());
                if ui.selectable_label(active, name).clicked() {
                    result = Some(val.to_owned());
                    ui.memory_mut(|m| m.close_popup());
                }
            }
            let list = crate::fonts::catalog();
            for group in ["中文字体", "无衬线", "衬线", "手写与展示", "等宽代码", "用户字体"] {
                let mut items = list.iter().filter(|e| e.group == group).peekable();
                if items.peek().is_none() {
                    continue;
                }
                ui.separator();
                ui.label(RichText::new(group).size(11.0).weak());
                for entry in items {
                    let active = current.eq_ignore_ascii_case(&entry.family)
                        || current.eq_ignore_ascii_case(&entry.label);
                    if ui.selectable_label(active, &entry.label).clicked() {
                        result = Some(entry.family.clone());
                        ui.memory_mut(|m| m.close_popup());
                    }
                }
            }
        });
    result
}

fn swatch(ui: &mut Ui, id: &str, w: f32, raw: &str, default: Color32) -> Option<String> {
    let mut c = if matches!(raw, "none" | "transparent") {
        Color32::TRANSPARENT
    } else {
        Color32::from_hex(raw).unwrap_or(default)
    };
    let r = ui
        .add_sized(
            [w, 24.],
            Button::new(if c.a() == 0 { "∕" } else { "" })
                .fill(if c.a() == 0 { Color32::WHITE } else { c })
                .stroke(Stroke::new(1_f32, color(0xdfe2e5))),
        )
        .on_hover_text(id);
    let popup = r.id.with(id);
    if r.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup));
    }
    let mut change = None;
    egui::popup_below_widget(
        ui,
        popup,
        &r,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            if egui::widgets::color_picker::color_picker_color32(
                ui,
                &mut c,
                egui::widgets::color_picker::Alpha::OnlyBlend,
            ) {
                let [r, g, b, a] = c.to_srgba_unmultiplied();
                change = Some(if a == 255 {
                    format!("#{r:02x}{g:02x}{b:02x}")
                } else {
                    format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
                });
            }
        },
    );
    change
}
fn rule(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 17.), Sense::hover());
    ui.painter().hline(
        r.x_range(),
        r.center().y,
        Stroke::new(1_f32, ti_line(ui)),
    );
}
fn disclosure(ui: &mut Ui, label: &str, tail: impl FnOnce(&mut Ui)) -> bool {
    let id = ui.make_persistent_id(("section-open", label));
    let mut open = ui.data(|d| d.get_temp(id)).unwrap_or(true);
    ui.horizontal(|ui| {
        let w = ui.available_width() - 80.;
        let r = ui.add_sized([w, 24.], Button::new("").frame(false));
        r.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::CollapsingHeader, true, label)
        });
        let x = r.rect.left_center();
        let s = if open {
            vec![x + vec2(1., -2.), x + vec2(8., -2.), x + vec2(4.5, 3.)]
        } else {
            vec![x + vec2(2., -4.), x + vec2(7., 0.), x + vec2(2., 4.)]
        };
        let ink = ti_ink(ui);
        ui.painter().add(egui::Shape::convex_polygon(
            s,
            ink,
            Stroke::NONE,
        ));
        ui.painter().text(
            x + vec2(15., 0.),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(14.),
            ink,
        );
        if r.clicked() {
            open = !open;
            ui.data_mut(|d| d.insert_temp(id, open));
        }
        tail(ui);
    });
    open
}
fn row_label(ui: &mut Ui, label: &str, w: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(w, 24.), Sense::hover());
    ui.painter().text(
        r.left_center(),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.),
        ti_ink(ui),
    );
}

fn paint_structure_icon(p: &egui::Painter, r: Rect, class: &str, ink: Color32) {
    let c = r.center();
    let st = Stroke::new(1.35_f32, ink);
    let pt = |x: f32, y: f32| egui::pos2(c.x + x, c.y + y);
    let line = |pts: &[(f32, f32)]| {
        p.add(egui::Shape::line(pts.iter().map(|&(x, y)| pt(x, y)).collect(), st));
    };
    let box_at = |cx: f32, cy: f32, w: f32, h: f32| {
        p.rect_stroke(
            Rect::from_center_size(pt(cx, cy), vec2(w, h)),
            1.6,
            st,
            StrokeKind::Inside,
        );
    };
    let cubic = |p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), p3: (f32, f32)| {
        p.add(egui::epaint::CubicBezierShape::from_points_stroke(
            [pt(p0.0, p0.1), pt(p1.0, p1.1), pt(p2.0, p2.1), pt(p3.0, p3.1)],
            false,
            Color32::TRANSPARENT,
            st,
        ));
    };

    match class {
        "" => {
            line(&[(-4., 5.), (-4., -2.), (5., -2.)]);
            line(&[(2., -5.), (5., -2.), (2., 1.)]);
            p.circle_filled(pt(-4., 5.), 1.5, ink);
        }
        "org.xmind.ui.map.clockwise" | "org.xmind.ui.map.unbalanced" => {
            box_at(0., 0., 7.5, 5.0);
            for sy in [-1.0_f32, 1.0_f32] {
                for sx in [-1.0_f32, 1.0_f32] {
                    cubic((sx * 3.8, sy * 1.0), (sx * 6.5, sy * 1.2), (sx * 6.5, sy * 4.8), (sx * 10.5, sy * 5.2));
                }
            }
            p.circle_filled(pt(-9.5, 0.), 1.1, ink);
            p.circle_filled(pt(9.5, 0.), 1.1, ink);
        }
        "org.xmind.ui.logic.right" | "org.xmind.ui.logic.left" => {
            let d = if class.ends_with(".left") { -1.0_f32 } else { 1.0_f32 };
            box_at(-d * 6.5, 0., 6.5, 4.8);
            line(&[(-d * 3.2, 0.), (d * 2.0, 0.)]);
            cubic((d * 2.0, 0.), (d * 2.0, -5.5), (d * 4.5, -5.5), (d * 9.5, -5.5));
            cubic((d * 2.0, 0.), (d * 2.0, 5.5), (d * 4.5, 5.5), (d * 9.5, 5.5));
            line(&[(d * 2.0, 0.), (d * 9.5, 0.)]);
        }
        "org.xmind.ui.brace.right" => {
            box_at(-6.5, 0., 6.5, 4.8);
            cubic((3.5, -6.5), (0.5, -6.5), (2.0, -1.0), (-0.8, 0.));
            cubic((3.5, 6.5), (0.5, 6.5), (2.0, 1.0), (-0.8, 0.));
            line(&[(3.5, -6.5), (8.5, -6.5)]);
            line(&[(3.5, 0.), (8.5, 0.)]);
            line(&[(3.5, 6.5), (8.5, 6.5)]);
        }
        "org.xmind.ui.org-chart.down" | "org.xmind.ui.org-chart.up" => {
            let d = if class.ends_with(".up") { -1.0_f32 } else { 1.0_f32 };
            box_at(0., -d * 4.8, 7.2, 4.5);
            line(&[(0., -d * 2.5), (0., d * 1.2)]);
            line(&[(-8.0, d * 1.2), (8.0, d * 1.2)]);
            line(&[(-8.0, d * 1.2), (-8.0, d * 6.2)]);
            line(&[(0., d * 1.2), (0., d * 6.2)]);
            line(&[(8.0, d * 1.2), (8.0, d * 6.2)]);
        }
        "org.xmind.ui.tree.right" | "org.xmind.ui.tree.left" => {
            let d = if class.ends_with(".left") { -1.0_f32 } else { 1.0_f32 };
            box_at(-d * 3.5, -4.8, 7.0, 4.4);
            line(&[(-d * 3.5, -2.5), (-d * 3.5, 5.5), (d * 6.5, 5.5)]);
            line(&[(-d * 3.5, 1.5), (d * 6.5, 1.5)]);
        }
        "org.xmind.ui.timeline.horizontal" => {
            box_at(-6.5, 0., 6.2, 4.6);
            line(&[(-3.4, 0.), (10.0, 0.)]);
            line(&[(1.0, 0.), (1.0, -4.5)]);
            line(&[(4.8, 0.), (4.8, 4.5)]);
            line(&[(8.5, 0.), (8.5, -4.5)]);
        }
        "org.xmind.ui.timeline.vertical" => {
            box_at(0., -5.2, 6.6, 4.2);
            line(&[(0., -3.1), (0., 6.8)]);
            line(&[(0., 0.), (-6.5, 0.)]);
            line(&[(0., 3.5), (6.5, 3.5)]);
            line(&[(0., 6.2), (-5.5, 6.2)]);
        }
        "org.xmind.ui.fishbone.leftHeaded" | "org.xmind.ui.fishbone.rightHeaded" => {
            let d = if class.ends_with(".rightHeaded") { -1.0_f32 } else { 1.0_f32 };
            box_at(-d * 6.5, 0., 6.0, 4.6);
            line(&[(-d * 3.5, 0.), (d * 10.0, 0.)]);
            line(&[(d * 2.5, 0.), (d * 5.2, -5.5)]);
            line(&[(d * 6.5, 0.), (d * 9.2, -5.5)]);
            line(&[(d * 2.5, 0.), (d * 5.2, 5.5)]);
            line(&[(d * 6.5, 0.), (d * 9.2, 5.5)]);
        }
        "org.xmind.ui.treetable.toptitle" => {
            box_at(0., 0., 18.0, 13.0);
            line(&[(-9.0, -2.0), (9.0, -2.0)]);
            line(&[(-1.5, -2.0), (-1.5, 6.5)]);
            line(&[(-1.5, 2.2), (9.0, 2.2)]);
        }
        "org.xmind.ui.matrix.row" => {
            box_at(0., 0., 18.0, 13.0);
            line(&[(-9.0, -2.2), (9.0, -2.2)]);
            line(&[(-9.0, 2.2), (9.0, 2.2)]);
            line(&[(-2.5, -6.5), (-2.5, 6.5)]);
        }
        _ => {
            box_at(0., 0., 14.0, 10.0);
        }
    }
}

fn structure_menu(
    ui: &mut Ui,
    id: &str,
    w: f32,
    compact: bool,
    current_label: &str,
    current_val: &str,
    options: &[(&str, &str)],
) -> Option<String> {
    let mut result = None;
    let dark = ui.visuals().dark_mode;
    let ink = ti_ink(ui);
    let line = ti_line(ui);
    let (r, mut resp) = ui.allocate_exact_size(vec2(w, 26.), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, format!("{id}: {current_label}")));
    let fill = if resp.is_pointer_button_down_on() {
        ti_btn_fill(ui, true)
    } else if resp.hovered() {
        if dark { Color32::from_rgb(54, 59, 69) } else { color(0xf8fafb) }
    } else {
        ti_btn_fill(ui, false)
    };
    ui.painter().rect(
        r,
        7.0,
        fill,
        Stroke::new(1_f32, if resp.has_focus() { ink } else { line }),
        StrokeKind::Inside,
    );
    if compact {
        let icon_r = Rect::from_min_max(r.min + vec2(4., 2.), r.max - vec2(16., 2.));
        paint_structure_icon(ui.painter(), icon_r, current_val, ink);
    } else {
        let icon_r = Rect::from_min_size(r.min + vec2(8., 3.), vec2(24., r.height() - 6.));
        paint_structure_icon(ui.painter(), icon_r, current_val, ink);
        let text_r = Rect::from_min_max(egui::pos2(icon_r.right() + 6., r.top()), egui::pos2(r.right() - 18., r.bottom()));
        let g = ui.painter().layout_no_wrap(current_label.to_owned(), FontId::proportional(13.), ink);
        ui.painter().with_clip_rect(text_r).galley(egui::pos2(text_r.left(), text_r.center().y - g.size().y * 0.5), g, ink);
    }
    let c = r.right_center() - vec2(10., 0.);
    ui.painter().add(egui::Shape::line(
        vec![c + vec2(-3.5, -1.5), c + vec2(0., 2.), c + vec2(3.5, -1.5)],
        Stroke::new(1_f32, ink),
    ));
    resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(id);

    let popup_id = resp.id.with(("structure-popup", id));
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }
    egui::popup::popup_above_or_below_widget(
        ui,
        popup_id,
        &resp,
        egui::AboveOrBelow::Below,
        egui::popup::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(212.);
            ui.spacing_mut().item_spacing = vec2(0., 2.);
            egui::ScrollArea::vertical().max_height(380.).show(ui, |ui| {
                for &(name, val) in options {
                    let active = current_val == val;
                    let (row_r, mut row_res) = ui.allocate_exact_size(vec2(204., 34.), Sense::click());
                    if active || row_res.hovered() || row_res.has_focus() {
                        let row_fill = if active {
                            if dark { Color32::from_rgb(66, 74, 90) } else { color(0xeaf1fc) }
                        } else if dark {
                            Color32::from_rgb(54, 59, 69)
                        } else {
                            color(0xf3f5f8)
                        };
                        ui.painter().rect_filled(row_r, 8., row_fill);
                    }
                    let icon_r = Rect::from_min_size(row_r.min + vec2(8., 5.), vec2(28., 24.));
                    paint_structure_icon(ui.painter(), icon_r, val, ink);
                    let g = ui.painter().layout_no_wrap(name.to_owned(), FontId::proportional(13.5), ink);
                    ui.painter().galley(egui::pos2(icon_r.right() + 8., row_r.center().y - g.size().y * 0.5), g, ink);
                    if active {
                        ui.painter().text(
                            row_r.right_center() - vec2(10., 0.),
                            Align2::CENTER_CENTER,
                            "✓",
                            FontId::proportional(13.),
                            if dark { Color32::from_rgb(110, 168, 254) } else { color(0x2b68bf) },
                        );
                    }
                    row_res.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, active, name));
                    row_res = row_res.on_hover_cursor(egui::CursorIcon::PointingHand);
                    if row_res.clicked() {
                        result = Some(val.to_owned());
                        ui.memory_mut(|m| m.close_popup());
                    }
                }
            });
        },
    );
    result
}
const THICK: &[(&str, &str)] = &[
    ("无", "0px"),
    ("极细", "1px"),
    ("细", "2px"),
    ("中", "4px"),
    ("粗", "6px"),
    ("加粗", "8px"),
];
pub(crate) const ENDPOINTS: &[(&str, &str)] = &[
    ("无", "org.xmind.arrowShape.none"),
    ("三角", "org.xmind.arrowShape.triangle"),
    ("圆点", "org.xmind.arrowShape.dot"),
    ("方块", "org.xmind.arrowShape.square"),
    ("菱形", "org.xmind.arrowShape.diamond"),
    ("竖杠", "org.xmind.arrowShape.bar"),
    ("空心圆", "org.xmind.arrowShape.circle"),
];
impl Editor {
    fn prop_menu(
        &mut self,
        ui: &mut Ui,
        id: &str,
        w: f32,
        key: &str,
        default: &str,
        face: Option<&str>,
        items: &[(&str, &str)],
    ) {
        let raw = self.selected_property(key);
        let cur = if raw.is_empty() { default } else { &raw };
        let face = face.unwrap_or_else(|| items.iter().find(|x| x.1 == cur).map_or(cur, |x| x.0));
        if let Some(next) = field_menu(ui, id, w, face, cur, items) {
            self.patch_property(key, json!(next));
        }
    }
    fn prop_swatch(&mut self, ui: &mut Ui, label: &str, key: &str, w: f32, fallback: Color32) {
        if let Some(c) = swatch(ui, label, w, &self.selected_property(key), fallback) {
            self.patch_property(key, json!(c));
        }
    }
    fn inspector_weight(&mut self, ui: &mut Ui, w: f32, key: &str, px: f32) {
        let equiv = format!("{}px", px.round());
        let name = THICK
            .iter()
            .find(|o| o.1 == equiv)
            .map_or_else(|| format!("{px:.1} px"), |o| o.0.to_owned());
        self.prop_menu(ui, key, w, key, &equiv, Some(&name), THICK);
    }
    fn topic_inspector(&mut self, ui: &mut Ui) {
        let s = self
            .canvas
            .inspector_sample
            .as_ref()
            .filter(|(id, _)| id == &self.selected)
            .map(|(_, s)| *s);
        let w = ui.available_width();
        let small = 72.;
        let left = w - small - 8.;
        let third = w - 2. * small - 16.;
        let open = disclosure(ui, "形状", |ui| {
            let shape = self.selected_property("shape-class");
            let face = match shape.rsplit('.').next().unwrap_or("") {
                "ellipse" => "◯",
                "diamond" => "◇",
                "hexagon" => "⬡",
                "underline" => "＿",
                _ => "▢",
            };
            self.prop_menu(
                ui,
                "主题形状",
                small,
                "shape-class",
                SHAPES[0].1,
                Some(face),
                SHAPES,
            );
        });
        if open {
            ui.horizontal(|ui| {
                row_label(ui, "填充", third);
                let c = s.map_or(color(0x3949ab), |s| s.fill);
                let filled = c.a() != 0;
                if let Some(v) = field_menu(
                    ui,
                    "填充方式",
                    small,
                    if filled { "▰" } else { "∕" },
                    if filled { "solid" } else { "none" },
                    &[("纯色", "solid"), ("无填充", "none")],
                ) {
                    if v == "none" {
                        self.patch_property("svg:fill", json!("transparent"));
                    } else if !filled {
                        self.fill("#3949ab");
                    }
                }
                self.prop_swatch(ui, "填充颜色", "svg:fill", small, c);
            });
            ui.horizontal(|ui| {
                row_label(ui, "边框", third);
                let pat = self.selected_property("border-line-pattern");
                self.prop_menu(
                    ui,
                    "边框线型",
                    small,
                    "border-line-pattern",
                    "solid",
                    Some(match pat.as_str() {
                        "dash" => "┄",
                        "dot" => "···",
                        "none" => "∕",
                        _ => "▢",
                    }),
                    PATTERNS,
                );
                self.prop_swatch(
                    ui,
                    "边框颜色",
                    "border-line-color",
                    small,
                    s.map_or(color(0x141414), |s| s.border.color),
                );
            });
            self.inspector_weight(ui, w, "border-line-width", s.map_or(2., |s| s.border.width));
            rule(ui);
            ui.horizontal(|ui| {
                row_label(ui, "宽度", third);
                let can_fit = self.selection.iter().filter_map(|id| self.path_to(id)).any(|p| {
                    at(self.root(), &p)["customWidth"].as_f64().is_some_and(|n| n != 0.)
                });
                let shared = s.map(|s| s.width).filter(|width| self.selection.iter()
                    .all(|id| self.canvas.inspector_widths.get(id) == Some(width)));
                let display = shared.map(|w| w.round().to_string()).unwrap_or_default();
                let id = ui.make_persistent_id(("custom-width", self.index, &self.selection));
                let mut draft = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| {
                    if can_fit { display.clone() } else { String::new() }
                });
                let prior = draft.clone();
                let mut steps = Vec::new();
                if ui.memory(|m| m.has_focus(id)) {
                    ui.input_mut(|i| i.events.retain(|event| match event {
                        egui::Event::Paste(s) => width_digits(s).is_some(),
                        egui::Event::Text(s) => s.bytes().all(|b| b.is_ascii_digit()),
                        egui::Event::Key { key, pressed: true, .. } if matches!(key, egui::Key::ArrowUp | egui::Key::ArrowDown) => {
                            steps.push(if *key == egui::Key::ArrowUp { 1. } else { -1. });
                            false
                        }
                        _ => true,
                    }));
                }
                let r = ui.add_sized([small - 24., 24.], egui::TextEdit::singleline(&mut draft)
                    .id(id).hint_text(if can_fit { "" } else { &display }));
                ui.add_sized([16., 24.], egui::Label::new("PX"));
                if r.changed() && !draft.is_empty() {
                    draft = width_digits(&draft).unwrap_or_else(|| prior.clone());
                }
                if draft != prior { ui.data_mut(|d| d.insert_temp(id, draft.clone())); }
                for step in steps {
                    if let Ok(n) = draft.parse::<f64>() {
                        let next = (n + step).max(0.);
                        self.topic_width(Some(next as f32));
                        draft = next.max(1.).to_string();
                        ui.data_mut(|d| d.insert_temp(id, draft.clone()));
                    }
                }
                if r.lost_focus() {
                    let edited = ui.data_mut(|d| d.remove_temp::<String>(id));
                    if !ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        if let Some(n) = edited.and_then(|s| s.trim().parse().ok()) { self.topic_width(Some(n)); }
                    }
                }
                ui.add_enabled_ui(can_fit, |ui| {
                    if ui.add_sized([small, 24.], Button::new("适应")).clicked() {
                        self.topic_width(None);
                    }
                });
            });
        }
        rule(ui);
        if disclosure(ui, "文本", |_| {}) {
            ui.horizontal(|ui| {
                let cur_font = self.selected_property("fo:font-family");
                let font_val = if cur_font.is_empty() { "NeverMind" } else { cur_font.as_str() };
                if let Some(choice) = font_menu(ui, "字体", left, font_val, "NeverMind") {
                    self.patch_property("fo:font-family", json!(choice));
                }
                let px = s.map_or(30., |s| s.font);
                let name = format!("{}", px.round());
                self.prop_menu(
                    ui,
                    "字号",
                    small,
                    "fo:font-size",
                    "30px",
                    Some(&name),
                    &[
                        ("12", "12px"),
                        ("14", "14px"),
                        ("16", "16px"),
                        ("18", "18px"),
                        ("20", "20px"),
                        ("24", "24px"),
                        ("30", "30px"),
                        ("36", "36px"),
                        ("48", "48px"),
                        ("60", "60px"),
                    ],
                );
            });
            let bold = s.is_some_and(|s| s.bold);
            ui.horizontal(|ui| {
                self.prop_menu(
                    ui,
                    "字重",
                    left,
                    "fo:font-weight",
                    if bold { "800" } else { "normal" },
                    None,
                    &[
                        ("Regular", "normal"),
                        ("Bold", "bold"),
                        ("ExtraBold", "800"),
                    ],
                );
                self.prop_swatch(
                    ui,
                    "文字颜色",
                    "fo:color",
                    small,
                    s.map_or(Color32::WHITE, |s| s.ink),
                );
            });
            let dec = self.selected_property("fo:text-decoration");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.;
                for (i, (label, caption, on)) in [
                    ("粗体", RichText::new("B").strong(), bold),
                    (
                        "斜体",
                        RichText::new("I").italics(),
                        self.selected_property("fo:font-style") == "italic",
                    ),
                    (
                        "删除线",
                        RichText::new("S").strikethrough(),
                        dec.contains("line-through"),
                    ),
                    (
                        "下划线",
                        RichText::new("U").underline(),
                        dec.contains("underline"),
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    if ui
                        .add_sized(
                            [w / 5., 25.],
                            Button::new(caption.size(16.)).fill(ti_btn_fill(ui, on)),
                        )
                        .on_hover_text(label)
                        .clicked()
                    {
                        match i {
                            0 => self.patch_property(
                                "fo:font-weight",
                                json!(if bold { "normal" } else { "bold" }),
                            ),
                            1 => self.format_key(egui::Key::I),
                            3 => self.format_key(egui::Key::U),
                            _ => {
                                self.patch_each_property("fo:text-decoration", |e, p| {
                                    let raw = e
                                        .effective_at(p, "fo:text-decoration")
                                        .and_then(Value::as_str)
                                        .unwrap_or("");
                                    let mut arr: Vec<_> = raw
                                        .split_whitespace()
                                        .filter(|s| !matches!(*s, "line-through" | "none"))
                                        .collect();
                                    if !on {
                                        arr.push("line-through");
                                    }
                                    Some(json!(if arr.is_empty() {
                                        "none".into()
                                    } else {
                                        arr.join(" ")
                                    }))
                                });
                            }
                        }
                    }
                }
                self.prop_menu(
                    ui,
                    "大小写",
                    w / 5.,
                    "fo:text-transform",
                    "manual",
                    Some("Tt"),
                    &[
                        ("原样", "manual"),
                        ("大写", "uppercase"),
                        ("小写", "lowercase"),
                    ],
                );
            });
            let align = self.selected_property("fo:text-align");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.;
                for (i, (label, key)) in
                    [("左对齐", "left"), ("居中", "center"), ("右对齐", "right")]
                        .into_iter()
                        .enumerate()
                {
                    let active = align == key || (align.is_empty() && i == 1);
                    let r = ui
                        .add_sized(
                            [w / 3., 25.],
                            Button::new("").fill(ti_btn_fill(ui, active)),
                        )
                        .on_hover_text(label);
                    let p = r.rect.center();
                    for (line, len) in [14., 10., 7.].into_iter().enumerate() {
                        let x = p.x + [-7., -len / 2., 7. - len][i];
                        let y = p.y - 3. + line as f32 * 3.;
                        ui.painter()
                            .hline(x..=x + len, y, Stroke::new(1.25_f32, ti_ink(ui)));
                    }
                    if r.clicked() {
                        self.patch_property("fo:text-align", json!(key));
                    }
                }
            });
            ui.add_space(4.);
            ui.horizontal(|ui| {
                ui.label(RichText::new("行内").size(11.5).weak());
                for (label, snippet) in [
                    ("高亮", " ==高亮=="),
                    ("加粗", " **加粗**"),
                    ("代码", " `代码`"),
                    ("红字", " {#D9464E|红字}"),
                ] {
                    if ui.small_button(label).clicked() {
                        self.mark();
                        let cur = super::text(self.node(), "title").to_owned();
                        self.current_mut()["title"] = json!(format!("{cur}{snippet}"));
                    }
                }
            });
        }
        rule(ui);
        let is_root = self.selected == super::root_id(self.sheet());
        let explicit = text(self.node(), "structureClass");
        let current_val = if !explicit.is_empty() {
            explicit
        } else if is_root {
            crate::layouts::LayoutKind::from_legacy(self.canvas.layout).class_name()
        } else {
            ""
        };
        let mut options: Vec<(&str, &str)> = Vec::with_capacity(crate::layouts::ALL.len() + 1);
        if !is_root {
            options.push(("跟随上级", ""));
        }
        options.extend_from_slice(crate::layouts::ALL);
        let current_label = options
            .iter()
            .find(|(_, v)| *v == current_val)
            .map(|(l, _)| *l)
            .unwrap_or("思维导图");
        let mut pick = None;
        let expanded = disclosure(ui, "结构", |ui| {
            pick = structure_menu(ui, "导图结构", small, true, current_label, current_val, &options);
        });
        if expanded {
            pick = structure_menu(ui, "分支结构", w, false, current_label, current_val, &options).or(pick);
        }
        if let Some(val) = pick {
            if val != current_val {
                self.set_structure(if val.is_empty() { None } else { Some(&val) });
            }
        }
        rule(ui);
        let open = disclosure(ui, "分支", |ui| {
            self.prop_menu(
                ui,
                "分支形状",
                small,
                "line-class",
                BRANCHES[0].1,
                Some("⌜"),
                BRANCHES,
            )
        });
        if open {
            ui.horizontal(|ui| {
                row_label(ui, "线条", left);
                row_label(ui, "终点", small);
            });
            ui.horizontal(|ui| {
                let pat = self.selected_property("line-pattern");
                self.prop_menu(
                    ui,
                    "线型",
                    left,
                    "line-pattern",
                    "solid",
                    Some(match pat.as_str() {
                        "dash" => "┄ ┄ ┄",
                        "longDash" => "─ ─ ─",
                        "dot" => "· · · ·",
                        "dashDot" => "┄ · ┄",
                        "none" => "∕",
                        _ => "────────",
                    }),
                    PATTERNS,
                );
                let end = self.selected_property("arrow-end-class");
                let end_face = match end.rsplit('.').next().unwrap_or("") {
                    "triangle" => "→",
                    "dot" => "•",
                    "square" => "■",
                    "diamond" => "◆",
                    "bar" => "▏",
                    "circle" => "○",
                    _ => "─",
                };
                self.prop_menu(
                    ui,
                    "终点",
                    small,
                    "arrow-end-class",
                    ENDPOINTS[0].1,
                    Some(end_face),
                    ENDPOINTS,
                );
            });
            self.inspector_weight(ui, w, "line-width", s.map_or(2., |s| s.line.width));
            let rainbow = self.map_prop(MapTarget::Sheet, "multi-line-colors");
            let mut enabled = !matches!(rainbow, "none" | "");
            ui.horizontal(|ui| {
                row_label(ui, "彩虹分支", w - 44.);
                if tiny_switch(ui, &mut enabled, "彩虹分支") {
                    if enabled {
                        self.choose_palette(self.canvas.palette.min(3));
                    } else {
                        self.map_property(MapTarget::Sheet, "multi-line-colors", "none");
                    }
                }
            });
            ui.horizontal(|ui| {
                row_label(ui, "颜色", left);
                self.prop_swatch(
                    ui,
                    "分支颜色",
                    "line-color",
                    small,
                    s.map_or(color(0x141414), |s| s.line.color),
                );
            });
        }
        if self.node()["image"]["src"].is_string() {
            rule(ui);
            ui.label(RichText::new("图片").strong());
            let old_w = self.node()["image"]["width"].as_f64().unwrap_or(120.) as f32;
            let old_h = self.node()["image"]["height"].as_f64().unwrap_or(90.) as f32;
            let mut img_w = old_w.clamp(40., 480.);
            ui.horizontal(|ui| {
                row_label(ui, "图片宽度", third);
                if ui.add(egui::Slider::new(&mut img_w, 40.0..=480.0).show_value(false)).changed() && (img_w - old_w).abs() > 0.5 {
                    let ratio = if old_w > 1. { old_h / old_w } else { 0.75 };
                    self.mark();
                    self.current_mut()["image"]["width"] = json!(img_w.round());
                    self.current_mut()["image"]["height"] = json!((img_w * ratio).round().max(24.));
                }
            });
            let cur_align = self.node()["image"]["align"].as_str().unwrap_or("top").to_owned();
            if let Some(next_align) = field_menu(
                ui, "图片位置", w,
                match cur_align.as_str() { "left" => "左侧", "right" => "右侧", "bottom" => "下方", _ => "上方" },
                &cur_align,
                &[("上方", "top"), ("左侧", "left"), ("右侧", "right"), ("下方", "bottom")],
            ) {
                self.mark();
                self.current_mut()["image"]["align"] = json!(next_align);
            }
            ui.horizontal(|ui| {
                if ui.button("更换图片…").clicked() { self.insert_local_image(); }
                if ui.button("移除图片").clicked() {
                    self.mark();
                    if let Some(obj) = self.current_mut().as_object_mut() { obj.remove("image"); }
                }
            });
        }
        rule(ui);
        ui.horizontal(|ui| {
            let bw = (w - 8.) * 0.5;
            if ui.add_sized([bw, 24.], Button::new("复制样式")).clicked() {
                self.style_clipboard = Some(self.node()["style"]["properties"].clone());
            }
            let has_clip = self.style_clipboard.is_some();
            if ui.add_enabled(has_clip, Button::new("粘贴样式").min_size(vec2(bw, 24.))).clicked() {
                if let Some(props) = self.style_clipboard.clone() {
                    self.set_properties(props);
                }
            }
        });
        if ui
            .add_sized([w, 25.], Button::new(RichText::new("重设样式").strong()))
            .clicked()
        {
            self.set_properties(Value::Null);
        }
    }
}
fn tiny_switch(ui: &mut Ui, v: &mut bool, label: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(36., 20.), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *v, label));
    let changed = resp.clicked();
    if changed {
        *v = !*v;
    }
    let track = Rect::from_center_size(r.center(), vec2(36., 16.));
    let dark = ui.visuals().dark_mode;
    let acc = crate::interface::ChromePalette::of(ui).acc;
    ui.painter().rect(
        track,
        8.,
        if *v {
            acc
        } else if dark {
            Color32::from_rgb(68, 74, 86)
        } else {
            color(0xd7dadb)
        },
        Stroke::new(1_f32, if *v { acc } else if dark { Color32::from_rgb(88, 95, 110) } else { color(0xc4c7c8) }),
        StrokeKind::Inside,
    );
    let c = track.center() + vec2(if *v { 7. } else { -7. }, 0.);
    ui.painter().rect_filled(
        Rect::from_center_size(c, vec2(20., 13.)),
        7.,
        Color32::WHITE,
    );
    changed
}
// The measure-input widget normalizes text before the width command receives a number.
fn width_digits(input: &str) -> Option<String> {
    let text = input.trim();
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    if whole.is_empty() || !whole.bytes().chain(fraction.bytes()).all(|b| b.is_ascii_digit()) {
        return None;
    }
    let value = text.parse::<f64>().ok()?.trunc();
    // Reject extreme values that would format in scientific notation.
    (value < 1e21).then(|| value.to_string())
}
