use super::*;
use std::collections::HashMap;

type TopicIds = HashMap<String, String>;

fn fresh_id() -> Value {
    document::topic("")["id"].take()
}

// Work on a private clone: ambiguous topic IDs or malformed structures can
// abort without leaving half-renewed IDs in the document or clipboard.
fn renew(topic: &mut Value, ids: &mut TopicIds) -> Option<()> {
    let fields = topic.as_object_mut()?;
    let id = fresh_id();
    if let Some(old) = fields.get("id").and_then(Value::as_str).filter(|s| !s.is_empty()) {
        if ids.insert(old.into(), id.as_str()?.into()).is_some() {
            return None;
        }
    }
    fields.insert("id".into(), id);
    if let Some(children) = fields.get_mut("children") {
        for group in children.as_object_mut()?.values_mut() {
            for child in group.as_array_mut()? {
                renew(child, ids)?;
            }
        }
    }
    let labels = fields.get("children").and_then(|c| c["summary"].as_array());
    let labels: std::collections::HashSet<_> = labels.into_iter().flatten()
        .filter_map(|label| label["id"].as_str().map(str::to_owned)).collect();
    for key in ["boundaries", "summaries"] {
        if let Some(items) = fields.get_mut(key) {
            for item in items.as_array_mut()? {
                let fields = item.as_object_mut()?;
                fields.insert("id".into(), fresh_id());
                if key == "summaries" {
                    let label = ids.get(fields.get("topicId")?.as_str()?)?;
                    if !labels.contains(label) { return None; }
                    fields.insert("topicId".into(), json!(label));
                }
            }
        }
    }
    Some(())
}

pub(super) fn renew_branch(branch: &mut Value) -> Option<TopicIds> {
    let mut ids = TopicIds::new();
    renew(branch, &mut ids)?;
    Some(ids)
}

fn internal_links(sheet: &Value, ids: &TopicIds) -> Vec<Value> {
    sheet["relationships"].as_array().into_iter().flatten().filter_map(|link| {
        let a = ids.get(link["end1Id"].as_str()?)?;
        let b = ids.get(link["end2Id"].as_str()?)?;
        let mut copy = link.clone();
        copy["id"] = fresh_id();
        copy["end1Id"] = json!(a);
        copy["end2Id"] = json!(b);
        Some(copy)
    }).collect()
}

