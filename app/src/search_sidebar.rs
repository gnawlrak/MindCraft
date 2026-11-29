//! Search/navigation content for the left sidebar (child of `editor`).
use super::{at, kids, text, Editor, LeftPanel, GROUPS};
use eframe::egui::{self, RichText, Ui};
use serde_json::Value;
use std::{collections::BTreeMap, ops::Range};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    Topic,
    Notes,
    Tags,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Field {
    Topic,
    Note,
    Relationship,
    Boundary,
    Label,
    Link,
}
const FIELDS: [(Field, &str); 6] = [
    (Field::Topic, "主题"),
    (Field::Note, "笔记"),
    (Field::Relationship, "联系"),
    (Field::Boundary, "外框"),
    (Field::Label, "标签"),
    (Field::Link, "链接"),
];

fn icon(code: char) -> RichText {
    RichText::new(code.to_string()).font(egui::FontId::new(
        15.,
        egui::FontFamily::Name("lucide".into()),
    ))
}

#[derive(Clone)]
struct Options {
    replace: bool,
    file: bool,
    whole: bool,
    case: bool,
    filters: [bool; 6],
    replacement: String,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            replace: false,
            file: false,
            whole: false,
            case: false,
            filters: [true; 6],
            replacement: String::new(),
        }
    }
}

#[derive(Clone, Default)]
struct Sidebar {
    tab: Tab,
    topic: Options,
    notes: Options,
    selected: Option<(usize, String)>,
    folded: std::collections::HashSet<(usize, String)>,
    last_frame: Option<u64>,
    highlights: std::collections::BTreeSet<(usize, String)>,
    tag_sheet: String,
}

// Match literal text with optional ASCII word boundaries at word-like ends. Always
// return ranges in the original string, including when case conversion changes byte length.
fn matches(input: &str, query: &str, o: &Options) -> Vec<Range<usize>> {
    if query.is_empty() {
        return vec![];
    }
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let left = o.whole && query.starts_with(word);
    let right = o.whole && query.ends_with(word);
    let byte_compare = o.case || (input.is_ascii() && query.is_ascii());
    let mut out = Vec::new();
    let mut start = 0;
    while start < input.len() {
        let tail = &input[start..];
        let len = if byte_compare {
            tail.get(..query.len())
                .filter(|s| {
                    if o.case {
                        *s == query
                    } else {
                        s.eq_ignore_ascii_case(query)
                    }
                })
                .map(str::len)
        } else {
            let mut chars = tail.chars();
            let before = chars.as_str().len();
            query
                .chars()
                .all(|q| {
                    chars
                        .next()
                        .is_some_and(|c| c == q || c.to_lowercase().eq(q.to_lowercase()))
                })
                .then(|| before - chars.as_str().len())
        };
        if let Some(end) = len.map(|l| start + l) {
            if !(left && input[..start].ends_with(word) || right && input[end..].starts_with(word))
            {
                out.push(start..end);
                start = end;
                continue;
            }
        }
        start += tail.chars().next().unwrap().len_utf8();
    }
    out
}

#[derive(Clone)]
struct Row {
    sheet: usize,
    owner: String,
    path: String,
    field: Field,
    value: String,
    title: String,
    depth: usize,
    children: bool,
    spans: Vec<Range<usize>>,
}
impl Row {
    fn key(&self) -> (usize, String) {
        (self.sheet, self.path.clone())
    }
}

