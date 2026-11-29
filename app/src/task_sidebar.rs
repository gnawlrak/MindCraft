use super::*;
use egui::{ComboBox, RichText, Ui};
use time::{Date, Duration, OffsetDateTime, UtcOffset};

const PROVIDER: &str = "org.xmind.ui.task";
const DAY: i64 = 86_400_000;

fn task(n: &Value) -> Option<&Value> {
    n["extensions"]
        .as_array()?
        .iter()
        .find(|e| e["provider"] == PROVIDER)?
        .get("content")
}

fn local_day(ms: i64) -> Option<Date> {
    let utc = OffsetDateTime::from_unix_timestamp(ms.div_euclid(1000)).ok()?;
    Some(
        utc.to_offset(UtcOffset::local_offset_at(utc).unwrap_or(UtcOffset::UTC))
            .date(),
    )
}
fn day_start(day: Date) -> i64 {
    let noon = day.with_hms(12, 0, 0).unwrap().assume_utc();
    let approx = day
        .midnight()
        .assume_offset(UtcOffset::local_offset_at(noon).unwrap_or(UtcOffset::UTC));
    day.midnight()
        .assume_offset(UtcOffset::local_offset_at(approx).unwrap_or(approx.offset()))
        .unix_timestamp()
        * 1000
}

fn calendar(
    ui: &mut Ui,
    field: &str,
    value: Option<i64>,
    week_start: crate::settings::WeekStart,
    date_format: crate::settings::DateFormat,
) -> Option<Option<i64>> {
    let current = value.and_then(local_day);
    let now = OffsetDateTime::now_local()
        .unwrap_or_else(|_| OffsetDateTime::now_utc())
        .date();
    let id = ui.id().with(field);
    let mut month = ui
        .data(|d| d.get_temp::<Date>(id))
        .unwrap_or(current.unwrap_or(now))
        .replace_day(1)
        .unwrap();
    let mut answer = None;
    ui.menu_button(
        current
            .map(|d| date_format.format_date(d))
            .unwrap_or_else(|| "选择日期".into()),
        |ui| {
            ui.horizontal(|ui| {
                if ui.button("‹").on_hover_text("上个月").clicked() {
                    month = (month - Duration::days(1)).replace_day(1).unwrap();
                }
                ui.label(format!("{} 年 {} 月", month.year(), month.month() as u8));
                if ui.button("›").on_hover_text("下个月").clicked() {
                    month = (month + Duration::days(32)).replace_day(1).unwrap();
                }
            });
            egui::Grid::new(id.with("dates"))
                .spacing([2., 2.])
                .show(ui, |ui| {
                    let headers = match week_start {
                        crate::settings::WeekStart::Monday => ["一", "二", "三", "四", "五", "六", "日"],
                        crate::settings::WeekStart::Sunday => ["日", "一", "二", "三", "四", "五", "六"],
                    };
                    for h in headers {
                        ui.weak(h);
                    }
                    ui.end_row();
                    let first = match week_start {
                        crate::settings::WeekStart::Monday => month.weekday().number_days_from_monday() as i64,
                        crate::settings::WeekStart::Sunday => month.weekday().number_days_from_sunday() as i64,
                    };
                    for i in 0..42 {
                        let day = month + Duration::days(i - first);
                        if day.month() == month.month() {
                            if ui
                                .selectable_label(Some(day) == current, day.day().to_string())
                                .clicked()
                            {
                                answer = Some(Some(day_start(day)));
                                ui.close_menu();
                            }
                        } else {
                            ui.label("");
                        }
                        if i % 7 == 6 {
                            ui.end_row();
                            if day.month() != month.month() && day > month {
                                break;
                            }
                        }
                    }
                });
            if ui.button("清除日期").clicked() {
                answer = Some(None);
                ui.close_menu();
            }
        },
    );
    ui.data_mut(|d| d.insert_temp(id, month));
    answer
}