impl Editor {
    pub(super) fn copy_drop(&mut self, id: &str, action: Action) {
        let Some(source) = self.path_to(id) else { return };
        if !source.last().is_some_and(|s| matches!(s.0, "attached" | "detached")) { return; }
        let mut branch = at(self.root(), &source).clone();
        let Some(fields) = branch.as_object_mut() else { return };
        fields.remove("position");
        let (parent, group, slot) = match action {
            Action::Reparent(s, target) if s == id => {
                let Some(p) = self.path_to(&target) else { return };
                if p.last().is_some_and(|s| s.0 == "callout") { return; }
                (p, "attached", None)
            }
            Action::Beside(s, anchor, after) if s == id => {
                let Some(mut p) = self.path_to(&anchor) else { return };
                let Some(("attached", i)) = p.pop() else { return };
                let slot = i + usize::from(after);
                let destination = at(self.root(), &p);
                if shifts_range(destination, slot) { return; }
                fields.remove("direction");
                if let Some(dir) = kids(destination, "attached")[i].get("direction") {
                    fields.insert("direction".into(), dir.clone());
                }
                (p, "attached", Some(slot))
            }
            Action::Detach(s, x, y) if s == id && x.is_finite() && y.is_finite() && self.scope.is_none() => {
                fields.insert("position".into(), json!({"x":x,"y":y}));
                (vec![], "detached", None)
            }
            _ => return,
        };
        if parent.starts_with(&source) || !can_append(at(self.root(), &parent), group) { return; }
        if let Some(scope) = &self.scope {
            let Some(p) = self.path_to(scope) else { return };
            if source == p || !source.starts_with(&p) || !parent.starts_with(&p) { return; }
        }
        let Some(ids) = renew_branch(&mut branch) else { return };
        let links = internal_links(self.sheet(), &ids);
        let copy_id = text(&branch, "id").to_owned();
        self.mark();
        let destination = at_mut(self.root_mut(), &parent);
        if let Some(i) = slot {
            list(&mut destination["children"], group).insert(i, branch);
        } else {
            append(destination, group, branch);
        }
        if !links.is_empty() {
            list(&mut self.doc.sheets[self.index], "relationships").extend(links);
        }
        self.selected = copy_id;
        self.pick_single();
        self.rel = None;
        self.edit = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor() -> Editor {
        let mut e = Editor::new(None, None);
        *e.root_mut() = json!({"id":"root", "children":{"attached":[
            {"id":"src", "title":"branch", "direction":"left", "children":{
                "attached":[{"id":"leaf"}], "callout":[{"id":"note"}], "summary":[{"id":"label"}]},
             "summaries":[{"id":"summary","topicId":"label","range":"(0,0)"}],
             "boundaries":[{"id":"boundary","range":"(0,0)"}]},
            {"id":"anchor", "direction":"right", "branch":"folded"}]}});
        e.doc.sheets[0]["relationships"] = json!([
            {"id":"internal","end1Id":"note","end2Id":"label","title":"keep"},
            {"id":"external","end1Id":"leaf","end2Id":"anchor"}]);
        e.selected = "src".into();
        e
    }

    fn drop(e: &mut Editor, action: Action) {
        e.apply(Action::CopyDrop("src".into(), Box::new(action)));
    }

    #[test]
    fn copy_relinks_structures_and_internal_relationship_in_one_undo() {
        let mut e = editor();
        let before = e.snap();
        drop(&mut e, Action::Reparent("src".into(), "anchor".into()));
        let src = &before.0[0]["rootTopic"]["children"]["attached"][0];
        assert_eq!(&kids(e.root(), "attached")[0], src);
        let anchor = &kids(e.root(), "attached")[1];
        assert!(anchor.get("branch").is_none());
        let copy = &kids(anchor, "attached")[0];
        assert_eq!(copy["id"], e.selected);
        assert_ne!(copy["id"], src["id"]);
        for g in ["attached", "callout", "summary"] {
            assert_ne!(kids(copy, g)[0]["id"], kids(src, g)[0]["id"]);
        }
        for g in ["summaries", "boundaries"] {
            assert_ne!(copy[g][0]["id"], src[g][0]["id"]);
            assert_eq!(copy[g][0]["range"], src[g][0]["range"]);
        }
        assert_eq!(copy["summaries"][0]["topicId"], kids(copy, "summary")[0]["id"]);
        let rs = e.sheet()["relationships"].as_array().unwrap();
        assert_eq!(rs.len(), 3);
        assert_eq!(rs[..2], before.0[0]["relationships"].as_array().unwrap()[..]);
        assert_ne!(rs[2]["id"], rs[0]["id"]);
        assert_eq!(rs[2]["title"], "keep");
        assert_eq!(rs[2]["end1Id"], kids(copy, "callout")[0]["id"]);
        assert_eq!(rs[2]["end2Id"], kids(copy, "summary")[0]["id"]);
        let after = e.snap();
        e.history(true);
        assert_eq!(e.snap(), before);
        assert!(!e.history_available(true));
        e.history(false);
        assert_eq!(e.snap(), after);
    }

    #[test]
    fn beside_and_detached_copies_preserve_source_placement() {
        let mut e = editor();
        drop(&mut e, Action::Beside("src".into(), "anchor".into(), false));
        let siblings = kids(e.root(), "attached");
        assert_eq!(siblings.len(), 3);
        assert_eq!(siblings[0]["direction"], "left");
        assert_eq!(siblings[1]["id"], e.selected);
        assert_eq!(siblings[1]["direction"], "right");
        assert_eq!(siblings[2]["id"], "anchor");
        drop(&mut e, Action::Detach("src".into(), -90., 120.));
        assert_eq!(e.node()["position"], json!({"x":-90.,"y":120.}));
        assert_eq!(kids(e.root(), "detached")[0]["id"], e.selected);
        assert!(kids(e.root(), "attached")[0].get("position").is_none());
        let floating = e.selected.clone();
        e.apply(Action::CopyDrop(floating.clone(), Box::new(Action::Reparent(floating, "anchor".into()))));
        assert!(e.node().get("position").is_none());
        assert_eq!(kids(e.root(), "detached")[0]["position"], json!({"x":-90.,"y":120.}));
    }

    #[test]
    fn malformed_imports_are_not_partially_copied() {
        for invalid_label in [true, false] {
            let mut e = editor();
            let src = &mut e.root_mut()["children"]["attached"][0];
            if invalid_label {
                src["summaries"][0]["topicId"] = json!("leaf");
            } else {
                src["children"]["callout"][0]["id"] = json!("leaf");
            }
            let before = e.snap();
            drop(&mut e, Action::Detach("src".into(), 10., 20.));
            assert_eq!(before, e.snap());
            assert!(!e.history_available(true));
        }
    }

    #[test]
    fn rejected_drops_do_not_change_selection_sheet_or_history() {
        let mut e = editor();
        e.root_mut()["boundaries"] = json!([{"id":"outer","range":"(0,1)"}]);
        let before = e.snap();
        for action in [Action::Beside("src".into(), "anchor".into(), false),
                       Action::Detach("src".into(), f32::NAN, 0.),
                       Action::Reparent("leaf".into(), "anchor".into()),
                       Action::Reparent("src".into(), "missing".into()), Action::Delete("src".into())] {
            drop(&mut e, action);
            assert_eq!(e.snap(), before);
            assert!(!e.dirty);
            assert!(!e.history_available(true));
        }
        // Copying *from* a covered slot does not alter that range.
        drop(&mut e, Action::Beside("src".into(), "anchor".into(), true));
        assert_eq!(kids(e.root(), "attached").len(), 3);
    }
}