struct Collector<'a> {
    sheet: usize,
    query: &'a str,
    opt: &'a Options,
    tab: Tab,
    outline: bool,
    rows: Vec<Row>,
}
impl Collector<'_> {
    fn add(
        &mut self,
        field: Field,
        owner: &str,
        path: String,
        value: &str,
        title: &str,
        depth: usize,
        children: bool,
    ) {
        if self.tab == Tab::Notes && field != Field::Note {
            return;
        }
        if self.outline && matches!(field, Field::Relationship | Field::Boundary) {
            return;
        }
        let spans = if self.query.is_empty() {
            if !(self.tab == Tab::Notes && !value.is_empty()
                || self.tab == Tab::Topic && field == Field::Topic)
            {
                return;
            }
            vec![]
        } else {
            if self.tab == Tab::Topic && !self.opt.filters[field as usize] {
                return;
            }
            let spans = matches(value, self.query, self.opt);
            if spans.is_empty() {
                return;
            }
            spans
        };
        self.rows.push(Row {
            sheet: self.sheet,
            owner: owner.into(),
            path,
            field,
            value: value.into(),
            title: title.into(),
            depth,
            children,
            spans,
        });
    }
    fn topic(&mut self, n: &Value, path: &str, depth: usize) {
        let id = text(n, "id");
        let title = text(n, "title");
        let groups = &GROUPS[..if self.outline { 2 } else { GROUPS.len() }];
        self.add(
            Field::Topic,
            id,
            format!("{path}/title"),
            title,
            title,
            depth,
            groups.iter().any(|g| !kids(n, g).is_empty()),
        );
        if let Some(note) = n.pointer("/notes/plain/content").and_then(Value::as_str) {
            self.add(
                Field::Note,
                id,
                format!("{path}/notes/plain/content"),
                note,
                title,
                depth,
                false,
            );
        }
        if !self.query.is_empty() && self.tab == Tab::Topic {
            for (i, label) in n["labels"].as_array().into_iter().flatten().enumerate() {
                if let Some(s) = label.as_str() {
                    self.add(
                        Field::Label,
                        id,
                        format!("{path}/labels/{i}"),
                        s,
                        title,
                        depth,
                        false,
                    );
                }
            }
            let link = text(n, "href");
            if link.starts_with("http") {
                self.add(
                    Field::Link,
                    id,
                    format!("{path}/href"),
                    link,
                    title,
                    depth,
                    false,
                );
            }
            for (i, b) in n["boundaries"].as_array().into_iter().flatten().enumerate() {
                self.add(
                    Field::Boundary,
                    id,
                    format!("{path}/boundaries/{i}/title"),
                    text(b, "title"),
                    title,
                    depth,
                    false,
                );
            }
        }
        for g in groups {
            for (i, c) in kids(n, g).iter().enumerate() {
                self.topic(c, &format!("{path}/children/{g}/{i}"), depth + 1);
            }
        }
    }
}