impl Editor {
    pub(crate) fn toggle_search(&mut self) {
        self.left = if self.left == LeftPanel::Search {
            LeftPanel::Closed
        } else {
            LeftPanel::Search
        };
    }
    pub(crate) fn open_task(&mut self) {
        self.left = LeftPanel::Task;
        if !self.selected.is_empty() && task(self.node()).is_none_or(|t| !t["progress"].is_number())
        {
            self.patch_task(json!({"progress":0}));
        }
    }
    fn patch_task(&mut self, fields: Value) {
        if self.selected.is_empty() {
            return;
        }
        let n = self.node();
        if n.get("extensions").is_some_and(|e| !e.is_array()) {
            self.message = "无法编辑这个主题的任务扩展".into();
            return;
        }
        let mut extensions = n["extensions"].as_array().cloned().unwrap_or_default();
        let i = extensions
            .iter()
            .position(|e| e["provider"] == PROVIDER)
            .unwrap_or_else(|| {
                extensions.push(json!({"provider":PROVIDER,"content":{}}));
                extensions.len() - 1
            });
        let Some(content) = extensions[i]["content"].as_object_mut() else {
            self.message = "无法读取原有任务内容".into();
            return;
        };
        for (k, v) in fields.as_object().into_iter().flatten() {
            content.insert(k.clone(), v.clone());
        }
        if ["start", "due"].iter().any(|key| fields.get(*key).is_some_and(Value::is_null)) {
            content.insert("start".into(), Value::Null);
            content.insert("due".into(), Value::Null);
        }
        let default_dur = (self.default_task_days.clamp(1, 365) as i64) * DAY;
        for (key, default) in [("progress", 0), ("duration", default_dur)] {
            if !content.get(key).is_some_and(Value::is_number) {
                content.insert(key.into(), json!(default));
            }
        }
        if n["extensions"].as_array() == Some(&extensions) {
            return;
        }
        self.mark();
        self.current_mut()["extensions"] = Value::Array(extensions);
    }
    fn remove_planned_task(&mut self) {
        if task(self.node()).is_some() {
            self.mark();
            self.current_mut()["extensions"]
                .as_array_mut()
                .unwrap()
                .retain(|e| e["provider"] != PROVIDER);
        }
    }
    pub(crate) fn task_sidebar(&mut self, ui: &mut Ui) {
        let title = text(self.node(), "title").to_owned();
        ui.label(RichText::new(title).strong().size(16.));
        ui.add_space(8.);
        let Some(t) = task(self.node())
            .cloned()
            .filter(|t| t["progress"].is_number())
        else {
            if ui.button("添加任务").clicked() {
                self.open_task();
            }
            return;
        };
        let mut patch = json!({});
        egui::Grid::new("planned-task-fields")
            .num_columns(2)
            .min_row_height(31.)
            .spacing([14., 6.])
            .show(ui, |ui| {
                ui.label("进度");
                ui.horizontal(|ui| {
                    let mut pct = (t["progress"].as_f64().unwrap_or(0.) * 100.).round() as i32;
                    if ui
                        .add(egui::DragValue::new(&mut pct).range(0..=100).suffix("%"))
                        .changed()
                    {
                        patch["progress"] = json!(pct as f64 / 100.);
                    }
                    ui.menu_button(
                        RichText::new("\u{e071}").font(egui::FontId::new(
                            12.,
                            egui::FontFamily::Name("lucide".into()),
                        )),
                        |ui| {
                            for n in [0, 25, 50, 75, 100] {
                                if ui.selectable_label(n == pct, format!("{n}%")).clicked() {
                                    patch["progress"] = json!(n as f64 / 100.);
                                    ui.close_menu();
                                }
                            }
                        },
                    );
                });
                ui.end_row();
                ui.label("优先级");
                let p = t["priority"].as_i64();
                ComboBox::from_id_salt("priority")
                    .width(85.)
                    .selected_text(p.map(|p| format!("P{p}")).unwrap_or_else(|| "无".into()))
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(p.is_none(), "无").clicked() {
                            patch["priority"] = Value::Null;
                        }
                        for n in 0..=9 {
                            if ui.selectable_label(Some(n) == p, format!("P{n}")).clicked() {
                                patch["priority"] = json!(n);
                            }
                        }
                    });
                ui.end_row();
                for (key, label) in [("start", "开始日期"), ("due", "截止日期")] {
                    ui.label(label);
                    if let Some(v) = calendar(ui, key, t[key].as_i64(), self.week_start, self.date_format) {
                        let days = (t["duration"].as_f64().unwrap_or(DAY as f64) / DAY as f64)
                            .clamp(1., 36500.) as i64;
                        if let Some(day) = v.and_then(local_day) {
                            let span = Duration::days(days - 1);
                            if key == "start" {
                                patch["due"] = json!(day_start(day.saturating_add(span)));
                            } else if !t["lockDuration"].as_bool().unwrap_or(true)
                                && t["start"]
                                    .as_i64()
                                    .and_then(local_day)
                                    .is_some_and(|d| d <= day)
                            {
                                patch["duration"] = json!(
                                    ((day - local_day(t["start"].as_i64().unwrap()).unwrap())
                                        .whole_days()
                                        + 1)
                                        * DAY
                                );
                            } else {
                                patch["start"] = json!(day_start(day.saturating_sub(span)));
                            }
                        }
                        patch[key] = json!(v);
                    }
                    ui.end_row();
                }
                ui.label("工期");
                let mut days =
                    (t["duration"].as_f64().unwrap_or(DAY as f64) / DAY as f64).max(1.) as i64;
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::DragValue::new(&mut days)
                                .range(1..=36500)
                                .suffix(" 天"),
                        )
                        .changed()
                    {
                        patch["duration"] = json!(days * DAY);
                        if let Some(start) = t["start"].as_i64().and_then(local_day) {
                            patch["due"] =
                                json!(day_start(start.saturating_add(Duration::days(days - 1))));
                        }
                    }
                    let mut lock = t["lockDuration"].as_bool().unwrap_or(true);
                    if ui.checkbox(&mut lock, "锁定").changed() {
                        patch["lockDuration"] = json!(lock);
                    }
                });
                ui.end_row();
            });
        if !patch.as_object().unwrap().is_empty() {
            self.patch_task(patch);
        }
        ui.separator();
        let mut names = t["assignees"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        let id = ui.id().with(("assignees", &self.selected));
        let mut draft = ui
            .data(|d| d.get_temp::<String>(id))
            .unwrap_or_else(|| names.clone());
        ui.label("负责人");
        let input = ui.add(egui::TextEdit::singleline(&mut draft).desired_width(f32::INFINITY));
        if input.changed() {
            ui.data_mut(|d| d.insert_temp(id, draft.clone()));
        }
        if input.lost_focus() {
            ui.data_mut(|d| d.remove::<String>(id));
            if names != draft {
                names = draft;
                self.patch_task(json!({"assignees":names.split([',','，']).map(str::trim).filter(|x|!x.is_empty()).collect::<Vec<_>>()}));
            }
        }
        if let Some(s) = t["creator"].as_str() {
            ui.label(format!("创建者　{s}"));
        }
        ui.add_space(16.);
        if ui.button("移除任务").clicked() {
            self.remove_planned_task();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clearing_either_task_date_clears_the_range_but_preserves_duration() {
        for key in ["due", "start"] {
            let mut e = Editor::new(None, None);
            e.patch_task(json!({"start":10 * DAY,"due":12 * DAY,"duration":3 * DAY}));
            let before = e.undo.len();
            e.patch_task(json!({(key):null}));
            let t = task(e.node()).unwrap();
            assert_eq!((&t["start"], &t["due"]), (&Value::Null, &Value::Null), "clear {key}");
            assert_eq!(t["duration"], 3 * DAY);
            assert_eq!(e.undo.len(), before + 1);
        }
    }

    #[test]
    fn task_edit_repairs_only_nonnumeric_defaults() {
        for (progress, duration, expected_progress, expected_duration) in [
            (json!(0.5), Value::Null, json!(0.5), DAY),
            (json!("0.5"), json!(3 * DAY), json!(0), 3 * DAY),
        ] {
            let mut e = Editor::new(None, None);
            e.current_mut()["extensions"] = json!([{"provider":PROVIDER,"content":{
                "progress":progress,"duration":duration,"custom":17}}]);
            e.patch_task(json!({"priority":1}));
            let t = task(e.node()).unwrap();
            assert_eq!(t["progress"], expected_progress);
            assert_eq!(t["duration"], expected_duration);
            assert_eq!(t["custom"], 17);
        }
    }

    #[test]
    fn calendar_round_trips_and_task_survives_workbook_save() {
        let day = Date::from_calendar_date(2026, time::Month::November, 1).unwrap();
        let ms = day_start(day);
        assert_eq!(local_day(ms), Some(day));
        let mut e = Editor::new(None, None);
        e.open_task();
        e.patch_task(json!({"start":ms,"due":ms,"priority":0}));
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!(
                "mindcraft-task-{}.xmind",
                document::topic("")["id"].as_str().unwrap()
            ));
        e.doc.save(&file).unwrap();
        let d = Document::open(&file).unwrap();
        assert_eq!(task(&d.sheets[0]["rootTopic"]), task(e.node()));
    }

    #[test]
    fn planned_task_is_independent_of_markers_and_preserves_extensions() {
        let mut e = Editor::new(None, None);
        let foreign = json!({"provider":"fixture","content":{"keep":42}});
        e.current_mut()["extensions"] = json!([foreign]);
        e.current_mut()["markers"] = json!([{"markerId":"task-half"}]);
        e.open_task();
        assert_eq!(task(e.node()).unwrap()["duration"], 86_400_000);
        assert_eq!(task(e.node()).unwrap()["progress"], 0);
        let depth = e.undo.len();
        e.open_task();
        assert_eq!(e.undo.len(), depth);
        e.patch_task(json!({"progress":0.75,"assignees":["Ada"]}));
        e.patch_task(json!({"duration":172_800_000}));
        assert_eq!(task(e.node()).unwrap()["assignees"], json!(["Ada"]));
        e.remove_planned_task();
        assert_eq!(e.node()["extensions"], json!([foreign]));
        assert_eq!(e.node()["markers"][0]["markerId"], "task-half");
        e.history(true);
        assert_eq!(task(e.node()).unwrap()["progress"], 0.75);
    }
}
