use crate::editor::text;
use eframe::egui::{self, Color32, FontId, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, Vec2};
use serde_json::Value;

const DAY_MS: i64 = 86_400_000;

#[derive(Clone, Debug)]
pub struct GanttRow {
    pub id: String,
    pub title: String,
    pub depth: usize,
    pub start_ms: i64,
    pub end_ms: i64,
    pub progress: f64,
    pub priority: Option<i64>,
    pub rolled_up: bool,
}

fn explicit_task(node: &Value) -> Option<(i64, i64, f64, Option<i64>)> {
    let content = node["extensions"]
        .as_array()?
        .iter()
        .find(|e| e["provider"] == "org.xmind.ui.task")?
        .get("content")?;
    let start = content["start"].as_i64()?;
    let dur = content["duration"].as_i64().unwrap_or(DAY_MS).max(DAY_MS);
    let end = content["due"].as_i64().unwrap_or(start + dur).max(start + DAY_MS);
    let prog = content["progress"].as_f64().unwrap_or(0.0).clamp(0.0, 1.0);
    let prio = content["priority"].as_i64();
    Some((start, end, prog, prio))
}

fn collect_node(node: &Value, depth: usize, out: &mut Vec<GanttRow>) -> Option<(i64, i64, f64, usize)> {
    let id = text(node, "id").to_owned();
    let title = {
        let t = text(node, "title");
        if t.is_empty() { "未命名主题".to_owned() } else { t.to_owned() }
    };
    let own = explicit_task(node);
    let insert_idx = out.len();
    let mut min_s = i64::MAX;
    let mut max_e = i64::MIN;
    let mut prog_sum = 0.0;
    let mut count = 0usize;

    if let Some(arr) = node["children"]["attached"].as_array() {
        for child in arr {
            if let Some((cs, ce, cp, cc)) = collect_node(child, depth + 1, out) {
                min_s = min_s.min(cs);
                max_e = max_e.max(ce);
                prog_sum += cp * cc as f64;
                count += cc;
            }
        }
    }

    if let Some((s, e, p, prio)) = own {
        let (fs, fe, fp, rolled) = if count > 0 {
            (s.min(min_s), e.max(max_e), (prog_sum / count as f64).clamp(0.0, 1.0), false)
        } else {
            (s, e, p, false)
        };
        out.insert(insert_idx, GanttRow {
            id, title, depth, start_ms: fs, end_ms: fe, progress: fp, priority: prio, rolled_up: rolled,
        });
        Some((fs, fe, fp, count.max(1)))
    } else if count > 0 {
        let fp = (prog_sum / count as f64).clamp(0.0, 1.0);
        out.insert(insert_idx, GanttRow {
            id, title, depth, start_ms: min_s, end_ms: max_e, progress: fp, priority: None, rolled_up: true,
        });
        Some((min_s, max_e, fp, count))
    } else {
        None
    }
}

pub fn collect_rows(sheet: &Value) -> Vec<GanttRow> {
    let mut rows = Vec::new();
    collect_node(&sheet["rootTopic"], 0, &mut rows);
    rows
}

pub(crate) fn format_gantt_day(unix_day: i64) -> String {
    if let Ok(dt) = time::OffsetDateTime::from_unix_timestamp(unix_day * DAY_MS / 1000) {
        format!("{:02}/{:02}", dt.month() as u8, dt.day())
    } else {
        format!("D{unix_day}")
    }
}

