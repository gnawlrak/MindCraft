use crate::{
    canvas::{Action, Canvas},
    document::{self, Document},
};
use eframe::egui::{self, Key};
use serde_json::{json, Value};
use std::path::PathBuf;

#[path = "duplicate.rs"]
mod duplicate;
#[path = "zones.rs"]
pub(crate) mod zones;

pub fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}
pub fn root_id(v: &Value) -> String {
    text(&v["rootTopic"], "id").into()
}
#[cfg(test)]
mod tests {
    use super::*;
    fn key(k: Key, m: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: m,
        }
    }
    fn dispatch(e: &mut Editor, events: Vec<egui::Event>) -> Vec<egui::Event> {
        let ctx = egui::Context::default();
        let mut remaining = vec![];
        let _ = ctx.run(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                e.keys(ctx);
                remaining = ctx.input(|i| i.events.clone());
            },
        );
        remaining
    }
    fn title_frame(e: &mut Editor, ctx: &egui::Context, events: Vec<egui::Event>) -> egui::FullOutput {
        ctx.run(egui::RawInput { events, ..Default::default() }, |ctx| {
            e.keys(ctx);
            egui::CentralPanel::default().show(ctx, |ui| {
                for action in e.canvas.show(ui, &e.doc.sheets[e.index], &e.selected, &mut e.edit, &e.doc) {
                    e.apply(action);
                }
            });
        })
    }
    #[test]
    fn resize_summary_preserves_label_history_and_workbook() {
        let mut e=Editor::new(None,None);
        e.root_mut()["children"]=json!({"attached":[{"id":"a","title":"出发"},{"id":"b","title":"散步"},{"id":"c","title":"返程"}],"summary":[{"id":"s","title":"行程安排"}]});
        e.root_mut()["summaries"]=json!([{"id":"desc","topicId":"s","range":"(0,0)","extra":42}]);
        e.pick("s".into()); let before=e.snap();
        e.apply(Action::ResizeSummary("s".into(),0,2)); let after=e.snap();
        assert_eq!(e.root()["summaries"][0],json!({"id":"desc","topicId":"s","range":"(0,2)","extra":42}));
        assert_eq!(kids(e.root(),"summary")[0]["title"],"行程安排");
        e.apply(Action::ResizeSummary("s".into(),0,2));
        e.apply(Action::ResizeSummary("s".into(),0,9));
        e.history(true); assert_eq!(e.snap(),before);
        e.history(false); assert_eq!(e.snap(),after);
        let path=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/resized-summary.xmind");
        e.doc.save(&path).unwrap(); assert_eq!(Document::open(&path).unwrap().sheets[0]["rootTopic"],*e.root());
    }
    #[test]
    fn single_summary_wraps_selected_branch_and_repeat_preserves_label() {
        let mut e = Editor::new(None, None);
        e.root_mut()["children"] = json!({"attached":[{"id":"a"},{"id":"b","children":{"attached":[{"id":"c"}]}}]});
        e.pick("b".into());
        let before = e.snap();
        e.structure("summary");
        let entry = &e.root()["summaries"][0];
        assert_eq!(entry["range"], "(1,1)");
        assert_eq!(entry["topicId"], e.selected);
        let after = e.snap();
        e.structure("summary");
        assert_eq!(e.snap(), after);
        e.pick("b".into());
        let duplicate = e.snap();
        e.structure("summary");
        assert_eq!(e.snap(), duplicate);
        e.history(true);
        assert_eq!(e.snap(), before);
    }
    #[test]
    fn multi_summary_groups_only_selected_runs_and_restores_selection() {
        let mut e = Editor::new(None, None);
        e.root_mut()["title"] = json!("周末计划");
        e.root_mut()["structureClass"] = json!("org.xmind.ui.logic.right");
        e.root_mut()["children"] = json!({"attached":[{"id":"a","title":"出发","children":{"attached":[{"id":"inside","title":"集合"}]}},{"id":"b","title":"散步"},{"id":"gap","title":"午餐","children":{"attached":[{"id":"x","title":"餐厅"},{"id":"y","title":"订位"}]}},{"id":"d","title":"返程"}]});
        e.pick("b".into());
        for id in ["y", "d", "a", "inside", "x"] { e.apply(Action::ToggleSelect(id.into())); }
        let before = e.snap();
        e.structure("summary");
        let ranges = |n: &Value| kids(n, "summary").iter().enumerate().map(|(i,label)| {
            let entry = &n["summaries"][i];
            assert_eq!(entry["topicId"], label["id"]);
            text(entry,"range").to_owned()
        }).collect::<Vec<_>>();
        assert_eq!(ranges(e.root()), ["(0,1)", "(3,3)"]);
        assert_eq!(ranges(&kids(e.root(),"attached")[2]), ["(0,1)"]);
        assert!(ranges(&kids(e.root(),"attached")[0]).is_empty());
        assert_eq!(e.selection.len(), 3);
        for id in &e.selection { assert_eq!(e.path_to(id).unwrap().last().unwrap().0, "summary"); }
        let after = e.snap();
        e.structure("summary"); // A selection of summary labels must never remove the primary one.
        assert_eq!(e.snap(), after);
        e.history(true); assert_eq!(e.snap(), before);
        e.history(false); assert_eq!(e.snap(), after);
        e.pick("a".into()); e.toggle_selection("b".into());
        let existing = e.snap(); e.structure("summary"); assert_eq!(e.snap(), existing);
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/multi-summary-roundtrip.xmind");
        e.doc.save(&path).unwrap();
        assert_eq!(Document::open(&path).unwrap().sheets[0]["rootTopic"], *e.root());
    }
    #[test]
    fn mixed_font_sizes_step_individually_and_undo_together() {
        let mut e = Editor::new(None, None);
        e.root_mut()["children"] = json!({"attached":[{"id":"a"},{"id":"b","style":{"properties":{"fo:font-size":"59pt"}}}]});
        e.doc.sheets[0]["theme"]["mainTopic"]["properties"] = json!({"fo:font-size":"9pt"});
        e.pick("a".into());
        e.toggle_selection("b".into());
        let before = e.snap();
        let mods = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
        for (k, a, b) in [(Key::Period, "11pt", "60pt"), (Key::Comma, "8pt", "57pt")] {
            dispatch(&mut e, vec![key(k, mods)]);
            let topics = kids(e.root(), "attached");
            assert_eq!(topics[0]["style"]["properties"]["fo:font-size"], a);
            assert_eq!(topics[1]["style"]["properties"]["fo:font-size"], b);
            e.history(true);
            assert_eq!(e.snap(), before);
        }
    }
    #[test]
    fn multi_selection_preserves_folded_children_styles_and_undo() {
        let mut e = Editor::new(None,None);
        e.root_mut()["children"] = json!({"attached":[{"id":"a","branch":"folded","style":{"properties":{"svg:fill":"#abcdef"}},"children":{"attached":[{"id":"hidden"}]}},{"id":"b"},{"id":"c"}]});
        e.canvas.layout = 1;
        e.pick("a".into());
        dispatch(&mut e, vec![key(Key::ArrowDown,egui::Modifiers::SHIFT)]);
        assert_eq!(e.selection, ["a","b"]);
        assert!(!e.dirty);
        dispatch(&mut e, vec![key(Key::B,egui::Modifiers::COMMAND)]);
        assert_eq!(kids(e.root(),"attached")[0]["style"]["properties"],json!({"svg:fill":"#abcdef","fo:font-weight":"bold"}));
        assert_eq!(e.node()["style"]["properties"], json!({"fo:font-weight":"bold"}));
        let before=e.snap();
        dispatch(&mut e,vec![key(Key::Delete,egui::Modifiers::NONE)]);
        assert_eq!(kids(e.root(),"attached"), &[json!({"id":"c"})]);
        e.history(true);
        assert_eq!(e.snap(),before);
    }
    #[test]
    fn title_save_flushes_frame_and_releases_focus_for_next_edit() {
        use egui::{Event::Text, Modifiers};
        let ctx = egui::Context::default();
        let mut e = Editor::new(None, None);
        let path = std::env::temp_dir().join(format!("title-{}.xmind", e.selected));
        e.path = Some(path.clone());
        title_frame(&mut e, &ctx, vec![Text("first".into())]);
        title_frame(&mut e, &ctx, vec![Text("末".into()), key(Key::S, Modifiers::COMMAND)]);
        let saved = Document::open(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(saved.sheets[0]["rootTopic"]["title"], "first末");
        assert!(e.edit.is_none() && !e.dirty && !ctx.wants_keyboard_input());
        title_frame(&mut e, &ctx, vec![Text("first末".into()), Text("尾".into())]);
        title_frame(&mut e, &ctx, vec![Text("。".into())]);
        assert_eq!(e.edit.as_deref(), Some("first末尾。"));
    }
    #[test]
    fn title_ime_confirm_stays_in_edit_until_a_distinct_enter() {
        use egui::{Event::Ime, ImeEvent::*, Modifiers};
        let ctx = egui::Context::default();
        let mut e = Editor::new(None, None);
        let before = e.snap();
        title_frame(&mut e, &ctx, vec![key(Key::F2, Modifiers::NONE)]);
        title_frame(&mut e, &ctx, vec![Ime(Enabled), Ime(Preedit("ni".into()))]);
        title_frame(&mut e, &ctx, vec![key(Key::Enter, Modifiers::NONE)]);
        title_frame(&mut e, &ctx, vec![Ime(Commit("你".into())), Ime(Disabled)]);
        assert_eq!(e.snap(), before);
        assert_eq!(e.edit.as_deref(), Some("你"));
        let mut release = key(Key::Enter, Modifiers::NONE);
        if let egui::Event::Key { pressed, .. } = &mut release { *pressed = false; }
        title_frame(&mut e, &ctx, vec![release, key(Key::Enter, Modifiers::NONE)]);
        assert!(e.edit.is_none());
        assert_eq!(e.node()["title"], "你");
        title_frame(&mut e, &ctx, vec![key(Key::Enter, Modifiers::NONE)]); // held key repeats
        assert_eq!(kids(e.root(), "attached").len(), kids(&before.0[0]["rootTopic"], "attached").len());
    }
    #[test]
    fn title_canvas_accepts_committed_ime_from_selection() {
        use egui::{Event::Ime, ImeEvent::*, Modifiers};
        let ctx = egui::Context::default();
        let mut e = Editor::new(None, None);
        let before = e.snap();
        assert!(title_frame(&mut e, &ctx, vec![]).platform_output.ime.is_some());
        title_frame(&mut e, &ctx, vec![Ime(Enabled), Ime(Preedit("pin".into()))]);
        title_frame(&mut e, &ctx, vec![key(Key::Enter, Modifiers::NONE), Ime(Commit("拼".into())), Ime(Disabled)]);
        assert_eq!(e.snap(), before);
        assert_eq!(e.edit.as_deref(), Some("拼"));
    }
    #[test]
    fn title_save_waits_for_ime_commit() {
        use egui::{Event::Ime, ImeEvent::*, Modifiers};
        let ctx = egui::Context::default();
        let mut e = Editor::new(None, None);
        let path = std::env::temp_dir().join(format!("ime-{}.xmind", e.selected));
        e.path = Some(path.clone());
        title_frame(&mut e, &ctx, vec![key(Key::F2, Modifiers::NONE)]);
        title_frame(&mut e, &ctx, vec![Ime(Enabled), Ime(Preedit("hao".into())), key(Key::S, Modifiers::COMMAND)]);
        assert!(!path.exists());
        title_frame(&mut e, &ctx, vec![Ime(Commit("好".into())), key(Key::Enter, Modifiers::NONE), Ime(Disabled)]);
        let saved = Document::open(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(saved.sheets[0]["rootTopic"]["title"], "好");
        assert!(e.edit.is_none() && !ctx.wants_keyboard_input());
    }
    #[test]
    fn initiating_input_is_consumed_once() {
        let mut e = Editor::new(None, None);
        let none = egui::Modifiers::NONE;
        assert!(dispatch(&mut e, vec![egui::Event::Text("拼".into())]).is_empty());
        assert_eq!(e.edit.as_deref(), Some("拼"));
        e.edit = None;
        let title = text(e.node(), "title").to_owned();
        assert!(dispatch(
            &mut e,
            vec![key(Key::Space, none), egui::Event::Text(" ".into())]
        )
        .is_empty());
        assert_eq!(e.edit.as_deref(), Some(title.as_str()));
        e.edit = None;
        assert!(dispatch(&mut e, vec![key(Key::Enter, none)]).is_empty());
        assert!(e.edit.is_none());
        assert_eq!(text(e.node(),"title"),"分支主题 5");
        let parent=e.selected.clone();
        dispatch(&mut e,vec![key(Key::Tab,none),key(Key::Enter,none)]);
        assert_eq!(kids(at(e.root(),&e.path_to(&parent).unwrap()),"attached").len(),2);
        assert!(e.edit.is_none());
    }
    #[test]
    fn dragging_between_siblings_moves_the_whole_branch_and_is_one_undo() {
        let mut e = Editor::new(None, None);
        let first = kids(e.root(), "attached")[0].clone();
        let second = kids(e.root(), "attached")[1].clone();
        let id = text(&first, "id").to_owned();
        let anchor = text(&second, "id").to_owned();
        e.pick(id.clone());
        let before = e.snap();
        e.apply(Action::Beside(id.clone(), anchor.clone(), true));
        assert_eq!(&kids(e.root(), "attached")[0], &second);
        assert_eq!(&kids(e.root(), "attached")[1], &first);
        assert_eq!(e.selected, id);
        e.apply(Action::Beside(id.clone(), anchor, true));
        e.history(true);
        assert_eq!(e.snap(), before);
        assert!(!e.history_available(true));
        e.apply(Action::Detach(id.clone(), 193., -81.));
        assert_eq!(e.node()["children"], first["children"]);
        assert_eq!(e.node()["position"], json!({"x":193.0,"y":-81.0}));
        assert_eq!(e.path_to(&id).unwrap().last().unwrap().0, "detached");
        e.history(true);
        assert_eq!(e.snap(), before);
        dispatch(&mut e,vec![key(Key::ArrowDown,egui::Modifiers::ALT)]);
        assert_eq!(kids(e.root(), "attached")[1], first);
        e.history(true);
        assert_eq!(e.snap(),before);
        e.apply(Action::Move(id.clone(),193.,-81.));
        assert_eq!(e.path_to(&id).unwrap().last().unwrap().0,"attached");
        assert_eq!(e.node()["position"],json!({"x":193.0,"y":-81.0}));
        e.apply(Action::AutoPlace(id));
        assert_eq!(e.node(),&first);
    }
    #[test]
    fn hierarchy_guards_and_undo() {
        let mut e = Editor::new(None, None);
        let root = e.selected.clone();
        let child = text(&e.root()["children"]["attached"][0], "id").to_owned();
        let before = e.snap();
        e.insert(root.clone(), -1);
        e.insert(root, 2);
        e.apply(Action::Delete("absent".into()));
        e.apply(Action::Reparent(child.clone(), child));
        assert_eq!(e.snap(), before);
        assert!(!e.history_available(true));
        e.structure("summary");
        assert_eq!(e.snap(), before); // Root is not an attached child.
        let child = text(&e.root()["children"]["attached"][0], "id").to_owned();
        e.pick(child.clone());
        let before = e.snap();
        e.structure("summary");
        assert!(e.history_available(true));
        let original = e.sheet().clone();
        e.apply(Action::Delete(child));
        assert_eq!(&original, e.sheet());
        e.history(true);
        assert_eq!(e.snap(), before);
        e.history(false);
        assert_eq!(&original, e.sheet());
    }
    #[test]
    fn child_insertion_reveals_folded_branch_and_undo_restores_it() {
        let mut e = Editor::new(None, None);
        let parent = text(&kids(e.root(), "attached")[0], "id").to_owned();
        e.pick(parent.clone());
        e.fold(&parent, false);
        let before = e.snap();
        dispatch(&mut e, vec![key(Key::Tab, egui::Modifiers::NONE)]);
        let branch = &kids(e.root(), "attached")[0];
        assert!(branch.get("branch").is_none());
        assert_eq!(kids(branch, "attached").last().unwrap()["id"], e.selected);
        e.history(true);
        assert_eq!(e.snap(), before);
    }
    #[test]
    fn detached_sibling_is_positioned_below() {
        let mut e = Editor::new(None, None);
        e.apply(Action::Float(314., -80.));
        let old = e.selected.clone();
        e.root_mut()["children"]["detached"][0]["children"]["attached"] =
            json!([{"id":"low","title":"低处","position":{"x":550,"y":300}}]);
        e.edit = None;
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                e.canvas.show(ui, &e.doc.sheets[e.index], &e.selected, &mut e.edit, &e.doc);
            });
        });
        e.insert(old.clone(), -1);
        assert_ne!(old, e.selected);
        assert_eq!(e.node()["position"]["x"], 314.);
        assert!(e.node()["position"]["y"].as_f64().unwrap() > 305.);
        e.history(true);
        assert_eq!(e.selected, old);
        assert_eq!(e.node()["position"], json!({"x":314.,"y":-80.}));
    }
    #[test]
    fn sheet_keys_wrap_without_editing_the_workbook() {
        let mut e = Editor::new(None, None);
        let m = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
        let child = text(&kids(e.root(), "attached")[0], "id").to_owned();
        e.pick(child.clone());
        dispatch(&mut e, vec![key(Key::CloseBracket, m)]);
        assert_eq!(e.selected, child);
        e.doc.sheets.extend([document::sheet("二"), document::sheet("三")]);
        dispatch(&mut e, vec![key(Key::OpenBracket, m)]);
        assert_eq!(e.index, 2);
        dispatch(&mut e, vec![key(Key::CloseCurlyBracket, m)]);
        assert_eq!(e.index, 0);
        dispatch(&mut e, vec![key(Key::CloseBracket, m)]);
        assert_eq!(e.index, 1);
        assert_eq!(e.selected, root_id(e.sheet()));
        assert!(!e.dirty && !e.history_available(true));
    }
    #[test]
    fn level_shortcut_limits_changes_to_the_selected_attached_subtree() {
        let mut e = Editor::new(None, None);
        e.root_mut()["children"] = json!({"attached":[{"id":"start","branch":"folded","children":{
            "attached":[{"id":"one","children":{"attached":[{"id":"two","branch":"folded"}]}}],
            "detached":[{"id":"free","branch":"folded"}]}},{"id":"other"}]});
        e.pick("start".into());
        let before = e.root().clone();
        let mods = egui::Modifiers::COMMAND | egui::Modifiers::ALT;
        dispatch(&mut e, vec![key(Key::Num1, mods)]);
        assert!(e.node().get("branch").is_none());
        let child = &e.node()["children"]["attached"][0];
        assert_eq!(child["branch"], "folded");
        assert_eq!(child["children"]["attached"][0]["branch"], "folded");
        dispatch(&mut e, vec![key(Key::Num1, mods), key(Key::Num9, mods)]);
        assert!(e.node()["children"]["attached"][0].get("branch").is_none());
        assert_eq!(e.node()["children"]["detached"][0]["branch"], "folded");
        assert_eq!(e.root()["children"]["attached"][1], before["children"]["attached"][1]);
        e.history(true);
        e.history(true);
        assert_eq!(e.root(), &before);
        assert!(!e.history_available(true));
    }
    #[test]
    fn level_shortcut_respects_selection_order_and_undo() {
        for descendant_last in [true, false] {
            let mut e = Editor::new(None, None);
            e.root_mut()["children"] = json!({"attached":[
                {"id":"a","branch":"folded","children":{"attached":[
                    {"id":"b","children":{"attached":[{"id":"c"}]}}]}},
                {"id":"d","children":{"attached":[{"id":"e"}]}}]});
            let ids = if descendant_last { ["a", "d", "b"] } else { ["b", "d", "a"] };
            e.pick(ids[0].into());
            for id in &ids[1..] { e.toggle_selection((*id).into()); }
            let before = e.snap();
            let mods = egui::Modifiers::COMMAND | egui::Modifiers::ALT;
            dispatch(&mut e, vec![key(Key::Num1, mods)]);
            let branch = |id: &str| at(e.root(), &e.path_to(id).unwrap()).get("branch").cloned();
            assert_eq!(branch("a"), None);
            assert_eq!(branch("b"), (!descendant_last).then(|| json!("folded")));
            assert_eq!(branch("c"), Some(json!("folded")));
            assert_eq!(branch("e"), Some(json!("folded")));
            dispatch(&mut e, vec![key(Key::Num1, mods)]);
            e.history(true);
            assert_eq!(e.snap(), before);
            assert!(!e.history_available(true));
        }
    }
    #[test]
    fn shortcuts_fold_format_and_zoom() {
        let mut e = Editor::new(None, None);
        let cmd = egui::Modifiers::COMMAND;
        let alt = cmd | egui::Modifiers::ALT;
        let command = |e: &mut Editor, k, m| {
            dispatch(e, vec![key(k, m)]);
        };
        e.canvas.zoom = 0.73;
        e.canvas.pan = egui::vec2(73., 0.);
        command(&mut e, Key::Equals, cmd);
        assert_eq!(e.canvas.zoom, 0.8);
        command(&mut e, Key::Num0, cmd);
        assert_eq!(e.canvas.zoom, 1.);
        assert!((e.canvas.pan.x - 100.).abs() < 0.001);
        command(&mut e, Key::Slash, egui::Modifiers::NONE);
        assert!(!e.dirty);
        command(&mut e, Key::Slash, alt);
        assert!(kids(e.root(), "attached")
            .iter()
            .all(|c| c["branch"] == "folded"));
        assert!(e.root().get("branch").is_none());
        command(&mut e, Key::Slash, alt);
        assert!(kids(e.root(), "attached")
            .iter()
            .all(|c| c.get("branch").is_none()));
        e.doc.sheets[0]["theme"]["centralTopic"]["properties"] =
            json!({"fo:font-weight":"bold","fo:font-size":"59pt"});
        for k in [Key::B, Key::I, Key::U] {
            command(&mut e, k, cmd);
        }
        command(&mut e, Key::Period, cmd | egui::Modifiers::SHIFT);
        let expected = json!({"fo:font-weight":"normal","fo:font-style":"italic","fo:text-decoration":"underline","fo:font-size":"60pt"});
        assert_eq!(e.node()["style"]["properties"], expected);
        command(&mut e, Key::C, alt);
        let child = text(&kids(e.root(), "attached")[0], "id").to_owned();
        e.pick(child);
        command(&mut e, Key::V, alt);
        assert_eq!(e.node()["style"]["properties"], expected);
        command(&mut e, Key::Num0, alt);
        assert!(e.node().get("style").is_none());
        e.history(true);
        assert_eq!(e.node()["style"]["properties"], expected);
    }
    #[test]
    fn resolves_auxiliary_topics_and_prevents_descendant_loop() {
        let mut e = Editor::new(None, None);
        let parent = text(&kids(e.root(), "attached")[0], "id").to_owned();
        let leaf = text(&kids(&kids(e.root(), "attached")[0], "attached")[0], "id").to_owned();
        e.apply(Action::Reparent(parent, leaf));
        assert!(!e.dirty);
        e.root_mut()["children"]["callout"] = json!([{"id":"c","title":"说明"}]);
        e.pick("c".into());
        assert_eq!(text(e.node(), "title"), "说明");
        e.pick(text(&kids(e.root(), "attached")[0], "id").to_owned());
        e.structure("summary");
        let label = text(&kids(e.root(), "summary")[0], "id").to_owned();
        e.pick(label.clone());
        e.apply(Action::Commit(label.clone(), "新标题".into()));
        assert_eq!(text(e.node(), "title"), "新标题");
        e.doc.sheets[0]["relationships"] = json!([{"end1Id":"c","end2Id":label}]);
        e.apply(Action::Delete(label.clone()));
        assert!(e.root()["summaries"].as_array().unwrap().is_empty());
        assert_eq!(e.selected, root_id(e.sheet()));
        assert!(e.sheet()["relationships"].as_array().unwrap().is_empty());
        e.history(true);
        assert_eq!(e.selected, label);
    }

    #[test]
    fn marquee_multi_copy_multiline_paste_and_sheet_management() {
        let mut e = Editor::new(None, None);
        let a = text(&kids(e.root(), "attached")[0], "id").to_owned();
        let b = text(&kids(e.root(), "attached")[1], "id").to_owned();
        e.apply(Action::MarqueeSelect(vec![a.clone(), b.clone()], false));
        assert_eq!(e.selection, vec![a.clone(), b.clone()]);

        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput { events: vec![egui::Event::Copy], ..Default::default() }, |ctx| e.keys(ctx));
        assert_eq!(e.clipboard.as_ref().map(|(_, v)| v.len()), Some(2));
        let target = text(&kids(e.root(), "attached")[2], "id").to_owned();
        e.pick(target.clone());
        let clip_text = e.clipboard.as_ref().unwrap().0.clone();
        let _ = ctx.run(egui::RawInput { events: vec![egui::Event::Paste(clip_text)], ..Default::default() }, |ctx| e.keys(ctx));
        assert_eq!(kids(&at(e.root(), &e.path_to(&target).unwrap()), "attached").len(), 4);

        e.pick(target.clone());
        let before_paste = e.sheet().clone();
        e.paste("# 规划\n## 任务 A\n- [x] 完成\n");
        let pasted_root = kids(&at(e.root(), &e.path_to(&target).unwrap()), "attached").last().unwrap();
        assert_eq!(pasted_root["title"], "规划");
        assert_eq!(pasted_root["children"]["attached"][0]["children"]["attached"][0]["markers"][0]["markerId"], "task-done");
        e.history(true);
        assert_eq!(e.sheet(), &before_paste);

        e.duplicate_sheet(0);
        assert_eq!(e.doc.sheets.len(), 2);
        assert_eq!(e.index, 1);
        e.move_sheet(1, 0);
        assert_eq!(e.index, 0);
        e.delete_sheet(0);
        assert_eq!(e.doc.sheets.len(), 1);
    }

    #[test]
    fn callouts_links_equations_attachments_relations_and_style_painter() {
        let mut e = Editor::new(None, None);
        let a = text(&kids(e.root(), "attached")[0], "id").to_owned();
        let b = text(&kids(e.root(), "attached")[1], "id").to_owned();

        // Callout
        e.apply(Action::AddCallout(a.clone()));
        assert_eq!(kids(&at(e.root(), &e.path_to(&a).unwrap()), "callout").len(), 1);
        e.history(true);
        assert_eq!(kids(&at(e.root(), &e.path_to(&a).unwrap()), "callout").len(), 0);

        // Internal hyperlink jump
        e.pick(a.clone());
        e.field("超链接");
        e.draft = format!("xmind:#{b}");
        e.apply_field();
        e.apply(Action::OpenLink(a.clone()));
        assert_eq!(e.selected, b);

        // Equation extension
        e.pick(a.clone());
        e.field("公式");
        e.draft = r"\frac{a^2}{b}".into();
        e.apply_field();
        assert_eq!(
            at(e.root(), &e.path_to(&a).unwrap())["extensions"][0]["content"]["formula"],
            r"\frac{a^2}{b}"
        );

        // Attachment round-trip in .xmind ZIP
        let att_src = e.doc.embed_attachment("spec.txt", b"hello attachment".to_vec()).unwrap();
        e.current_mut()["attachments"] = json!([{"name":"spec.txt","src":att_src}]);
        let path = std::env::temp_dir().join(format!("att-roundtrip-{}.xmind", e.selected));
        e.doc.save(&path).unwrap();
        let opened = Document::open(&path).unwrap();
        let mut z = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let member = Document::resource_member(&att_src).unwrap();
        assert!(z.by_name(member).is_ok());
        assert_eq!(opened.sheets[0]["rootTopic"]["children"]["attached"][0]["attachments"][0]["name"], "spec.txt");
        let _ = std::fs::remove_file(&path);

        // Relationship edit, control points, delete
        e.doc.sheets[0]["relationships"] = json!([{"id":"rel-1","end1Id":a,"end2Id":b}]);
        e.apply(Action::EditRelation("rel-1".into()));
        e.draft = "关联说明".into();
        e.apply_field();
        assert_eq!(e.sheet()["relationships"][0]["title"], "关联说明");
        e.apply(Action::MoveRelationControl("rel-1".into(), [12., -24.], [-10., 18.]));
        assert_eq!(e.sheet()["relationships"][0]["controlPoints"]["0"]["x"], 12.0);
        e.apply(Action::DeleteRelation("rel-1".into()));
        assert!(e.sheet()["relationships"].as_array().unwrap().is_empty());

        // Sort children & drill-down scope & style painter
        e.pick(root_id(e.sheet()));
        e.apply(Action::SortChildren(root_id(e.sheet())));
        e.apply(Action::ToggleScope(a.clone()));
        assert_eq!(e.scope.as_deref(), Some(a.as_str()));
        e.apply(Action::ToggleScope(a.clone()));
        assert!(e.scope.is_none());

        e.pick(a.clone());
        e.fill("#112233");
        e.apply(Action::CopyStyle(a.clone()));
        e.apply(Action::PasteStyle(b.clone()));
        assert_eq!(at(e.root(), &e.path_to(&b).unwrap())["style"]["properties"]["svg:fill"], "#112233");
        e.apply(Action::ResetStyle(b.clone()));
        assert!(at(e.root(), &e.path_to(&b).unwrap()).get("style").is_none());
    }

    #[test]
    fn option_arrows_step_the_topic_inside_its_painted_lane() {
        let mut e = Editor::new(None, None);
        e.root_mut()["children"] = json!({"attached":[
            {"id":"a","title":"Alpha"},{"id":"b","title":"Bravo"},
            {"id":"c","title":"Charlie"},{"id":"d","title":"Delta"}]});
        let order=|e:&Editor| kids(e.root(),"attached").iter().map(|t| text(t,"id").to_owned()).collect::<Vec<_>>();
        let step=|e:&mut Editor,id:&str,k:Key| { e.pick(id.to_owned()); dispatch(e,vec![key(k,egui::Modifiers::ALT)]); };
        step(&mut e,"a",Key::ArrowDown);
        assert_eq!(order(&e),["b","a","c","d"]);
        step(&mut e,"a",Key::ArrowUp);
        assert_eq!(order(&e),["a","b","c","d"]);
        // 左道是 JSON 顺序的镜像：Delta 画在 Charlie 上方，所以向下走到 Charlie 的位置。
        step(&mut e,"d",Key::ArrowDown);
        assert_eq!(order(&e),["a","b","d","c"]);
        step(&mut e,"d",Key::ArrowUp);
        assert_eq!(order(&e),["a","b","c","d"]);
        for (id,k) in [("a",Key::ArrowUp),("b",Key::ArrowDown),("c",Key::ArrowDown),("d",Key::ArrowUp)] {
            let before=order(&e); step(&mut e,id,k);
            assert_eq!(order(&e),before,"{id} 在道边不该再移动");
        }
    }
    #[test]
    fn outliner_indent_outdent_and_move_sibling_undo_cleanly() {
        let mut e = Editor::new(None, None);
        let a = text(&kids(e.root(), "attached")[0], "id").to_owned();
        let b = text(&kids(e.root(), "attached")[1], "id").to_owned();
        e.indent_topic(&b);
        assert!(kids(&at(e.root(), &e.path_to(&a).unwrap()), "attached").iter().any(|c| c["id"] == b));
        e.outdent_topic(&b);
        assert!(kids(e.root(), "attached").iter().any(|c| c["id"] == b));
        e.move_sibling_step(&b, -1);
        assert_eq!(kids(e.root(), "attached")[0]["id"], b);
        e.history(true);
        assert_eq!(kids(e.root(), "attached")[1]["id"], b);
    }

    #[test]
    fn escape_exits_focus_and_gantt_views() {
        let mut e = Editor::new(None, None);
        e.focus = true;
        e.zen_started = Some(std::time::Instant::now());
        e.gantt = true;
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput {
            events: vec![key(Key::Escape, egui::Modifiers::NONE)],
            ..Default::default()
        }, |ctx| {
            e.keys(ctx);
        });
        assert!(!e.focus);
        assert!(e.zen_started.is_none());
        assert!(!e.gantt);
    }

    #[test]
    fn freeform_mode_snapshots_positions_guards_xmind_and_restores_tree() {
        let mut e = Editor::new(None, None);
        assert!(!e.is_freeform());
        assert_eq!(e.save_extension(), "xmind");

        let ctx = egui::Context::default();
        crate::interface::style(&ctx);
        let _ = ctx.run(Default::default(), |_| {});

        let child_id = text(&kids(e.root(), "attached")[0], "id").to_owned();
        let root_id_str = root_id(e.sheet());
        let child_count_before = kids(e.root(), "attached").len();

        e.set_freeform_mode(&ctx, true);
        assert!(e.is_freeform());
        assert!(e.doc_has_freeform());
        assert_eq!(e.save_extension(), "mindcraft");
        assert!(e.root()["position"]["x"].is_number());
        assert!(kids(e.root(), "attached")[0]["position"]["x"].is_number());

        // Freeform mode allows moving root and attached topics freely.
        e.apply(Action::Move(root_id_str.clone(), 42.0, -18.0));
        assert_eq!(e.root()["position"], json!({ "x": 42.0, "y": -18.0 }));
        e.apply(Action::Move(child_id.clone(), 210.0, 95.0));
        assert_eq!(kids(e.root(), "attached")[0]["position"], json!({ "x": 210.0, "y": 95.0 }));

        // Reverting back to tree mode strips attached positions without losing nodes.
        e.set_freeform_mode(&ctx, false);
        assert!(!e.is_freeform());
        assert_eq!(e.save_extension(), "xmind");
        assert!(e.root().get("position").is_none());
        assert!(kids(e.root(), "attached")[0].get("position").is_none());
        assert_eq!(kids(e.root(), "attached").len(), child_count_before);
    }

    #[test]
    fn enhanced_relationship_styles_flip_and_reset_undo_cleanly() {
        let mut e = Editor::new(None, None);
        let a = text(&kids(e.root(), "attached")[0], "id").to_owned();
        let b = text(&kids(e.root(), "attached")[1], "id").to_owned();
        e.doc.sheets[0]["relationships"] = json!([{
            "id": "rel-m2",
            "end1Id": a,
            "end2Id": b,
            "controlPoints": { "0": {"x": 20.0, "y": -10.0}, "1": {"x": -15.0, "y": 15.0} }
        }]);

        e.apply(Action::StyleRelation("rel-m2".into(), "line-class".into(), "elbow".into()));
        e.apply(Action::StyleRelation("rel-m2".into(), "arrow-begin-class".into(), "diamond".into()));
        assert_eq!(e.sheet()["relationships"][0]["style"]["properties"]["line-class"], "elbow");
        assert_eq!(e.sheet()["relationships"][0]["style"]["properties"]["arrow-begin-class"], "diamond");

        e.apply(Action::FlipRelation("rel-m2".into()));
        assert_eq!(e.sheet()["relationships"][0]["end1Id"], b);
        assert_eq!(e.sheet()["relationships"][0]["end2Id"], a);

        e.apply(Action::ResetRelationControl("rel-m2".into()));
        assert!(e.sheet()["relationships"][0].get("controlPoints").is_none());

        e.history(true);
        assert!(e.sheet()["relationships"][0].get("controlPoints").is_some());
    }
}
type Path = Vec<(&'static str, usize)>;
const GROUPS: [&str; 4] = ["attached", "detached", "summary", "callout"];
pub(crate) fn kids<'a>(n: &'a Value, g: &str) -> &'a [Value] {
    n["children"][g]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[])
}
fn can_append(n: &Value, g: &str) -> bool {
    n.is_object()
        && n.get("children")
            .is_none_or(|c| c.is_object() && c.get(g).is_none_or(Value::is_array))
}
// An edit at or before a range's end can silently retarget it. Preserve unfamiliar ranges too.
fn shifts_range(n: &Value, i: usize) -> bool {
    ["boundaries", "summaries"].into_iter().any(|k| {
        n.get(k).is_some_and(|v| {
            v.as_array().is_none_or(|xs| {
                xs.iter().any(|r| match r["range"].as_str() {
                    Some("master") => false,
                    Some(s) => s
                        .strip_prefix('(')
                        .and_then(|s| s.strip_suffix(')'))
                        .and_then(|s| s.split_once(','))
                        .and_then(|(_, end)| end.trim().parse().ok())
                        .is_none_or(|end: usize| i <= end),
                    None => true,
                })
            })
        })
    })
}
fn locate(node: &Value, id: &str, path: &mut Path) -> bool {
    if text(node, "id") == id {
        return true;
    }
    for group in GROUPS {
        for (i, n) in kids(node, group).iter().enumerate() {
            path.push((group, i));
            if locate(n, id, path) {
                return true;
            }
            path.pop();
        }
    }
    false
}
fn at<'a>(mut n: &'a Value, p: &Path) -> &'a Value {
    for &(g, i) in p {
        n = &n["children"][g][i];
    }
    n
}
fn at_mut<'a>(mut n: &'a mut Value, p: &Path) -> &'a mut Value {
    for &(g, i) in p {
        n = &mut n["children"][g][i];
    }
    n
}
pub fn descend(n: &Value, depth: usize, out: &mut Vec<(usize, String, String)>) {
    out.push((depth, text(n, "id").into(), text(n, "title").into()));
    for g in GROUPS {
        for v in kids(n, g) {
            descend(v, depth + 1, out)
        }
    }
}
fn list<'a>(v: &'a mut Value, k: &str) -> &'a mut Vec<Value> {
    if !v[k].is_array() {
        v[k] = json!([]);
    }
    v[k].as_array_mut().unwrap()
}
fn append(n: &mut Value, g: &str, child: Value) {
    list(&mut n["children"], g).push(child);
    if n["branch"] == "folded" {
        n.as_object_mut().unwrap().remove("branch");
    }
}
type Snapshot = (Vec<Value>, usize, String, Vec<String>);
#[path = "task_sidebar.rs"]
mod task_sidebar;
#[path = "search_sidebar.rs"]
mod search_sidebar;
#[path = "marker_sidebar.rs"]
pub(crate) mod marker_sidebar;
#[path = "format_sidebar.rs"]
pub(crate) mod format_sidebar;
#[path = "slide_sidebar.rs"]
pub(crate) mod slide_sidebar;