impl Editor {
    fn search_rows(&self, tab: Tab, query: &str, opt: &Options) -> Vec<Row> {
        let mut rows = vec![];
        for (i, s) in self
            .doc
            .sheets
            .iter()
            .enumerate()
            .filter(|(i, _)| opt.file || *i == self.index)
        {
            let mut c = Collector {
                sheet: i,
                query,
                opt,
                tab,
                outline: self.outline,
                rows: vec![],
            };
            c.topic(&s["rootTopic"], "/rootTopic", 0);
            if !query.is_empty() && tab == Tab::Topic {
                for (j, r) in s["relationships"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .enumerate()
                {
                    c.add(
                        Field::Relationship,
                        text(r, "end1Id"),
                        format!("/relationships/{j}/title"),
                        text(r, "title"),
                        text(r, "title"),
                        0,
                        false,
                    );
                }
            }
            rows.extend(c.rows);
        }
        rows
    }

    fn search_open(&mut self, sheet: usize, id: &str) {
        if self.index != sheet {
            self.activate_sheet(sheet);
        }
        if let Some(scope) = self.scope.as_ref().and_then(|s| self.path_to(s)) {
            if self.path_to(id).is_some_and(|p| !p.starts_with(&scope)) {
                self.scope = None;
            }
        }
        self.rel = None;
        self.reveal(id.to_owned());
    }

    fn search_replace(&mut self, rows: &[Row], replacement: &str) {
        let mut marked = false;
        for r in rows {
            if r.spans.is_empty()
                || self
                    .doc
                    .sheets
                    .get(r.sheet)
                    .and_then(|s| s.pointer(&r.path))
                    .and_then(Value::as_str)
                    != Some(&r.value)
            {
                continue;
            }
            let mut new = r.value.clone();
            for span in r.spans.iter().rev() {
                new.replace_range(span.clone(), replacement);
            }
            if new == r.value {
                continue;
            }
            if !marked {
                self.mark();
                self.edit = None;
                marked = true;
            }
            let sheet = &mut self.doc.sheets[r.sheet];
            *sheet.pointer_mut(&r.path).unwrap() = Value::String(new);
            let stale = match r.field {
                Field::Topic => Some(("/title", "attributedTitle")),
                Field::Note => Some(("/plain/content", "html")),
                _ => None,
            };
            if let Some((suffix, key)) = stale {
                if let Some(obj) = r
                    .path
                    .strip_suffix(suffix)
                    .and_then(|p| sheet.pointer_mut(p))
                    .and_then(Value::as_object_mut)
                {
                    obj.remove(key);
                }
            }
        }
    }

    pub fn search_sidebar(&mut self, ui: &mut Ui) {
        let key = ui.make_persistent_id("navigation-content");
        let mut state = ui
            .data_mut(|d| d.get_temp::<Sidebar>(key))
            .unwrap_or_default();
        let frame = ui.ctx().cumulative_pass_nr();
        let mut focus = state.last_frame.is_none_or(|last| frame > last + 1);
        state.last_frame = Some(frame);
        if self.outline {
            state.tab = Tab::Topic;
        }
        ui.horizontal(|ui| {
            if !self.outline {
                for (tab, label) in [
                    (Tab::Topic, "大纲"),
                    (Tab::Notes, "笔记"),
                    (Tab::Tags, "标签"),
                ] {
                    if ui.selectable_label(state.tab == tab, label).clicked() {
                        state.tab = tab;
                        state.selected = None;
                        focus = true;
                    }
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .small_button(icon('\u{e1b1}'))
                    .on_hover_text("关闭")
                    .clicked()
                {
                    self.left = LeftPanel::Closed;
                }
            });
        });
        ui.horizontal(|ui| {
            if ui.checkbox(&mut self.filter_highlight, "画布高亮筛选").changed() && !self.filter_highlight {
                self.canvas.highlight_ids = None;
            }
            if !self.filter_highlight {
                self.canvas.highlight_ids = None;
            }
        });
        ui.add_space(5.);
        let tab = state.tab;
        if tab == Tab::Tags {
            self.search_tags(ui, &mut state);
        } else {
            let opt = if tab == Tab::Notes {
                &mut state.notes
            } else {
                &mut state.topic
            };
            let mut step = None;
            ui.horizontal(|ui| {
                let input = ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .hint_text(if tab == Tab::Notes {
                            "搜索笔记"
                        } else {
                            "查找"
                        })
                        .desired_width((ui.available_width() - 38.).max(40.)),
                );
                if focus {
                    input.request_focus();
                }
                if input.changed() {
                    state.selected = None;
                }
                if input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    step = Some(ui.input(|i| i.modifiers.shift));
                    input.request_focus();
                }
                ui.menu_button(icon('\u{e157}'), |ui| {
                    ui.radio_value(&mut opt.replace, false, "查找");
                    ui.radio_value(&mut opt.replace, true, "查找与替换");
                    ui.separator();
                    ui.radio_value(&mut opt.file, false, "当前画布");
                    ui.radio_value(&mut opt.file, true, "当前文件");
                    ui.separator();
                    ui.checkbox(&mut opt.whole, "精确匹配");
                    ui.checkbox(&mut opt.case, "区分大小写");
                    if tab == Tab::Topic {
                        ui.separator();
                        for (f, label) in FIELDS {
                            ui.add_enabled_ui(
                                !(self.outline
                                    && matches!(f, Field::Relationship | Field::Boundary)),
                                |ui| ui.checkbox(&mut opt.filters[f as usize], label),
                            );
                        }
                    }
                })
                .response
                .on_hover_text("查找选项");
            });
            let rows = self.search_rows(tab, &self.search, opt);
            let current = state
                .selected
                .as_ref()
                .and_then(|k| rows.iter().position(|r| r.sheet == k.0 && r.path == k.1));
            if let Some(back) = step.filter(|_| !rows.is_empty() && !self.search.is_empty()) {
                let idx = if back {
                    current
                        .unwrap_or(0)
                        .checked_sub(1)
                        .unwrap_or(rows.len() - 1)
                } else {
                    current.map_or(0, |i| (i + 1) % rows.len())
                };
                let row = &rows[idx];
                self.search_open(row.sheet, &row.owner);
                state.selected = Some(row.key());
            }
            if opt.replace {
                ui.add(
                    egui::TextEdit::singleline(&mut opt.replacement)
                        .hint_text("替换")
                        .desired_width(f32::INFINITY),
                );
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !self.search.is_empty() && current.is_some(),
                            egui::Button::new("替换"),
                        )
                        .clicked()
                    {
                        self.search_replace(
                            std::slice::from_ref(&rows[current.unwrap()]),
                            &opt.replacement,
                        );
                        state.selected = None;
                    }
                    if ui
                        .add_enabled(
                            !self.search.is_empty() && !rows.is_empty(),
                            egui::Button::new("全部替换"),
                        )
                        .clicked()
                    {
                        self.search_replace(&rows, &opt.replacement);
                        state.selected = None;
                    }
                });
            }
            ui.separator();
            if self.filter_highlight && !self.search.is_empty() {
                let mut set = std::collections::HashSet::new();
                for r in &rows {
                    if r.sheet == self.index {
                        set.insert(r.owner.clone());
                    }
                }
                self.canvas.highlight_ids = if set.is_empty() { None } else { Some(set) };
            }
            let tree = self.search.is_empty() && tab == Tab::Topic;
            egui::ScrollArea::vertical()
                .id_salt("search-results")
                .show(ui, |ui| {
                    let mut last_sheet = None;
                    let mut hidden = None;
                    if rows.is_empty() {
                        ui.weak(if self.search.is_empty() && tab == Tab::Notes {
                            "没有笔记"
                        } else {
                            "无匹配的结果。"
                        });
                    }
                    for row in &rows {
                        if last_sheet != Some(row.sheet) {
                            last_sheet = Some(row.sheet);
                            hidden = None;
                            if opt.file {
                                ui.strong(text(&self.doc.sheets[row.sheet], "title"));
                            }
                        }
                        if tree && hidden.is_some_and(|d| row.depth > d) {
                            continue;
                        }
                        hidden = None;
                        let foldkey = (row.sheet, row.owner.clone());
                        let chosen = state.selected.as_ref() == Some(&row.key())
                            || tree && row.sheet == self.index && row.owner == self.selected;
                        ui.horizontal(|ui| {
                            if tree {
                                ui.add_space((12. * row.depth as f32).min(72.));
                                if row.children {
                                    let folded = state.folded.contains(&foldkey);
                                    if ui.small_button(icon(if folded { '\u{e072}' } else { '\u{e071}' })).on_hover_text(if folded {"展开"} else {"折叠"}).clicked()
                                    {
                                        if folded {
                                            state.folded.remove(&foldkey);
                                        } else {
                                            state.folded.insert(foldkey.clone());
                                        }
                                    }
                                } else {
                                    ui.add_space(17.);
                                }
                            }
                            let mut job = egui::text::LayoutJob::default();
                            if row.field != Field::Topic {
                                job.append(
                                    &format!("{} · {}\n", FIELDS[row.field as usize].1, row.title),
                                    0.,
                                    egui::TextFormat {
                                        font_id: egui::FontId::proportional(12.),
                                        color: ui.visuals().weak_text_color(),
                                        ..Default::default()
                                    },
                                );
                            }
                            let normal = egui::TextFormat {
                                font_id: egui::FontId::proportional(14.),
                                color: ui.visuals().text_color(),
                                ..Default::default()
                            };
                            let mut end = 0;
                            for span in &row.spans {
                                job.append(&row.value[end..span.start], 0., normal.clone());
                                let dark = ui.visuals().dark_mode;
                                job.append(
                                    &row.value[span.clone()],
                                    0.,
                                    egui::TextFormat {
                                        background: if dark { egui::Color32::from_rgb(138, 102, 24) } else { egui::Color32::from_rgb(255, 230, 152) },
                                        color: if dark { egui::Color32::WHITE } else { egui::Color32::from_rgb(30, 32, 36) },
                                        ..normal.clone()
                                    },
                                );
                                end = span.end;
                            }
                            job.append(
                                if row.value.is_empty() {
                                    "（空主题）"
                                } else {
                                    &row.value[end..]
                                },
                                0.,
                                normal,
                            );
                            let response = ui.selectable_label(chosen, job);
                            if step.is_some() && chosen {
                                response.scroll_to_me(None);
                            }
                            if response.clicked() {
                                self.search_open(row.sheet, &row.owner);
                                state.selected = Some(row.key());
                            }
                        });
                        if tree && state.folded.contains(&foldkey) {
                            hidden = Some(row.depth);
                        }
                    }
                });
        }
        ui.data_mut(|d| d.insert_temp(key, state));
    }

    fn search_tags(&mut self, ui: &mut Ui, state: &mut Sidebar) {
        type Tags = BTreeMap<(usize, String), Vec<String>>;
        fn visit(n: &Value, out: &mut Tags) {
            let id = text(n, "id");
            for (group, values) in [(0, &n["markers"]), (1, &n["labels"])] {
                for v in values.as_array().into_iter().flatten() {
                    let tag = if group == 0 {
                        text(v, "markerId")
                    } else {
                        v.as_str().unwrap_or("")
                    };
                    if !tag.is_empty() {
                        let owners = out.entry((group, tag.into())).or_default();
                        if owners.last().is_none_or(|prev| prev != id) {
                            owners.push(id.into());
                        }
                    }
                }
            }
            for g in GROUPS {
                for c in kids(n, g) {
                    visit(c, out);
                }
            }
        }
        let mut tags = Tags::new();
        visit(self.root(), &mut tags);
        ui.separator();
        let sheet_id = text(self.sheet(), "id");
        if state.tag_sheet != sheet_id {
            state.tag_sheet = sheet_id.into();
            state.highlights.clear();
        }
        state.highlights.retain(|key| tags.contains_key(key));
        let mut changed = false;
        egui::ScrollArea::vertical()
            .id_salt("navigation-tags")
            .show(ui, |ui| {
                if tags.is_empty() {
                    ui.weak("无标记或标签。");
                }
                for (group, label) in ["标记", "标签"].into_iter().enumerate() {
                    if !tags.keys().any(|(g, _)| *g == group) {
                        continue;
                    }
                    egui::CollapsingHeader::new(RichText::new(label).strong())
                        .default_open(true)
                        .show(ui, |ui| {
                            for (key, ids) in tags.iter().filter(|((g, _), _)| *g == group) {
                                let mut on = state.highlights.contains(key);
                                if ui
                                    .checkbox(&mut on, format!("{}  ({})", key.1, ids.len()))
                                    .changed()
                                {
                                    if on {
                                        state.highlights.insert(key.clone());
                                    } else {
                                        state.highlights.remove(key);
                                    }
                                    changed = true;
                                }
                                if on {
                                    ui.indent((group, &key.1), |ui| {
                                        for id in ids {
                                            if let Some(p) = self.path_to(id) {
                                                let title = text(at(self.root(), &p), "title");
                                                if ui
                                                    .selectable_label(self.selected == *id, title)
                                                    .clicked()
                                                {
                                                    self.search_open(self.index, id);
                                                }
                                            }
                                        }
                                    });
                                }
                            }
                        });
                }
            });
        if changed {
            let mut seen = std::collections::HashSet::new();
            let owners: Vec<_> = state
                .highlights
                .iter()
                .flat_map(|k| tags[k].iter())
                .filter(|id| seen.insert((*id).clone()))
                .cloned()
                .collect();
            if let Some(first) = owners.first() {
                self.search_open(self.index, first);
                self.selection = owners;
            } else {
                self.selection = vec![self.selected.clone()];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn book() -> Editor {
        let mut e = Editor::new(None, None);
        e.doc.sheets = vec![
            json!({"id":"a","rootTopic":{"id":"r","title":"Catalog","branch":"folded","children":{"attached":[{"id":"h","title":"Cat cat","attributedTitle":[{}],"notes":{"plain":{"content":"Cat"}},"labels":["Cat"],"markers":[{"markerId":"priority-1"}]}]}}}),
            json!({"id":"b","rootTopic":{"id":"b1","title":"cat","unknown":41}}),
        ];
        e.activate_sheet(0);
        e
    }
    #[test]
    fn workbook_replace_is_one_undo_and_does_not_expand_hidden_matches() {
        let mut e = book();
        let original = e.doc.sheets.clone();
        let opt = Options {
            file: true,
            whole: true,
            ..Default::default()
        };
        let rows = e.search_rows(Tab::Topic, "cat", &opt);
        assert_eq!(rows.len(), 4);
        e.search_replace(&rows, "猫");
        let hidden = &e.root()["children"]["attached"][0];
        assert_eq!(hidden["title"], "猫 猫");
        assert!(hidden.get("attributedTitle").is_none());
        assert_eq!(
            hidden["markers"],
            original[0]["rootTopic"]["children"]["attached"][0]["markers"]
        );
        assert_eq!(e.root()["branch"], "folded");
        assert_eq!(
            e.doc.sheets[1]["rootTopic"],
            json!({"id":"b1","title":"猫","unknown":41})
        );
        e.history(true);
        assert_eq!(e.doc.sheets, original);
        assert!(!e.history_available(true));
    }
    #[test]
    fn result_navigation_reveals_real_owner_across_sheets() {
        let mut e = book();
        e.activate_sheet(1);
        let rows = e.search_rows(
            Tab::Notes,
            "cat",
            &Options {
                file: true,
                ..Default::default()
            },
        );
        assert_eq!(rows.len(), 1);
        let hit = &rows[0];
        e.search_open(hit.sheet, &hit.owner);
        assert_eq!(e.index, 0);
        assert_eq!(e.selected, "h");
        assert_eq!(e.canvas.center_on.as_deref(), Some("h"));
        assert!(e.root().get("branch").is_none());
    }
    #[test]
    fn literal_whole_words_case_and_single_result_replace() {
        let mut e = book();
        let opt = Options {
            case: true,
            whole: true,
            ..Default::default()
        };
        assert!(matches("pre_a.b aXb", "a.b", &opt).is_empty());
        assert_eq!(matches("界a.b!", "a.b", &opt), vec![3..6]);
        let rows = e.search_rows(Tab::Topic, "Cat", &opt);
        e.search_replace(&rows[..1], "Ship");
        let n = &e.root()["children"]["attached"][0];
        assert_eq!(n["title"], "Ship cat");
        assert_eq!(n["labels"][0], "Cat");
        assert_eq!(e.doc.sheets[1]["rootTopic"]["title"], "cat");
    }
}
