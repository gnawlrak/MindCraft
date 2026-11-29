use crate::canvas::Action;
use crate::editor::{kids, text, Editor};
use eframe::egui::{self, vec2, Align2, FontId, RichText, ScrollArea, Sense, Ui};
use serde_json::Value;

struct OutlineRow {
    depth: usize,
    id: String,
    title: String,
    has_kids: bool,
    folded: bool,
    has_note: bool,
    has_link: bool,
    marker_count: usize,
    labels: String,
    index_in_parent: usize,
    sibling_count: usize,
}

fn collect(node: &Value, depth: usize, idx: usize, sibs: usize, out: &mut Vec<OutlineRow>) {
    let attached = kids(node, "attached");
    let folded = node["branch"] == "folded";
    let labels = node["labels"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "))
        .unwrap_or_default();
    out.push(OutlineRow {
        depth,
        id: text(node, "id").to_owned(),
        title: {
            let t = text(node, "title");
            if t.is_empty() { "未命名主题".to_owned() } else { t.to_owned() }
        },
        has_kids: !attached.is_empty(),
        folded,
        has_note: node.pointer("/notes/plain/content").and_then(Value::as_str).is_some_and(|s| !s.is_empty()),
        has_link: !text(node, "href").is_empty(),
        marker_count: node["markers"].as_array().map_or(0, Vec::len),
        labels,
        index_in_parent: idx,
        sibling_count: sibs,
    });
    if !folded {
        for (i, c) in attached.iter().enumerate() {
            collect(c, depth + 1, i, attached.len(), out);
        }
    }
}

pub fn show(ed: &mut Editor, ui: &mut Ui) {
    let mut rows = Vec::new();
    collect(&ed.sheet()["rootTopic"], 0, 0, 1, &mut rows);

    ScrollArea::vertical().show(ui, |ui| {
        let width = ui.available_width();
        ui.add_space(20.0);
        ui.horizontal(|ui| {
            ui.add_space((width * 0.08).min(90.0));
            ui.vertical(|ui| {
                for row in rows {
                    let is_selected = ed.selection.iter().any(|s| s == &row.id);
                    let is_editing = ed.edit.is_some() && ed.selected == row.id;
                    ui.horizontal(|ui| {
                        ui.add_space(row.depth.min(16) as f32 * 22.0);
                        if row.has_kids {
                            let arrow = if row.folded { "▸" } else { "▾" };
                            if ui.small_button(arrow).clicked() {
                                ed.apply(Action::Toggle(row.id.clone()));
                            }
                        } else if row.depth > 0 {
                            let (marker, _) = ui.allocate_exact_size(vec2(14.0, 16.0), Sense::hover());
                            ui.painter().circle_filled(marker.center(), 2.2, ui.visuals().weak_text_color());
                        } else {
                            ui.add_space(14.0);
                        }

                        if is_editing {
                            if let Some(buf) = ed.edit.as_mut() {
                                let te = ui.add(egui::TextEdit::singleline(buf).desired_width(280.0));
                                if te.lost_focus() {
                                    let val = buf.clone();
                                    ed.apply(Action::Commit(row.id.clone(), val));
                                }
                            }
                        } else {
                            let size = match row.depth { 0 => 22.0, 1 => 16.5, _ => 14.0 };
                            let r = ui.selectable_label(is_selected, RichText::new(&row.title).size(size));
                            if r.clicked() {
                                let m = ui.input(|i| i.modifiers);
                                ed.apply(if m.shift {
                                    Action::RangeSelect(row.id.clone())
                                } else if m.command || m.ctrl {
                                    Action::ToggleSelect(row.id.clone())
                                } else {
                                    Action::Select(row.id.clone())
                                });
                            }
                            if r.double_clicked() {
                                ed.pick(row.id.clone());
                                ed.start_edit();
                            }
                            if row.marker_count > 0 {
                                ui.label(RichText::new(format!("⚑{}", row.marker_count)).size(11.0).weak());
                            }
                            if row.has_note {
                                ui.label(RichText::new("📝").size(11.0));
                            }
                            if row.has_link {
                                ui.label(RichText::new("🔗").size(11.0));
                            }
                            if !row.labels.is_empty() {
                                ui.label(RichText::new(format!("[{}]", row.labels)).size(11.0).weak());
                            }
                            if is_selected && row.depth > 0 {
                                if row.index_in_parent > 0 && ui.small_button("↑").on_hover_text("上移").clicked() {
                                    ed.move_sibling_step(&row.id, -1);
                                }
                                if row.index_in_parent + 1 < row.sibling_count && ui.small_button("↓").on_hover_text("下移").clicked() {
                                    ed.move_sibling_step(&row.id, 1);
                                }
                                if row.depth > 1 && ui.small_button("←").on_hover_text("升级").clicked() {
                                    ed.outdent_topic(&row.id);
                                }
                                if row.index_in_parent > 0 && ui.small_button("→").on_hover_text("降级").clicked() {
                                    ed.indent_topic(&row.id);
                                }
                                if ui.small_button("+").on_hover_text("添加子主题").clicked() {
                                    ed.apply(Action::Child(row.id.clone()));
                                }
                                if ui.small_button("×").on_hover_text("删除").clicked() {
                                    ed.apply(Action::Delete(row.id.clone()));
                                }
                            } else if is_selected && row.depth == 0 {
                                if ui.small_button("+").on_hover_text("添加子主题").clicked() {
                                    ed.apply(Action::Child(row.id.clone()));
                                }
                            }
                        }
                    });
                }
            });
        });
        ui.add_space(24.0);
        let _ = (Align2::CENTER_CENTER, FontId::proportional(12.0));
    });
}