#[derive(PartialEq, Clone, Copy)]
pub enum Panel {
    None,
    Format,
    Notes,
    Markers,
    Slide,
}
#[derive(PartialEq, Clone, Copy, Debug)]
pub enum LeftPanel { Closed, Search, Task }
pub struct Editor {
    zone_tool: zones::Tool,
    pub doc: Document,
    pub index: usize,
    pub selected: String,
    pub selection: Vec<String>,
    pub canvas: Canvas,
    pub edit: Option<String>,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub imported: bool,
    pub panel: Panel,
    pub left: LeftPanel,
    pub outline: bool,
    pub focus: bool,
    pub message: String,
    pub search: String,
    pub rel: Option<String>,
    pub draft: String,
    pub field: &'static str,
    pub shot: Option<PathBuf>,
    pub frames: u32,
    pub inspector_tab: usize,
    pub marker_tab: usize,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    pub clipboard: Option<(String, Vec<Value>)>,
    pub close_ok: bool,
    style_clipboard: Option<Value>,
    pub(crate) scope: Option<String>,
    selection_anchor: Option<String>,
    last_autosave: std::time::Instant,
    editing_rel: Option<String>,
    pub gantt: bool,
    pub pitch: crate::pitch::PitchState,
    pub filter_highlight: bool,
    pub zen_started: Option<std::time::Instant>,
    pub dark_mode: bool,
    pub auto_save: bool,
    pub auto_save_secs: u64,
    pub export_scale: f32,
    pub default_layout: usize,
    pub default_palette: usize,
    pub edit_new_topic: bool,
    pub week_start: crate::settings::WeekStart,
    pub date_format: crate::settings::DateFormat,
    pub default_task_days: u64,
    pub export_transparent_bg: bool,
    pub export_expand_folded: bool,
    pub save_thumbnail: bool,
    pub freeform_warn_open: bool,
    pub notes_preview: bool,
    pub md_sync: Option<crate::md_sync::MarkdownSource>,
    pub md_conflict: Option<(String, Option<std::time::SystemTime>, u64)>,
    last_md_poll: std::time::Instant,
    pub just_saved: Option<PathBuf>,
    pub(crate) last_message: String,
    pub(crate) message_at: Option<std::time::Instant>,
    /// A warning that outlives the 3 s toast: canvas switches that change where
    /// topics may land need to be readable while the user tries them out.
    pub(crate) notice: Option<(String, std::time::Instant)>,
}
impl Editor {
    pub fn new(path: Option<PathBuf>, shot: Option<PathBuf>) -> Self {
        let doc = Document::demo();
        let selected = root_id(&doc.sheets[0]);
        let mut e = Self {
            zone_tool: Default::default(),
            doc,
            index: 0,
            selected,
            selection: vec![],
            canvas: Default::default(),
            edit: None,
            path: None,
            dirty: false,
            imported: false,
            panel: Panel::None,
            left: LeftPanel::Closed,
            outline: false,
            focus: false,
            message: String::new(),
            search: String::new(),
            rel: None,
            draft: String::new(),
            field: "",
            shot,
            frames: 0,
            inspector_tab: 1,
            marker_tab: 0,
            undo: vec![],
            redo: vec![],
            clipboard: None,
            close_ok: false,
            style_clipboard: None,
            scope: None,
            selection_anchor: None,
            last_autosave: std::time::Instant::now(),
            editing_rel: None,
            gantt: false,
            pitch: crate::pitch::PitchState::default(),
            filter_highlight: false,
            zen_started: None,
            dark_mode: false,
            auto_save: true,
            auto_save_secs: 30,
            export_scale: 2.0,
            default_layout: 0,
            default_palette: 0,
            edit_new_topic: false,
            week_start: crate::settings::WeekStart::Monday,
            date_format: crate::settings::DateFormat::Iso,
            default_task_days: 1,
            export_transparent_bg: false,
            export_expand_folded: true,
            save_thumbnail: true,
            freeform_warn_open: false,
            notes_preview: false,
            md_sync: None,
            md_conflict: None,
            last_md_poll: std::time::Instant::now(),
            just_saved: None,
            last_message: String::new(),
            message_at: None,
            notice: None,
        };
        e.selection.push(e.selected.clone());
        if let Some(p) = path {
            e.load(p);
        }
        e
    }
    pub fn is_freeform(&self) -> bool {
        self.sheet()["mindcraftFreeform"] == true
    }
    pub fn doc_has_freeform(&self) -> bool {
        self.doc.sheets.iter().any(|s| s["mindcraftFreeform"] == true)
    }
    pub fn save_extension(&self) -> &'static str {
        if self.doc_has_freeform() { "mindcraft" } else { "xmind" }
    }
    pub fn set_freeform_mode(&mut self, ctx: &egui::Context, enable: bool) {
        self.mark();
        if enable {
            let centers = self.canvas.topic_centers(ctx, self.sheet());
            fn apply_positions(node: &mut Value, centers: &std::collections::HashMap<String, (f32, f32)>) {
                if let Some(id) = node["id"].as_str() {
                    if let Some(&(x, y)) = centers.get(id) {
                        node["position"] = json!({ "x": x, "y": y });
                    }
                }
                if let Some(children) = node.get_mut("children").and_then(Value::as_object_mut) {
                    for group in ["attached", "detached", "summary", "callout"] {
                        if let Some(arr) = children.get_mut(group).and_then(Value::as_array_mut) {
                            for child in arr {
                                apply_positions(child, centers);
                            }
                        }
                    }
                }
            }
            apply_positions(&mut self.doc.sheets[self.index]["rootTopic"], &centers);
            self.doc.sheets[self.index]["mindcraftFreeform"] = json!(true);
            self.message = "已进入自由模式（默认保存为 .mindcraft，无法导出 .xmind）".into();
        } else {
            if let Some(obj) = self.doc.sheets[self.index].as_object_mut() {
                obj.remove("mindcraftFreeform");
            }
            fn strip_attached_positions(node: &mut Value, is_attached: bool) {
                if is_attached {
                    if let Some(obj) = node.as_object_mut() {
                        obj.remove("position");
                    }
                }
                if let Some(children) = node.get_mut("children").and_then(Value::as_object_mut) {
                    if let Some(arr) = children.get_mut("attached").and_then(Value::as_array_mut) {
                        for child in arr {
                            strip_attached_positions(child, true);
                        }
                    }
                    for group in ["detached", "summary", "callout"] {
                        if let Some(arr) = children.get_mut(group).and_then(Value::as_array_mut) {
                            for child in arr {
                                strip_attached_positions(child, false);
                            }
                        }
                    }
                }
            }
            strip_attached_positions(&mut self.doc.sheets[self.index]["rootTopic"], true);
            self.message = "已恢复树形自动排版".into();
        }
        self.canvas.fit();
    }
    pub fn sheet(&self) -> &Value {
        &self.doc.sheets[self.index]
    }
    /// Branch-only canvas projection; edits and saves always use the complete sheet.
    pub fn scoped_sheet(&self) -> Option<Value> {
        let path = self.path_to(self.scope.as_deref()?)?;
        let mut sheet = self.sheet().clone();
        sheet["rootTopic"] = at(self.root(), &path).clone();
        if let Some(obj) = sheet.as_object_mut() { obj.remove("zones"); }
        Some(sheet)
    }
    fn root(&self) -> &Value {
        &self.sheet()["rootTopic"]
    }
    fn root_mut(&mut self) -> &mut Value {
        &mut self.doc.sheets[self.index]["rootTopic"]
    }
    fn path_to(&self, id: &str) -> Option<Path> {
        let mut p = vec![];
        (!id.is_empty() && locate(self.root(), id, &mut p)).then_some(p)
    }
    pub fn node(&self) -> &Value {
        at(
            self.root(),
            &self.path_to(&self.selected).unwrap_or_default(),
        )
    }
    fn current_mut(&mut self) -> &mut Value {
        let p = self.path_to(&self.selected).unwrap_or_default();
        at_mut(self.root_mut(), &p)
    }
    fn snap(&self) -> Snapshot {
        (self.doc.sheets.clone(), self.index, self.selected.clone(), self.selection.clone())
    }
    pub fn mark(&mut self) {
        if self.undo.len() >= 60 {
            self.undo.remove(0);
        }
        self.undo.push(self.snap());
        self.redo.clear();
        self.dirty = true;
    }
    /// Puts a warning under the toolbar that stays up long enough to be read
    /// (the toast at the bottom clears after three seconds).
    pub(crate) fn notice(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), std::time::Instant::now()));
    }
    pub fn history(&mut self, back: bool) {
        let s = if back {
            self.undo.pop()
        } else {
            self.redo.pop()
        };
        if let Some((s, i, id, selection)) = s {
            self.zone_tool = Default::default();
            let cur = self.snap();
            if back {
                self.redo.push(cur)
            } else {
                self.undo.push(cur)
            }
            self.doc.sheets = s;
            self.index = i;
            self.selected = id;
            self.selection = selection;
            self.selection_anchor = None;
            self.dirty = true;
            self.edit = None;
            self.rel = None;
            self.sync_settings();
        }
    }
    pub fn history_available(&self, back: bool) -> bool {
        if back {
            !self.undo.is_empty()
        } else {
            !self.redo.is_empty()
        }
    }
    pub fn pick(&mut self, id: String) {
        if self.path_to(&id).is_none() {
            return;
        }
        self.inspector_tab = 1;
        if let Some(start) = self.rel.take() {
            if start != id
                && self.path_to(&start).is_some()
                && self
                    .sheet()
                    .get("relationships")
                    .is_none_or(Value::is_array)
            {
                self.mark();
                let rel = json!({"id":document::topic("")["id"],"class":"relationship","end1Id":start,"end2Id":id,"title":""});
                list(&mut self.doc.sheets[self.index], "relationships").push(rel);
            }
            self.message.clear();
        }
        self.selected = id;
        self.selection.clear();
        self.selection.push(self.selected.clone());
        self.selection_anchor = None;
        self.edit = None;
    }

    fn selection_ids(&self) -> Vec<String> {
        self.selection.iter().filter(|id| self.path_to(id).is_some()).cloned().collect()
    }

    fn normalize_selection(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.selection = self.selection_ids().into_iter().filter(|id| seen.insert(id.clone())).collect();
        if self.path_to(&self.selected).is_none() {
            self.selected = self.selection.first().cloned().unwrap_or_else(|| root_id(self.sheet()));
        }
        if !self.selection.iter().any(|id| id == &self.selected) {
            self.selection.insert(0, self.selected.clone());
        }
        if self.selection.is_empty() {
            self.selection.push(self.selected.clone());
        }
    }

    fn toggle_selection(&mut self, id: String) {
        if self.path_to(&id).is_none() { return; }
        if let Some(i) = self.selection.iter().position(|selected| selected == &id) {
            if self.selection.len() > 1 {
                self.selection.remove(i);
                if self.selected == id {
                    self.selected = self.selection[0].clone();
                }
            }
        } else {
            self.selection.push(id.clone());
            self.selected = id;
        }
        self.selection_anchor = None;
        self.edit = None;
    }

    fn ordered_ids(&self) -> Vec<String> {
        if !self.outline {
            let scoped = self.scoped_sheet();
            return self.canvas.visible_ids(scoped.as_ref().unwrap_or(self.sheet()));
        }
        let mut rows = vec![];
        descend(self.root(), 0, &mut rows);
        rows.into_iter().map(|(_, id, _)| id).collect()
    }

    fn range_selection(&mut self, id: String) {
        if self.path_to(&id).is_none() { return; }
        let anchor = self.selection_anchor.clone().unwrap_or_else(|| self.selected.clone());
        let order = self.ordered_ids();
        let Some(a) = order.iter().position(|candidate| candidate == &anchor) else { self.pick(id); return; };
        let Some(b) = order.iter().position(|candidate| candidate == &id) else { return; };
        let (start, end) = if a <= b {(a, b)} else {(b, a)};
        self.selection = order[start..=end].to_vec();
        self.selected = id;
        self.selection_anchor = Some(anchor);
        self.edit = None;
    }

    fn extend_navigation(&mut self, key: Key) {
        let scoped = self.scoped_sheet();
        let sheet = scoped.as_ref().unwrap_or(&self.doc.sheets[self.index]);
        if let Some(id) = self.canvas.arrow_target(sheet, &self.selected, key) {
            self.selection_anchor.get_or_insert_with(|| self.selected.clone());
            if !self.selection.contains(&id) { self.selection.push(id.clone()); }
            self.selected = id;
        }
    }

    fn topmost_selection(&mut self, ids: &[String], allow_summary: bool) -> Vec<(Path, String)> {
        let mut roots: Vec<(Path, String)> = Vec::new();
        let mut paths: Vec<_> = ids.iter().filter_map(|id| Some((self.path_to(id)?, id.clone()))).collect();
        paths.sort_by_key(|(p, _)| p.len());
        for (p, id) in paths {
            if p.is_empty() || self.scope.as_deref() == Some(&id) { continue; }
            if roots.iter().any(|(parent, _)| p.starts_with(parent)) { continue; }
            if !allow_summary && p.last().is_some_and(|(g, _)| *g == "summary") { continue; }
            if p.last().is_none_or(|(group, _)| *group != "summary") && !self.removable(&id) { continue; }
            roots.push((p, id));
        }
        roots
    }

    fn delete_selection(&mut self, ids: Vec<String>) {
        let mut roots: Vec<(Path,String)> = Vec::new();
        let mut paths:Vec<_> = ids.into_iter().filter_map(|id| Some((self.path_to(&id)?,id))).collect();
        paths.sort_by_key(|(p,_)|p.len());
        for (p,id) in paths {
            if p.is_empty() || self.scope.as_deref()==Some(&id) {return;}
            if roots.iter().any(|(parent,_)|p.starts_with(parent)) {continue;}
            if p.last().is_none_or(|(group, _)| *group != "summary") && !self.removable(&id) {return;}
            roots.push((p,id));
        }
        if roots.is_empty() { return; }
        self.mark();
        for (_,id) in roots {
            if let Some(mut path) = self.path_to(&id) {
                if matches!(path.pop(), Some(("summary", _))) {
                    if let Some(entries) = at_mut(self.root_mut(), &path)["summaries"].as_array_mut() {
                        entries.retain(|entry| entry["topicId"] != id);
                    }
                }
            }
            if let Some(n) = self.remove(&id) {
                let mut deleted = vec![];
                descend(&n, 0, &mut deleted);
                if let Some(rs) = self.doc.sheets[self.index].get_mut("relationships").and_then(Value::as_array_mut) {
                    rs.retain(|r| !deleted.iter().any(|(_, removed, _)| r["end1Id"] == *removed || r["end2Id"] == *removed));
                }
            }
        }
        self.selection = vec![self.selected.clone()];
        self.selection_anchor = None;
        self.edit = None;
    }

    fn fold_selection(&mut self, ids: &[String], recursive: bool) {
        fn foldable(n: &Value) -> bool { ["attached", "detached"].iter().any(|g| !kids(n, g).is_empty()) }
        let mut targets = vec![];
        fn collect(n: &Value, deep: bool, out: &mut Vec<(String, bool)>) {
            if foldable(n) { out.push((text(n, "id").into(), n["branch"] == "folded")); }
            if deep { for g in GROUPS { for child in kids(n, g) { collect(child, true, out); } } }
        }
        for id in ids {
            if let Some(path) = self.path_to(id) { collect(at(self.root(), &path), recursive, &mut targets); }
        }
        let fold = targets.iter().any(|(_, was)| !*was);
        targets.sort_by(|a, b| a.0.cmp(&b.0));
        targets.dedup_by(|a, b| a.0 == b.0);
        let targets = targets.into_iter().filter(|(_, was)| *was != fold).map(|(id, _)| id).collect::<Vec<_>>();
        if targets.is_empty() { return; }
        self.mark();
        for id in targets {
            if let Some(path) = self.path_to(&id) {
                let n = at_mut(self.root_mut(), &path);
                if fold { n["branch"] = json!("folded"); }
                else { n.as_object_mut().unwrap().remove("branch"); }
            }
        }
    }
    pub fn start_edit(&mut self) {
        self.pick_single();
        self.edit = Some(text(self.node(), "title").to_string());
        self.outline = false;
    }
    fn pick_single(&mut self) {
        self.selection = vec![self.selected.clone()];
        self.selection_anchor = None;
    }
    fn insert(&mut self, id: String, kind: i8) {
        let Some(mut p) = self.path_to(&id) else {
            return;
        };
        let scoped_root = self.scope.as_deref() == Some(id.as_str());
        let kind = if scoped_root && kind == 1 { 0 } else { kind };
        if scoped_root && (kind < 0 || kind == 2) {
            return;
        }
        let group = p.last().map(|x| x.0);
        if (kind < 0 && p.is_empty())
            || (kind == 2 && group != Some("attached"))
            || group == Some("callout")
            || (kind != 0 && group == Some("summary"))
        {
            return;
        }
        if kind != 0 && group == Some("detached") {
            let pos = &at(self.root(), &p)["position"];
            let scoped = self.scoped_sheet();
            let target = self.canvas.floating_sibling_position(scoped.as_ref().unwrap_or(self.sheet()), &id)
                .unwrap_or_else(|| egui::pos2(pos["x"].as_f64().unwrap_or(0.) as f32, pos["y"].as_f64().unwrap_or(0.) as f32));
            self.apply(Action::Float(target.x, target.y));
            return;
        }
        let slot = if kind != 0 {
            p.pop().map(|(_, i)| i)
        } else {
            None
        };
        let parent = at(self.root(), &p);
        if !can_append(parent, "attached") {
            return;
        }
        let index = slot.map(|i| if kind == 1 { i + 1 } else { i });
        if kind != 2 && index.is_some_and(|i| shifts_range(parent, i)) {
            self.message = "请先移除受影响的外框或概要".into();
            return;
        }
        let base = if p.is_empty() {
            "分支主题"
        } else {
            "子主题"
        };
        let count = kids(parent, "attached").len() + usize::from(kind != 2);
        let child = document::topic(&format!("{base} {count}"));
        let new_id = text(&child, "id").to_owned();
        self.mark();
        let parent = at_mut(self.root_mut(), &p);
        if let Some(i) = index {
            let xs = list(&mut parent["children"], "attached");
            if kind == 2 {
                let old = std::mem::replace(&mut xs[i], child);
                append(&mut xs[i], "attached", old);
            } else {
                xs.insert(i, child);
            }
        } else {
            append(parent, "attached", child);
        }
        self.selected = new_id;
        self.selection = vec![self.selected.clone()];
        self.selection_anchor = None;
        self.rel = None;
        self.canvas.reveal_next(&self.selected);
        if self.edit_new_topic {
            self.start_edit();
        } else {
            self.edit = None;
        }
    }
    fn removable(&mut self, id: &str) -> bool {
        let Some(mut p) = self.path_to(id) else {
            return false;
        };
        let Some((g, i)) = p.pop() else {
            return false;
        };
        if g == "summary" || g == "attached" && shifts_range(at(self.root(), &p), i) {
            self.message = "请先移除受影响的外框或概要".into();
            return false;
        }
        true
    }
    pub fn structure(&mut self, k: &str) {
        let mut sheet = self.sheet().clone();
        if k == "summary" {
            match crate::structures::insert_selected_summaries(&mut sheet, &self.selection) {
                Ok(labels) => {
                    self.mark();
                    self.doc.sheets[self.index] = sheet;
                    self.selected = labels[0].clone();
                    self.selection = labels;
                    self.selection_anchor = None;
                    self.edit = None;
                    self.message.clear();
                }
                Err(reason) => self.message = reason,
            }
            return;
        }
        match crate::structures::apply(&mut sheet, &self.selected, k) {
            Err(e) => self.message = e,
            Ok(()) => {
                self.mark();
                self.doc.sheets[self.index] = sheet;
                self.edit = None;
                self.normalize_selection();
                self.message.clear();
            }
        }
    }
    fn remove(&mut self, id: &str) -> Option<Value> {
        let mut p = self.path_to(id)?;
        let (g, i) = p.pop()?;
        let parent = at_mut(self.root_mut(), &p);
        let pid = text(parent, "id").into();
        let old = list(&mut parent["children"], g).remove(i);
        if g == "detached" { zones::forget_member(&mut self.doc.sheets[self.index], id); }
        self.selected = pid;
        Some(old)
    }
    pub fn reveal(&mut self, id: String) {
        if let Some(p) = self.path_to(&id) {
            let folded =
                (0..p.len()).any(|i| at(self.root(), &p[..i].to_vec())["branch"] == "folded");
            if folded {
                self.mark();
                let mut n = self.root_mut();
                for (g, i) in p {
                    if n["branch"] == "folded" {
                        n.as_object_mut().unwrap().remove("branch");
                    }
                    n = &mut n["children"][g][i];
                }
            }
            self.canvas.center_on = Some(id.clone());
            self.pick(id);
        }
    }
    pub fn apply(&mut self, a: Action) {
        match a {
            Action::CopyDrop(id, placement) => self.copy_drop(&id, *placement),
            Action::CanvasBackground => {self.inspector_tab=0;},
            Action::ApplyAsset(id,asset)=>self.drop_asset(id,asset),
            Action::Select(id) => self.pick(id),
            Action::ToggleSelect(id) => self.toggle_selection(id),
            Action::RangeSelect(id) => self.range_selection(id),
            Action::MarqueeSelect(ids, additive) => {
                if !ids.is_empty() {
                    if additive {
                        self.selection_anchor.get_or_insert_with(|| self.selected.clone());
                        for id in ids {
                            if !self.selection.contains(&id) {
                                self.selection.push(id.clone());
                            }
                            self.selected = id;
                        }
                    } else {
                        self.selected = ids[0].clone();
                        self.selection = ids;
                        self.selection_anchor = None;
                    }
                    self.edit = None;
                    self.rel = None;
                }
            }
            Action::Edit(id) => {
                if self.path_to(&id).is_some() {
                    self.pick(id);
                    self.start_edit();
                }
            }
            Action::Cancel => self.edit = None,
            Action::Save(as_copy) => self.save(as_copy),
            Action::Commit(id, s) => {
                if let Some(p) = self.path_to(&id) {
                    if at(self.root(), &p)["title"] != s {
                        self.mark();
                        let n = at_mut(self.root_mut(), &p);
                        n["title"] = json!(s);
                        n.as_object_mut().unwrap().remove("attributedTitle");
                    }
                }
                self.edit = None;
            }
            Action::Child(id) => self.insert(id, 0),
            Action::Sibling(id) => self.insert(id, 1),
            Action::Delete(id) => self.delete_selection(vec![id]),
            Action::DeleteMany(ids) => self.delete_selection(ids),
            Action::Move(id, x, y) => {
                let freeform = self.is_freeform();
                if let Some(p) = self.path_to(&id) {
                    let pos = json!({"x":x,"y":y});
                    if (freeform || p.last().is_some_and(|s|matches!(s.0,"detached"|"attached")))
                        && x.is_finite()
                        && y.is_finite()
                        && at(self.root(), &p)["position"] != pos
                    {
                        self.mark();
                        let old_x = at(self.root(), &p)["position"]["x"].as_f64();
                        let old_y = at(self.root(), &p)["position"]["y"].as_f64();
                        at_mut(self.root_mut(), &p)["position"] = pos;
                        if self.selection.len() > 1 && self.selection.contains(&id) {
                            if let (Some(ox), Some(oy)) = (old_x, old_y) {
                                let (dx, dy) = (f64::from(x) - ox, f64::from(y) - oy);
                                for (_, sid) in self.topmost_selection(&self.selection.clone(), false) {
                                    if sid == id { continue; }
                                    if let Some(sp) = self.path_to(&sid) {
                                        if let (Some(sx), Some(sy)) = (
                                            at(self.root(), &sp)["position"]["x"].as_f64(),
                                            at(self.root(), &sp)["position"]["y"].as_f64(),
                                        ) {
                                            at_mut(self.root_mut(), &sp)["position"] = json!({"x": sx + dx, "y": sy + dy});
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Action::Detach(id, x, y) => {
                let Some(p) = self.path_to(&id) else {return};
                if p.last().is_some_and(|s| s.0 == "detached") {
                    self.apply(Action::Move(id, x, y));
                    return;
                }
                if !x.is_finite() || !y.is_finite() || p.last().is_none_or(|s| s.0 != "attached")
                    || self.scope.is_some() || !can_append(self.root(), "detached") || !self.removable(&id) {return;}
                let group_ids: Vec<String> = if self.selection.len() > 1 && self.selection.contains(&id) {
                    self.topmost_selection(&self.selection.clone(), false).into_iter().map(|(_, s)| s).collect()
                } else {
                    vec![id.clone()]
                };
                self.mark();
                for (idx, gid) in group_ids.iter().enumerate() {
                    if let Some(mut branch) = self.remove(gid) {
                        branch["position"] = json!({"x": x, "y": y + idx as f32 * 56.});
                        append(self.root_mut(), "detached", branch);
                    }
                }
                if group_ids.len() == 1 {
                    self.pick(id);
                } else {
                    self.selected = id;
                    self.selection = group_ids;
                    self.selection_anchor = None;
                }
            }
            Action::AutoPlace(id) => {
                let Some(p)=self.path_to(&id) else{return};
                if p.last().is_some_and(|s|s.0=="attached") && at(self.root(),&p).get("position").is_some() {
                    self.mark();at_mut(self.root_mut(),&p).as_object_mut().unwrap().remove("position");
                }
            }
            Action::ResizeSummary(id, start, end) => {
                let Some(mut path)=self.path_to(&id) else {return};
                if !matches!(path.pop(),Some(("summary",_))) {return;}
                let owner=at(self.root(),&path);
                if start>end || end>=kids(owner,"attached").len() {return;}
                let Some(entries)=owner["summaries"].as_array() else {return};
                let Some(slot)=entries.iter().position(|d|d["topicId"]==id) else {return};
                let range=format!("({start},{end})");
                if entries[slot]["range"]!=range {
                    self.mark();
                    at_mut(self.root_mut(),&path)["summaries"][slot]["range"]=range.into();
                }
            }
            Action::Beside(id, anchor, after) => {
                let (Some(p), Some(mut q)) = (self.path_to(&id), self.path_to(&anchor)) else {return};
                if q.starts_with(&p) || p.last().is_none_or(|s| !matches!(s.0, "attached"|"detached")) {return;}
                let Some(("attached", at_index)) = q.pop() else {return};
                let slot = at_index + usize::from(after);
                let same_parent = p[..p.len()-1] == q && p.last().unwrap().0 == "attached";
                if same_parent && (slot == p.last().unwrap().1 || slot == p.last().unwrap().1+1) {return;}
                if !self.removable(&id) || shifts_range(at(self.root(), &q), slot) {return;}
                let direction = at(self.root(), &q)["children"]["attached"][at_index].get("direction").cloned();
                self.mark();
                let mut branch = self.remove(&id).unwrap();
                let fields = branch.as_object_mut().unwrap();
                fields.remove("position");
                fields.remove("direction");
                if let Some(d) = direction { fields.insert("direction".into(), d); }
                let mut updated = self.path_to(&anchor).unwrap();
                let (_, index) = updated.pop().unwrap();
                list(&mut at_mut(self.root_mut(), &updated)["children"], "attached").insert(index+usize::from(after), branch);
                self.pick(id);
            }
            Action::Float(x, y) => {
                if !x.is_finite() || !y.is_finite() || !can_append(self.root(), "detached") {
                    return;
                }
                let mut n = document::topic("自由主题");
                let id = text(&n, "id").into();
                n["position"] = json!({"x":x,"y":y});
                self.mark();
                append(self.root_mut(), "detached", n);
                self.selected = id;
                self.selection = vec![self.selected.clone()];
                self.selection_anchor = None;
                self.rel = None;
                self.edit = None;
                self.canvas.reveal_next(&self.selected);
            }
            Action::Reparent(id, target) => {
                let group_ids: Vec<String> = if self.selection.len() > 1 && self.selection.contains(&id) {
                    self.topmost_selection(&self.selection.clone(), false).into_iter().map(|(_, s)| s).collect()
                } else {
                    vec![id.clone()]
                };
                let Some(q0) = self.path_to(&target) else { return; };
                if q0.last().is_some_and(|s| s.0 == "callout") || !can_append(at(self.root(), &q0), "attached") {
                    return;
                }
                let valid: Vec<String> = group_ids.into_iter().filter(|gid| {
                    let Some(p) = self.path_to(gid) else { return false; };
                    !p.is_empty() && !q0.starts_with(&p) && p.last().unwrap().0 != "callout" && self.removable(gid)
                }).collect();
                if valid.is_empty() { return; }
                if valid.len() == 1 {
                    let p = self.path_to(&valid[0]).unwrap();
                    if p.last().unwrap().0 == "attached" && q0 == p[..p.len() - 1]
                        && p.last().unwrap().1 + 1 == kids(at(self.root(), &q0), "attached").len()
                    {
                        return;
                    }
                }
                self.mark();
                let mut moved = Vec::new();
                for gid in &valid {
                    if let Some(mut n) = self.remove(gid) {
                        n.as_object_mut().unwrap().remove("position");
                        if let Some(q) = self.path_to(&target) {
                            append(at_mut(self.root_mut(), &q), "attached", n);
                            moved.push(gid.clone());
                        }
                    }
                }
                if !moved.is_empty() {
                    self.selected = if moved.contains(&id) { id } else { moved[0].clone() };
                    self.selection = moved;
                    self.selection_anchor = None;
                    self.rel = None;
                    self.edit = None;
                }
            }
            Action::Toggle(id) => self.fold_selection(&[id], false),
            Action::AddCallout(id) => {
                let Some(p) = self.path_to(&id) else { return; };
                if p.last().is_some_and(|g| g.0 == "callout") || !can_append(at(self.root(), &p), "callout") { return; }
                let co = document::topic("标注");
                let cid = text(&co, "id").to_owned();
                self.mark();
                append(at_mut(self.root_mut(), &p), "callout", co);
                self.pick(cid);
            }
            Action::InsertImage(id) => {
                self.pick(id);
                self.insert_local_image();
            }
            Action::EditField(id, field) => {
                self.pick(id);
                self.field(field);
            }
            Action::OpenLink(id) => {
                if let Some(p) = self.path_to(&id) {
                    let href = text(at(self.root(), &p), "href").to_owned();
                    if let Some(target) = href.strip_prefix("xmind:#") {
                        if self.path_to(target).is_some() {
                            self.pick(target.to_owned());
                            self.canvas.center_on = Some(target.to_owned());
                        }
                    } else if href.starts_with("http://") || href.starts_with("https://") || href.starts_with("file://") {
                        #[cfg(target_os = "macos")]
                        let _ = std::process::Command::new("open").arg(&href).spawn();
                        #[cfg(target_os = "windows")]
                        let _ = std::process::Command::new("cmd").args(["/C", "start", "", &href]).spawn();
                        #[cfg(all(unix, not(target_os = "macos")))]
                        let _ = std::process::Command::new("xdg-open").arg(&href).spawn();
                    }
                }
            }
            Action::CopyStyle(id) => {
                if let Some(p) = self.path_to(&id) {
                    self.style_clipboard = Some(at(self.root(), &p)["style"]["properties"].clone());
                }
            }
            Action::PasteStyle(id) => {
                self.pick(id);
                if let Some(props) = self.style_clipboard.clone() {
                    self.set_properties(props);
                }
            }
            Action::ResetStyle(id) => {
                self.pick(id);
                self.set_properties(Value::Null);
            }
            Action::ToggleScope(id) => {
                self.pick_single();
                if self.scope.as_deref() == Some(id.as_str()) {
                    self.scope = None;
                } else if id != root_id(self.sheet()) {
                    self.scope = Some(id);
                }
                self.canvas.fit();
            }
            Action::SortChildren(id) => {
                let Some(p) = self.path_to(&id) else { return; };
                let Some(arr) = at(self.root(), &p)["children"]["attached"].as_array() else { return; };
                if arr.len() <= 1 || at(self.root(), &p)["summaries"].as_array().is_some_and(|a| !a.is_empty()) {
                    return;
                }
                self.mark();
                if let Some(arr) = at_mut(self.root_mut(), &p)["children"]["attached"].as_array_mut() {
                    arr.sort_by(|a, b| text(a, "title").cmp(text(b, "title")));
                }
            }
            Action::EditRelation(rid) => {
                self.editing_rel = Some(rid);
                self.field("联系线文字");
            }
            Action::DeleteRelation(rid) => {
                if self.sheet()["relationships"].as_array().is_some_and(|a| a.iter().any(|r| r["id"] == rid)) {
                    self.mark();
                    if let Some(rs) = self.doc.sheets[self.index]["relationships"].as_array_mut() {
                        rs.retain(|r| r["id"] != rid);
                    }
                }
            }
            Action::MoveRelationControl(rid, c0, c1) => {
                if let Some(idx) = self.sheet()["relationships"].as_array().and_then(|a| a.iter().position(|r| r["id"] == rid)) {
                    self.mark();
                    self.doc.sheets[self.index]["relationships"][idx]["controlPoints"] = json!({
                        "0": {"x": c0[0], "y": c0[1]},
                        "1": {"x": c1[0], "y": c1[1]}
                    });
                }
            }
            Action::StyleRelation(rid, key, val) => {
                if let Some(idx) = self.sheet()["relationships"].as_array().and_then(|a| a.iter().position(|r| r["id"] == rid)) {
                    self.mark();
                    self.doc.sheets[self.index]["relationships"][idx]["style"]["properties"][key] = json!(val);
                }
            }
            Action::FlipRelation(rid) => {
                if let Some(idx) = self.sheet()["relationships"].as_array().and_then(|a| a.iter().position(|r| r["id"] == rid)) {
                    self.mark();
                    let rel = &mut self.doc.sheets[self.index]["relationships"][idx];
                    let e1 = rel["end1Id"].clone();
                    let e2 = rel["end2Id"].clone();
                    rel["end1Id"] = e2;
                    rel["end2Id"] = e1;
                }
            }
            Action::ResetRelationControl(rid) => {
                if let Some(idx) = self.sheet()["relationships"].as_array().and_then(|a| a.iter().position(|r| r["id"] == rid)) {
                    self.mark();
                    if let Some(obj) = self.doc.sheets[self.index]["relationships"][idx].as_object_mut() {
                        obj.remove("controlPoints");
                    }
                }
            }
        }
    }
    fn fold_to_level(&mut self, level: usize) {
        use std::collections::HashMap;
        fn collect(node: &Value, path: &mut Path, depth_left: usize, states: &mut HashMap<Path, bool>) {
            states.insert(path.clone(), depth_left == 0);
            if depth_left > 0 {
                for (i, child) in kids(node, "attached").iter().enumerate() {
                    path.push(("attached", i));
                    collect(child, path, depth_left - 1, states);
                    path.pop();
                }
            }
        }
        // Overlapping walks may disagree; the last selected root wins for each visited topic.
        let mut states = HashMap::new();
        for id in &self.selection {
            if let Some(mut path) = self.path_to(id) {
                collect(at(self.root(), &path), &mut path, level, &mut states);
            }
        }
        states.retain(|path, fold| {
            let node = at(self.root(), path);
            if *fold { node["branch"] != "folded" } else { node.get("branch").is_some() }
        });
        if states.is_empty() { return; }
        self.mark();
        for (path, fold) in states {
            let node = at_mut(self.root_mut(), &path);
            if fold { node["branch"] = json!("folded"); }
            else if let Some(attrs) = node.as_object_mut() { attrs.remove("branch"); }
        }
    }
    fn fold(&mut self, id: &str, recursive: bool) {
        let Some(p) = self.path_to(id) else {
            return;
        };
        let n = at(self.root(), &p);
        fn foldable(n: &Value) -> bool {
            ["attached", "detached"]
                .iter()
                .any(|g| !kids(n, g).is_empty())
        }
        let mut branches = vec![];
        if recursive && p.is_empty() {
            for g in ["attached", "detached"] {
                branches.extend(kids(n, g).iter().filter(|c| foldable(c)));
            }
        } else if foldable(n) {
            branches.push(n);
        }
        if branches.is_empty() {
            return;
        }
        let fold = branches.iter().any(|c| c["branch"] != "folded");
        let mut targets = vec![];
        fn collect(n: &Value, deep: bool, out: &mut Vec<(String, bool)>) {
            if foldable(n) {
                out.push((text(n, "id").into(), n["branch"] == "folded"));
            }
            if deep {
                for g in GROUPS {
                    for c in kids(n, g) {
                        collect(c, true, out);
                    }
                }
            }
        }
        for b in branches {
            if (b["branch"] == "folded") != fold {
                collect(b, recursive, &mut targets);
            }
        }
        self.mark();
        for (id, was) in targets {
            if was != fold {
                if let Some(p) = self.path_to(&id) {
                    let n = at_mut(self.root_mut(), &p);
                    if fold {
                        n["branch"] = json!("folded");
                    } else {
                        n.as_object_mut().unwrap().remove("branch");
                    }
                }
            }
        }
    }
    fn set_zoom(&mut self, z: f32) {
        let old = self.canvas.zoom;
        if old.is_finite() && old > 0. {
            self.canvas.pan *= z / old;
        }
        self.canvas.zoom = z;
    }
    pub fn zoom_step(&mut self, up: bool) {
        const STOPS: [f32; 11] = [0.1, 0.2, 0.5, 0.8, 1., 1.2, 1.5, 2., 3., 4., 5.];
        let z = self.canvas.zoom;
        let next = if up {
            STOPS.into_iter().find(|s| *s > z)
        } else {
            STOPS.into_iter().rev().find(|s| *s < z)
        };
        if let Some(z) = next {
            self.set_zoom(z);
        }
    }
    fn effective_at(&self, p: &Path, key: &str) -> Option<&Value> {
        let n = at(self.root(), p);
        let theme = &self.sheet()["theme"];
        let role = match p.last() {
            None => "centralTopic",
            Some(("summary", _)) => "summaryTopic",
            Some(("callout", _)) => "calloutTopic",
            Some(("detached", _)) => "floatingTopic",
            Some(_) if p.len() == 1 => "mainTopic",
            _ => "subTopic",
        };
        std::iter::once(&n["style"])
            .chain(text(n, "class").split_whitespace().rev().map(|c| &theme[c]))
            .chain([&theme[role], &theme["global"]])
            .filter_map(|s| s["properties"].get(key))
            .find(|v| !v.is_null() && !matches!(v.as_str(), Some("auto" | "inherited" | "inherit")))
    }
    fn set_properties(&mut self, props: Value) {
        let ids = self.selection_ids();
        if ids.is_empty() || !(props.is_object() || props.is_null()) {
            return;
        }
        if ids.iter().all(|id| {
            let n = self.path_to(id).map(|p| at(self.root(), &p));
            n.is_some_and(|n| n["style"]["properties"] == props && !(props.is_null() && n.get("style").is_some()))
        }) {
            return;
        }
        if ids.iter().any(|id| self.path_to(id).is_some_and(|p| {
            let style = &at(self.root(), &p)["style"];
            !(style.is_null() || style.is_object())
        })) {
            return;
        }
        self.mark();
        for id in ids {
            let Some(path) = self.path_to(&id) else { continue; };
            let n = at_mut(self.root_mut(), &path);
            if props.is_null() {
                n.as_object_mut().unwrap().remove("style");
            } else {
                let s = &mut n["style"];
                if s["id"].is_null() { s["id"] = document::topic("")["id"].clone(); }
                s["properties"] = props.clone();
            }
        }
    }
    fn format_key(&mut self, k: Key) {
        let prop = match k {
            Key::B => "fo:font-weight",
            Key::I => "fo:font-style",
            Key::U => "fo:text-decoration",
            Key::Period | Key::Comma => {
                self.resize_titles(k == Key::Period);
                return;
            }
            _ => return,
        };
        let Some(path) = self.path_to(&self.selected) else { return; };
        let effective = self.effective_at(&path, prop);
        let v = effective.and_then(Value::as_str).unwrap_or("");
        let val = match k {
            Key::B => json!(if matches!(v, "bold" | "bolder")
                || v.parse::<u32>()
                    .ok()
                    .or_else(|| effective?.as_u64()?.try_into().ok())
                    .is_some_and(|n| n >= 600)
            {
                "normal"
            } else {
                "bold"
            }),
            Key::I => json!(if matches!(v, "italic" | "oblique") {
                "normal"
            } else {
                "italic"
            }),
            Key::U => {
                let mut parts: Vec<_> = v
                    .split_whitespace()
                    .filter(|s| *s != "none" && *s != "underline")
                    .collect();
                if !v.split_whitespace().any(|s| s == "underline") {
                    parts.push("underline");
                }
                json!(if parts.is_empty() {
                    "none".into()
                } else {
                    parts.join(" ")
                })
            }
            _ => unreachable!(),
        };
        self.patch_property(prop,val);
    }
    fn patch_property(&mut self, key:&str, value:Value) {
        self.patch_each_property(key, |_, _| Some(value.clone()));
    }
    fn resize_titles(&mut self, increase: bool) {
        const SIZE: &str = "fo:font-size";
        self.patch_each_property(SIZE, |editor, path| {
            let effective = editor.effective_at(path, SIZE);
            let raw = effective.and_then(Value::as_str).unwrap_or("");
            let size = raw.trim_end_matches("pt").trim_end_matches("px").parse::<f64>().ok()
                .or_else(|| effective?.as_f64())
                .unwrap_or(match path.len() { 0 => 18., 1 => 12.75, _ => 11.25 });
            let size = if raw.ends_with("px") { size * 0.75 } else { size };
            if !size.is_finite() { return None; }
            let next = if increase { (size + 2.).min(60.).max(size) }
                       else { (size - 2.).max(8.).min(size) };
            Some(json!(format!("{next}pt")))
        });
    }
    fn patch_each_property(&mut self, key: &str, value_at: impl Fn(&Self, &Path) -> Option<Value>) {
        let mut paths = Vec::new();
        for id in &self.selection {
            let Some(path)=self.path_to(id) else {continue};
            let style=&at(self.root(),&path)["style"];
            let props=&style["properties"];
            if !(style.is_object() || style.is_null()) || !(props.is_object() || props.is_null()) {return;}
            if let Some(value) = value_at(self, &path) {
                if props[key] != value { paths.push((path, value)); }
            }
        }
        if paths.is_empty() {return;}
        self.mark();
        for (path, value) in paths {
            let style=&mut at_mut(self.root_mut(),&path)["style"];
            if style["id"].is_null() {style["id"]=document::topic("")["id"].clone(); style["type"]=json!("topic");}
            style["properties"][key]=value;
        }
    }
    fn sync_settings(&mut self) {
        self.canvas.layout = match text(self.root(), "structureClass") {
            "org.xmind.ui.logic.right" => 1,
            "org.xmind.ui.logic.left" => 2,
            _ => 0,
        };
        self.canvas.palette = self.sheet()["branchbookPalette"]
            .as_u64()
            .unwrap_or(0)
            .min(3) as usize;
    }
    #[allow(dead_code)]
    pub fn layout(&mut self, k: usize) {
        self.mark();
        self.canvas.layout = k;
        self.root_mut()["structureClass"] = json!(
            [
                "org.xmind.ui.map.clockwise",
                "org.xmind.ui.logic.right",
                "org.xmind.ui.logic.left"
            ][k]
        );
        self.canvas.fit();
    }
    pub fn set_structure(&mut self, class: Option<&str>) {
        let Some(path) = self.path_to(&self.selected) else { return; };
        let is_root = path.is_empty();
        if is_root && class.is_none() { return; }
        self.mark();
        if let Some(c) = class {
            at_mut(self.root_mut(), &path)["structureClass"] = json!(c);
            if is_root {
                self.canvas.layout = match c {
                    "org.xmind.ui.logic.right" => 1,
                    "org.xmind.ui.logic.left" => 2,
                    _ => 0,
                };
                self.canvas.fit();
            }
        } else if let Some(obj) = at_mut(self.root_mut(), &path).as_object_mut() {
            obj.remove("structureClass");
        }
    }
    pub fn fill(&mut self, color: &str) {
        self.patch_property("svg:fill",json!(color));
    }
    pub fn activate_sheet(&mut self, k: usize) {
        if k >= self.doc.sheets.len() {
            return;
        }
        self.scope = None;
        self.zone_tool = Default::default();
        self.index = k;
        self.selected = root_id(self.sheet());
        self.selection = vec![self.selected.clone()];
        self.selection_anchor = None;
        self.edit = None;
        self.rel = None;
        self.canvas = Default::default();
        self.sync_settings();
    }
    pub fn add_sheet(&mut self) {
        self.mark();
        self.doc.sheets.push(document::sheet(&format!(
            "画布 {}",
            self.doc.sheets.len() + 1
        )));
        self.activate_sheet(self.doc.sheets.len() - 1);
    }
    pub fn duplicate_sheet(&mut self, k: usize) {
        if k >= self.doc.sheets.len() { return; }
        let mut copy = self.doc.sheets[k].clone();
        copy["id"] = document::topic("")["id"].clone();
        let old_title = text(&copy, "title");
        copy["title"] = json!(format!("{} 副本", if old_title.is_empty() { "画布" } else { old_title }));
        if duplicate::renew_branch(&mut copy["rootTopic"]).is_none() { return; }
        self.mark();
        self.doc.sheets.insert(k + 1, copy);
        self.activate_sheet(k + 1);
    }
    pub fn delete_sheet(&mut self, k: usize) {
        if self.doc.sheets.len() <= 1 || k >= self.doc.sheets.len() { return; }
        self.mark();
        self.doc.sheets.remove(k);
        let next = k.min(self.doc.sheets.len() - 1);
        self.activate_sheet(next);
    }
    pub fn move_sheet(&mut self, from: usize, to: usize) {
        let len = self.doc.sheets.len();
        if from >= len || to >= len || from == to { return; }
        self.mark();
        let s = self.doc.sheets.remove(from);
        self.doc.sheets.insert(to, s);
        if self.index == from {
            self.index = to;
        } else if from < self.index && self.index <= to {
            self.index -= 1;
        } else if to <= self.index && self.index < from {
            self.index += 1;
        }
    }
    pub fn move_sibling_step(&mut self, id: &str, delta: isize) {
        let Some(mut p) = self.path_to(id) else { return; };
        let Some(("attached", idx)) = p.pop() else { return; };
        let len = kids(at(self.root(), &p), "attached").len();
        let next = idx as isize + delta;
        if next < 0 || next as usize >= len { return; }
        let target_id = text(&kids(at(self.root(), &p), "attached")[next as usize], "id").to_owned();
        self.apply(Action::Beside(id.to_owned(), target_id, delta > 0));
    }
    pub fn indent_topic(&mut self, id: &str) {
        let Some(mut p) = self.path_to(id) else { return; };
        let Some(("attached", idx)) = p.pop() else { return; };
        if idx == 0 { return; }
        let prev_id = text(&kids(at(self.root(), &p), "attached")[idx - 1], "id").to_owned();
        self.apply(Action::Reparent(id.to_owned(), prev_id));
    }
    pub fn outdent_topic(&mut self, id: &str) {
        let Some(mut p) = self.path_to(id) else { return; };
        if p.len() < 2 { return; }
        let Some(("attached", _)) = p.pop() else { return; };
        let Some(("attached", parent_idx)) = p.pop() else { return; };
        let parent_id = text(&kids(at(self.root(), &p), "attached")[parent_idx], "id").to_owned();
        self.apply(Action::Beside(id.to_owned(), parent_id, true));
    }
    pub fn insert_local_image(&mut self) {
        let Some(path) = rfd::FileDialog::new().add_filter("图片", &["png", "jpg", "jpeg"]).pick_file() else { return; };
        let Ok(img) = image::open(&path) else {
            self.message = "无法读取图片文件".into();
            return;
        };
        let img = if img.width() > 1200 || img.height() > 1200 { img.thumbnail(1200, 1200) } else { img };
        let (w, h) = (img.width() as f32, img.height() as f32);
        let disp_w = w.min(240.).max(40.);
        let disp_h = (disp_w * (h / w.max(1.))).round();
        let Ok(src) = self.doc.embed_art(img.to_rgba8()) else {
            self.message = "嵌入图片失败".into();
            return;
        };
        self.mark();
        self.current_mut()["image"] = json!({"src": src, "width": disp_w.round(), "height": disp_h, "align": "top"});
    }
    pub fn attach_file(&mut self) {
        let Some(path) = rfd::FileDialog::new().pick_file() else { return; };
        let Ok(bytes) = std::fs::read(&path) else {
            self.message = "无法读取附件".into();
            return;
        };
        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("attachment").to_owned();
        let src = match self.doc.embed_attachment(&name, bytes) {
            Ok(s) => s,
            Err(e) => { self.message = e; return; }
        };
        self.mark();
        let arr = list(self.current_mut(), "attachments");
        arr.push(json!({"name": name, "src": src}));
    }
    pub fn field(&mut self, k: &'static str) {
        self.field = k;
        self.draft = match k {
            "备注" => self
                .node()
                .pointer("/notes/plain/content")
                .and_then(Value::as_str)
                .unwrap_or("")
                .into(),
            "标签" => self.node()["labels"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join("，")
                })
                .unwrap_or_default(),
            "超链接" => text(self.node(), "href").into(),
            "公式" => self.node()["extensions"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|e| e["provider"] == "org.xmind.ui.equation")
                .and_then(|e| e["content"]["formula"].as_str())
                .unwrap_or("")
                .into(),
            "联系线文字" => self.editing_rel.as_deref()
                .and_then(|rid| self.sheet()["relationships"].as_array()?.iter().find(|r| r["id"] == rid))
                .and_then(|r| r["title"].as_str())
                .unwrap_or("")
                .into(),
            _ => text(self.sheet(), "title").into(),
        };
        self.panel = Panel::Notes;
    }
    pub fn apply_field(&mut self) {
        self.mark();
        let s = self.draft.clone();
        match self.field {
            "备注" => {
                let n = self.current_mut();
                n["notes"] = json!({"plain":{"content":s}});
            }
            "标签" => {
                self.current_mut()["labels"] = json!(s
                    .split(['，', ','])
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>())
            }
            "超链接" => {
                let trimmed = s.trim();
                if trimmed.is_empty() {
                    if let Some(obj) = self.current_mut().as_object_mut() { obj.remove("href"); }
                } else {
                    self.current_mut()["href"] = json!(trimmed);
                }
            }
            "公式" => {
                let trimmed = s.trim();
                let n = self.current_mut();
                let exts = list(n, "extensions");
                if trimmed.is_empty() {
                    exts.retain(|e| e["provider"] != "org.xmind.ui.equation");
                } else if let Some(existing) = exts.iter_mut().find(|e| e["provider"] == "org.xmind.ui.equation") {
                    existing["content"] = json!({"formula": trimmed});
                } else {
                    exts.push(json!({"provider":"org.xmind.ui.equation","content":{"formula":trimmed}}));
                }
            }
            "联系线文字" => {
                if let Some(rid) = self.editing_rel.take() {
                    if let Some(idx) = self.sheet()["relationships"].as_array().and_then(|a| a.iter().position(|r| r["id"] == rid)) {
                        self.doc.sheets[self.index]["relationships"][idx]["title"] = json!(s);
                    }
                }
            }
            _ => self.doc.sheets[self.index]["title"] = json!(s),
        }
        self.panel = Panel::None;
    }
    pub fn confirm(&self) -> bool {
        !self.dirty
            || matches!(rfd::MessageDialog::new().set_title("放弃未保存的修改？").set_description("当前导图尚未保存。").set_buttons(rfd::MessageButtons::OkCancelCustom("放弃修改".into(),"返回编辑".into())).show(),rfd::MessageDialogResult::Custom(s) if s=="放弃修改")
    }
    pub fn reset(&mut self, doc: Document, path: Option<PathBuf>) {
        self.doc = doc;
        self.path = path;
        self.imported = self.path.is_some();
        self.dirty = false;
        self.undo.clear();
        self.redo.clear();
        self.panel = Panel::None;
        self.left = LeftPanel::Closed;
        self.md_sync = None;
        self.md_conflict = None;
        self.message.clear();
        self.activate_sheet(0);
    }
    pub fn load(&mut self, p: PathBuf) {
        let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
        let fallback = p.file_stem().and_then(|s| s.to_str()).unwrap_or("导入导图");
        if matches!(ext.as_str(), "md" | "markdown") {
            match std::fs::read_to_string(&p) {
                Ok(text) => {
                    let (doc, frontmatter) = crate::md_sync::parse_markdown_file(&text, fallback);
                    if doc.sheets.is_empty() {
                        self.message = "文件没有画布".into();
                        return;
                    }
                    if self.confirm() {
                        let mtime = crate::md_sync::file_mtime(&p);
                        let hash = crate::md_sync::content_hash(&text);
                        self.reset(doc, Some(p.clone()));
                        self.imported = false;
                        self.dirty = false;
                        self.md_sync = Some(crate::md_sync::MarkdownSource {
                            path: p,
                            frontmatter,
                            last_mtime: mtime,
                            last_hash: hash,
                        });
                        self.last_md_poll = std::time::Instant::now();
                        self.message = "已以 Markdown 双向同步模式打开".into();
                    }
                }
                Err(e) => self.message = format!("打开失败：{}: {e}", p.display()),
            }
            return;
        }
        let loaded = match ext.as_str() {
            "opml" => std::fs::read_to_string(&p)
                .map_err(|e| format!("{}: {e}", p.display()))
                .and_then(|s| crate::import::import_opml(&s, fallback)),
            "mm" => std::fs::read_to_string(&p)
                .map_err(|e| format!("{}: {e}", p.display()))
                .and_then(|s| crate::import::import_freemind(&s, fallback)),
            _ => Document::open(&p),
        };
        let is_xmind = matches!(ext.as_str(), "" | "xmind" | "mindcraft");
        match loaded {
            Ok(doc) if !doc.sheets.is_empty() => {
                if self.confirm() {
                    self.reset(doc, if is_xmind { Some(p) } else { None });
                    if !is_xmind { self.dirty = true; }
                }
            }
            Ok(_) => self.message = "文件没有画布".into(),
            Err(e) => self.message = format!("打开失败：{e}"),
        }
    }
    pub fn poll_markdown_sync(&mut self) {
        if self.md_sync.is_none() || self.md_conflict.is_some() || self.last_md_poll.elapsed().as_secs_f32() < 1.0 {
            return;
        }
        self.last_md_poll = std::time::Instant::now();
        let Some(src) = self.md_sync.as_ref() else { return; };
        let Some((text, mtime, hash)) = crate::md_sync::poll_external_change(src) else { return; };
        if self.dirty {
            self.md_conflict = Some((text, mtime, hash));
            self.message = "检测到外部 Markdown 修改，请选择同步方式".into();
        } else {
            self.apply_external_markdown(text, mtime, hash);
            self.message = "检测到外部修改，已自动刷新 Markdown".into();
        }
    }
    pub fn apply_external_markdown(&mut self, text: String, mtime: Option<std::time::SystemTime>, hash: u64) {
        let Some(fallback) = self.md_sync.as_ref().map(|s| {
            s.path.file_stem().and_then(|n| n.to_str()).unwrap_or("Markdown").to_owned()
        }) else { return; };
        let (doc, fm) = crate::md_sync::parse_markdown_file(&text, &fallback);
        if doc.sheets.is_empty() {
            return;
        }
        let prev_sel = self.selected.clone();
        self.doc = doc;
        self.index = 0;
        self.dirty = false;
        self.edit = None;
        self.undo.clear();
        self.redo.clear();
        if self.path_to(&prev_sel).is_some() {
            self.selected = prev_sel;
        } else {
            self.selected = root_id(&self.doc.sheets[0]);
        }
        self.selection = vec![self.selected.clone()];
        if let Some(src) = self.md_sync.as_mut() {
            src.frontmatter = fm;
            src.last_mtime = mtime;
            src.last_hash = hash;
        }
    }
    pub fn open(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("支持的导图", &["xmind", "mindcraft", "md", "opml", "mm"])
            .pick_file()
        {
            self.load(p)
        }
    }
    pub fn import_external(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Markdown / OPML / FreeMind", &["md", "markdown", "opml", "mm"])
            .pick_file()
        {
            self.load(p)
        }
    }
    pub fn export_file(&mut self, ctx: &egui::Context, ext: &str) {
        let title = self
            .path
            .as_ref()
            .and_then(|p| p.file_stem())
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| text(self.root(), "title"));
        let title = if title.is_empty() { "MindCraft" } else { title };
        let save_ext = if ext == "pdf-all" { "pdf" } else { ext };
        let Some(dest) = rfd::FileDialog::new()
            .add_filter(save_ext.to_ascii_uppercase(), &[save_ext])
            .set_file_name(format!("{title}.{save_ext}"))
            .save_file()
        else {
            return;
        };
        if ext == "md" {
            let stem = dest
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("MindCraft");
            let asset_dir_name = format!("{stem}_assets");
            let (md, assets) = crate::export::to_markdown_with_assets(&self.doc, Some(self.index), &asset_dir_name);
            let mut res = std::fs::write(&dest, md.into_bytes()).map_err(|e| e.to_string());
            if res.is_ok() && !assets.is_empty() {
                if let Some(parent) = dest.parent() {
                    let asset_dir = parent.join(&asset_dir_name);
                    res = std::fs::create_dir_all(&asset_dir).map_err(|e| e.to_string());
                    if res.is_ok() {
                        for (fname, bytes) in &assets {
                            if let Err(e) = std::fs::write(asset_dir.join(fname), bytes) {
                                res = Err(e.to_string());
                                break;
                            }
                        }
                    }
                }
            }
            match res {
                Ok(()) => {
                    let fname = dest.file_name().and_then(|s| s.to_str()).unwrap_or("");
                    self.message = if assets.is_empty() {
                        format!("已导出 {fname}")
                    } else {
                        format!("已导出 {fname}（含 {} 张图片）", assets.len())
                    };
                }
                Err(e) => self.message = format!("导出失败：{e}"),
            }
            return;
        }
        let result: Result<Vec<u8>, String> = match ext {
            "opml" => Ok(crate::export::to_opml(&self.doc).into_bytes()),
            "svg" => Ok(crate::export::to_svg_ex(ctx, self.sheet(), self.canvas.layout, self.canvas.palette, self.export_expand_folded).into_bytes()),
            "png" => crate::export::to_png_ex(ctx, self.sheet(), &self.doc, self.canvas.layout, self.canvas.palette, self.export_scale, self.export_transparent_bg, self.export_expand_folded),
            "pdf" => crate::export::to_pdf_ex(ctx, self.sheet(), &self.doc, self.canvas.layout, self.canvas.palette, self.export_expand_folded),
            "pdf-all" => crate::export::to_pdf_all_sheets(ctx, &self.doc, self.canvas.layout, self.canvas.palette, self.export_expand_folded),
            "docx" => crate::export::to_docx(&self.doc),
            "xlsx" => crate::export::to_xlsx(&self.doc),
            "pptx" => crate::export::to_pptx(&self.doc),
            _ => Err("不支持的导出格式".into()),
        };
        match result.and_then(|bytes| std::fs::write(&dest, bytes).map_err(|e| e.to_string())) {
            Ok(()) => self.message = format!("已导出 {}", dest.file_name().and_then(|s| s.to_str()).unwrap_or("")),
            Err(e) => self.message = format!("导出失败：{e}"),
        }
    }
    pub fn maybe_autosave(&mut self) {
        if !self.auto_save || !self.dirty || self.shot.is_some() || self.last_autosave.elapsed().as_secs() < self.auto_save_secs.max(5) {
            return;
        }
        self.last_autosave = std::time::Instant::now();
        if let Some(dir) = crate::recovery::default_dir() {
            let _ = crate::recovery::write_snapshot(&dir, &self.doc, self.path.as_deref());
        }
    }
    pub fn clear_autosave(&self) {
        if let Some(dir) = crate::recovery::default_dir() {
            crate::recovery::clear_snapshot(&dir);
        }
    }
    pub fn new_doc(&mut self) {
        if self.confirm() {
            self.clear_autosave();
            self.reset(Document::blank(), None);
            self.canvas.layout = self.default_layout;
            self.canvas.palette = self.default_palette;
        }
    }
    pub fn save(&mut self, as_copy: bool) {
        if let Some(s) = self.edit.take() {
            self.apply(Action::Commit(self.selected.clone(), s));
        }
        if !as_copy && !self.doc_has_freeform() {
            if let Some(src) = self.md_sync.as_mut() {
                match crate::md_sync::write_markdown_back(&self.doc, src) {
                    Ok(imgs) => {
                        self.dirty = false;
                        self.just_saved = Some(src.path.clone());
                        self.clear_autosave();
                        self.message = if imgs == 0 {
                            "已双向回写 Markdown".into()
                        } else {
                            format!("已双向回写 Markdown（含 {imgs} 张图片）")
                        };
                    }
                    Err(e) => self.message = format!("回写失败：{e}"),
                }
                return;
            }
        }
        let target_ext = self.save_extension();
        let force_new_ext = self.doc_has_freeform()
            && self.path.as_ref().is_some_and(|p| p.extension().and_then(|s| s.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("xmind")));
        let dest = if as_copy || self.path.is_none() || self.imported || force_new_ext {
            let title = self
                .path
                .as_ref()
                .and_then(|p| p.file_stem())
                .and_then(|s| s.to_str())
                .unwrap_or(text(self.root(), "title"));
            let suffix = if self.imported { " 副本" } else { "" };
            let filter_name = if target_ext == "mindcraft" { "MindCraft 自由导图" } else { "思维导图" };
            rfd::FileDialog::new()
                .add_filter(filter_name, &[target_ext])
                .set_file_name(format!("{title}{suffix}.{target_ext}"))
                .save_file()
        } else {
            self.path.clone()
        };
        if let Some(p) = dest {
            let thumb = if self.save_thumbnail {
                self.doc.sheets.first().and_then(|s| {
                    crate::export::to_thumbnail_png(s, &self.doc, self.canvas.layout, self.canvas.palette)
                })
            } else {
                None
            };
            match self.doc.save_with_thumbnail(&p, thumb.as_deref()) {
                Ok(()) => {
                    self.path = Some(p.clone());
                    self.just_saved = Some(p);
                    self.imported = false;
                    self.dirty = false;
                    self.clear_autosave();
                    self.message = "已保存".into();
                }
                Err(e) => self.message = format!("保存失败：{e}"),
            }
        }
    }
    pub fn relation(&mut self) {
        self.rel = Some(self.selected.clone());
        self.message = "请选择联系线的另一端".into();
    }
    pub fn nav(&mut self, k: Key) {
        let scoped = self.scoped_sheet();
        let sheet = scoped.as_ref().unwrap_or(&self.doc.sheets[self.index]);
        if let Some(id) = self.canvas.arrow_target(sheet, &self.selected, k) {
            self.pick(id);
        }
    }
    fn paste(&mut self, s: &str) {
        let Some(path) = self.path_to(&self.selected) else {
            return;
        };
        if path.last().is_some_and(|g| g.0 == "callout") || !can_append(self.node(), "attached") {
            return;
        }
        let nodes: Vec<Value> = if let Some((_, copied)) = self.clipboard.as_ref().filter(|(t, _)| t == s) {
            let mut out = Vec::with_capacity(copied.len());
            for item in copied {
                let mut n = item.clone();
                if duplicate::renew_branch(&mut n).is_none() {
                    return;
                }
                if let Some(obj) = n.as_object_mut() {
                    obj.remove("position");
                }
                out.push(n);
            }
            out
        } else {
            crate::import::parse_indented_text(s)
        };
        if nodes.is_empty() {
            return;
        }
        let pasted_ids: Vec<String> = nodes.iter().map(|n| text(n, "id").to_owned()).collect();
        self.mark();
        for n in nodes {
            append(self.current_mut(), "attached", n);
        }
        self.selected = pasted_ids[0].clone();
        self.selection = pasted_ids;
        self.selection_anchor = None;
        self.rel = None;
    }
    pub fn keys(&mut self, ctx: &egui::Context) {
        use egui::{Event, ImeEvent};
        if !matches!(self.zone_tool, zones::Tool::Idle) {
            if self.outline || (self.zone_active() && ctx.input_mut(|i|i.consume_key(egui::Modifiers::NONE, Key::Escape))) {
                self.zone_tool = Default::default();
            }
            return;
        }
        if self.edit.is_none() {
            self.canvas.release_title_focus(ctx);
        }
        let events = ctx.input(|i| i.events.clone());
        let title_input = !self.outline && (self.edit.is_some() || !ctx.wants_keyboard_input());
        // A backend may deliver the physical confirmation key on either side of Commit.
        let candidate_frame = title_input && (self.canvas.title_composing || events.iter().any(|e|
            matches!(e, Event::Ime(ImeEvent::Preedit(s) | ImeEvent::Commit(s)) if !s.is_empty())
        ));
        if title_input {
            for event in &events {
                match event {
                    Event::Ime(ImeEvent::Preedit(s)) if !s.is_empty() => self.canvas.title_composing = true,
                    Event::Ime(ImeEvent::Commit(_) | ImeEvent::Disabled) | Event::WindowFocused(false) => self.canvas.title_composing = false,
                    _ => {}
                }
            }
        } else {
            self.canvas.title_composing = false;
        }
        let mut used = vec![false; events.len()];
        let mut paired = None;
        for (index, ev) in events.iter().enumerate() {
            if let Some(text) = paired.take() {
                if matches!(ev,Event::Text(s) if s==text) {
                    used[index] = true;
                    continue;
                }
            }
            let busy = self.edit.is_some() || ctx.wants_keyboard_input();
            let id = self.selected.clone();
            match ev {
                Event::Key {
                    key,
                    pressed: true,
                    modifiers: m,
                    repeat, ..
                } => {
                    let k = *key;
                    if candidate_frame && !m.command && matches!(k, Key::Enter | Key::Space | Key::Tab) {
                        used[index] = true;
                        if k == Key::Space { paired = Some(" "); }
                        continue;
                    }
                    match (k, m.command, m.alt, m.shift) {
                        (Key::S, true, false, shift) if self.edit.is_some() && !self.outline => {
                            self.canvas.save_after_edit = Some(shift);
                        }
                        (Key::S, true, false, shift) => self.save(shift),
                        (Key::O, true, false, false) => self.open(),
                        (Key::N, true, false, false) => self.new_doc(),
                        (Key::F, true, false, false) => self.toggle_search(),
                        (Key::Escape, false, false, false) if self.edit.is_none() => {
                            self.pick_single();
                            self.canvas.cancel_drag();
                            self.panel = Panel::None;
                            self.left = LeftPanel::Closed;
                            self.rel = None;
                            self.message.clear();
                            self.focus = false;
                            self.zen_started = None;
                            self.gantt = false;
                        }
                        (Key::Enter | Key::Tab, false, false, _) if *repeat && (self.edit.is_some() || !busy) => {},
                        _ if busy => continue,
                        (Key::OpenBracket | Key::OpenCurlyBracket | Key::CloseBracket | Key::CloseCurlyBracket, true, false, true) => {
                            let count = self.doc.sheets.len();
                            if count > 1 {
                                let step = if matches!(k, Key::OpenBracket | Key::OpenCurlyBracket) { count - 1 } else { 1 };
                                self.activate_sheet((self.index + step) % count);
                            }
                        }
                        (Key::Z, true, false, shift) => self.history(!shift),
                        (Key::Tab | Key::Insert, false, false, false) => {
                            self.apply(Action::Child(id))
                        }
                        (Key::Enter, true, false, false) => self.insert(id, 2),
                        (Key::Enter, false, false, true) => self.insert(id, -1),
                        (Key::Enter, false, false, false) => self.apply(Action::Sibling(id)),
                        (Key::Space | Key::F2, false, false, false) => {
                            self.start_edit();
                            if k == Key::Space {
                                paired = Some(" ");
                            }
                        }
                         (Key::Backspace | Key::Delete, false, false, false) => {
                             self.apply(if self.selection.len() > 1 { Action::DeleteMany(self.selection.clone()) } else { Action::Delete(id) })
                         }
                        (
                            Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight,
                            false,
                            false,
                            false,
                         ) => self.nav(k),
                         (
                             Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight,
                             false,
                             false,
                             true,
                         ) => self.extend_navigation(k),
                        (Key::ArrowUp|Key::ArrowDown,false,true,false) => {
                            let scoped=self.scoped_sheet();
                            if let Some(action)=self.canvas.reorder_step(scoped.as_ref().unwrap_or(self.sheet()),&id,k) {
                                self.apply(action);self.canvas.reveal_next(&id);
                            }
                        }
                        (Key::ArrowLeft|Key::ArrowRight,false,true,false) => {
                            let scoped=self.scoped_sheet();
                            if let Some((anchor,after))=self.canvas.sibling_in_direction(scoped.as_ref().unwrap_or(self.sheet()),&id,k) {
                                self.apply(Action::Beside(id.clone(),anchor,after));self.canvas.reveal_next(&id);
                            }
                        }
                         (Key::Slash, true, alt, false) => {
                             if self.selection.len() > 1 { self.fold_selection(&self.selection.clone(), alt); }
                             else { self.fold(&id, alt); }
                         }
                        (digit, true, true, false) if matches!(digit, Key::Num1 | Key::Num2 | Key::Num3 | Key::Num4 | Key::Num5 | Key::Num6 | Key::Num7 | Key::Num8 | Key::Num9) => {
                            self.fold_to_level(1 + digit as usize - Key::Num1 as usize);
                        }
                        (Key::Semicolon, true, false, false) => {
                            self.pick_single();
                            if self.scope.is_some() {
                                self.scope = None;
                            } else if id != root_id(self.sheet()) {
                                self.scope = Some(id);
                            }
                            self.canvas.fit();
                        }
                        (Key::Equals | Key::Plus, true, false, _) => self.zoom_step(true),
                        (Key::Minus, true, false, false) => self.zoom_step(false),
                        (Key::Num0, true, false, false) => self.set_zoom(1.),
                        (Key::B | Key::I | Key::U, true, false, false)
                        | (Key::Period | Key::Comma, true, false, true) => self.format_key(k),
                        (Key::C, true, true, false) => {
                            self.style_clipboard = Some(self.node()["style"]["properties"].clone())
                        }
                        (Key::V, true, true, false) => {
                            if let Some(props) = self.style_clipboard.clone() {
                                self.set_properties(props);
                            }
                        }
                        (Key::Num0, true, true, false) => self.set_properties(Value::Null),
                        _ => continue,
                    }
                }
                Event::Copy | Event::Cut if !busy => {
                    let is_cut = matches!(ev, Event::Cut);
                    let targets: Vec<(Path, String)> = if self.selection.len() > 1 {
                        self.topmost_selection(&self.selection.clone(), false)
                    } else if let Some(p) = self.path_to(&id) {
                        if is_cut && !self.removable(&id) {
                            continue;
                        }
                        vec![(p, id.clone())]
                    } else {
                        vec![]
                    };
                    if targets.is_empty() {
                        continue;
                    }
                    let nodes: Vec<Value> = targets.iter().map(|(p, _)| at(self.root(), p).clone()).collect();
                    let text_out = nodes.iter().map(|n| text(n, "title")).collect::<Vec<_>>().join("\n");
                    let cut_ids: Vec<String> = targets.into_iter().map(|(_, tid)| tid).collect();
                    self.clipboard = Some((text_out.clone(), nodes));
                    ctx.copy_text(text_out);
                    if is_cut {
                        self.delete_selection(cut_ids);
                    }
                }
                Event::Paste(s) if !busy => self.paste(s),
                Event::Text(s) | Event::Ime(ImeEvent::Commit(s)) if !busy && !s.trim().is_empty() => {
                    self.pick_single();
                    self.edit = Some(s.clone());
                    self.canvas.typed_replacement = true;
                    self.outline = false;
                }
                _ => continue,
            }
            used[index] = true;
        }
        ctx.input_mut(|i| {
            let mut index = 0;
            i.events.retain(|_| {
                let keep = !used.get(index).copied().unwrap_or(false);
                index += 1;
                keep
            });
        });
    }
}