pub fn show(ui: &mut egui::Ui, sheet: &Value, selected: &str) -> Option<String> {
    let rows = collect_rows(sheet);
    if rows.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label(RichText::new("暂无计划任务，点击顶部「任务」为任意主题设置起止日期后即可查看甘特图").size(15.0).weak());
        });
        return None;
    }

    let min_day = rows.iter().map(|r| r.start_ms.div_euclid(DAY_MS)).min().unwrap_or(0);
    let max_day = rows.iter().map(|r| r.end_ms.div_euclid(DAY_MS)).max().unwrap_or(min_day + 7).max(min_day + 7);
    let total_days = (max_day - min_day + 2).clamp(7, 365) as f32;
    let day_w = 42.0_f32;
    let row_h = 30.0_f32;
    let left_w = 240.0_f32;
    let mut picked = None;

    ScrollArea::both().show(ui, |ui| {
        ui.add_space(12.0);
        let timeline_w = total_days * day_w;
        let total_w = (left_w + timeline_w).max(ui.available_width());
        let header_h = 28.0;
        let total_h = header_h + rows.len() as f32 * row_h + 24.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, total_h), Sense::hover());
        let p = ui.painter_at(rect);

        // Header
        p.rect_filled(Rect::from_min_size(rect.min, Vec2::new(total_w, header_h)), 0.0, ui.visuals().faint_bg_color);
        p.text(rect.min + Vec2::new(12.0, 14.0), egui::Align2::LEFT_CENTER, "任务", FontId::proportional(12.5), ui.visuals().text_color());
        for d in 0..(total_days as i64) {
            let x = rect.left() + left_w + d as f32 * day_w;
            p.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], Stroke::new(0.5_f32, ui.visuals().widgets.noninteractive.bg_stroke.color));
            p.text(Pos2::new(x + 4.0, rect.top() + 14.0), egui::Align2::LEFT_CENTER, format_gantt_day(min_day + d), FontId::proportional(10.5), ui.visuals().weak_text_color());
        }

        for (idx, row) in rows.iter().enumerate() {
            let y = rect.top() + header_h + idx as f32 * row_h;
            let row_rect = Rect::from_min_size(Pos2::new(rect.left(), y), Vec2::new(total_w, row_h));
            let res = ui.interact(row_rect, ui.id().with(("gantt-row", &row.id)), Sense::click());
            if row.id == selected || res.hovered() {
                p.rect_filled(row_rect, 0.0, ui.visuals().selection.bg_fill.gamma_multiply(0.5));
            }
            if res.clicked() {
                picked = Some(row.id.clone());
            }
            let indent = (row.depth.min(6) as f32) * 14.0;
            let label = if let Some(prio) = row.priority {
                format!("[P{prio}] {}", row.title)
            } else {
                row.title.clone()
            };
            let title_g = p.layout(label, FontId::proportional(12.5), ui.visuals().text_color(), (left_w - indent - 46.0).max(40.0));
            p.galley(Pos2::new(rect.left() + 10.0 + indent, y + (row_h - title_g.size().y) * 0.5), title_g, ui.visuals().text_color());

            let pct = format!("{:.0}%", row.progress * 100.0);
            p.text(Pos2::new(rect.left() + left_w - 8.0, y + row_h * 0.5), egui::Align2::RIGHT_CENTER, pct, FontId::proportional(11.0), ui.visuals().weak_text_color());

            let start_off = ((row.start_ms.div_euclid(DAY_MS) - min_day) as f32).max(0.0);
            let span_days = (((row.end_ms - row.start_ms) as f32) / DAY_MS as f32).max(1.0);
            let bar = Rect::from_min_size(
                Pos2::new(rect.left() + left_w + start_off * day_w + 2.0, y + 6.0),
                Vec2::new((span_days * day_w - 4.0).max(8.0), row_h - 12.0),
            );
            let bar_color = if row.rolled_up {
                Color32::from_rgb(120, 128, 144)
            } else {
                crate::interface::ChromePalette::of(ui).acc
            };
            p.rect_filled(bar, 4.0, bar_color.gamma_multiply(0.28));
            let prog_w = bar.width() * row.progress as f32;
            if prog_w > 0.5 {
                p.rect_filled(Rect::from_min_size(bar.min, Vec2::new(prog_w, bar.height())), 4.0, bar_color);
            }
        }
    });
    picked
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rolls_up_parent_dates_and_progress_from_child_tasks() {
        let sheet = json!({
            "rootTopic": {
                "id": "r", "title": "项目",
                "children": {"attached": [
                    {"id": "p1", "title": "阶段一", "children": {"attached": [
                        {"id": "t1", "title": "任务 A", "extensions": [{"provider": "org.xmind.ui.task", "content": {"start": 0, "due": DAY_MS * 2, "progress": 1.0}}]},
                        {"id": "t2", "title": "任务 B", "extensions": [{"provider": "org.xmind.ui.task", "content": {"start": DAY_MS, "due": DAY_MS * 4, "progress": 0.5}}]}
                    ]}}
                ]}
            }
        });
        let rows = collect_rows(&sheet);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].id, "r");
        assert!(rows[0].rolled_up);
        assert_eq!(rows[0].start_ms, 0);
        assert_eq!(rows[0].end_ms, DAY_MS * 4);
        assert!((rows[0].progress - 0.75).abs() < 0.01);
        assert_eq!(rows[1].id, "p1");
        assert!(rows[1].rolled_up);
    }

    #[test]
    fn formats_real_calendar_dates_for_gantt_axis() {
        let day = time::Date::from_calendar_date(2026, time::Month::November, 29)
            .unwrap()
            .midnight()
            .assume_utc()
            .unix_timestamp()
            / 86_400;
        assert_eq!(format_gantt_day(day), "11/29");
        assert_eq!(format_gantt_day(day + 2), "12/01");
    }
}
