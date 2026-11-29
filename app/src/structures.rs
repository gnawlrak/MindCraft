use crate::document::topic;
use serde_json::{json, Value};

type Step = (&'static str, usize);

fn locate(node: &Value, id: &str, path: &mut Vec<Step>) -> bool {
    if node["id"].as_str() == Some(id) { return true; }
    for group in ["attached", "detached", "summary", "callout"] {
        if let Some(children) = node["children"][group].as_array() {
            for (index, child) in children.iter().enumerate() {
                path.push((group, index));
                if locate(child, id, path) { return true; }
                path.pop();
            }
        }
    }
    false
}

fn at<'a>(mut node: &'a mut Value, path: &[Step]) -> &'a mut Value {
    for &(group, index) in path { node = &mut node["children"][group][index]; }
    node
}

fn check_list(obj: &Value, key: &str) -> Result<(), String> {
    if obj.is_object() && obj.get(key).is_none_or(Value::is_array) { Ok(()) }
    else { Err(format!("无效的主题字段：{key}")) }
}

// Only called after checking the array (and its owning object).
fn list<'a>(obj: &'a mut Value, key: &str) -> &'a mut Vec<Value> {
    obj.as_object_mut().unwrap().entry(key).or_insert_with(|| json!([])).as_array_mut().unwrap()
}

fn toggle_task(node: &mut Value) -> Result<(), String> {
    const TASKS: &[&str] = &["task-start", "task-oct", "task-quarter", "task-3oct", "task-half",
        "task-5oct", "task-3quar", "task-7oct", "task-done", "task-pause"];
    check_list(node, "markers")?;
    let markers = list(node, "markers");
    if let Some(i) = markers.iter().position(|m| m["markerId"].as_str().is_some_and(|s| TASKS.contains(&s))) {
        if markers[i]["markerId"] == "task-done" { markers.remove(i); }
        else { markers[i]["markerId"] = json!("task-done"); }
    } else { markers.push(json!({"markerId":"task-start"})); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_cycle_preserves_other_markers() {
        let other = json!({"markerId":"priority-1","extra":true});
        let mut sheet = json!({"rootTopic":{"id":"r","markers":[other]}});
        for state in ["task-start", "task-done"] {
            apply(&mut sheet, "r", "task").unwrap();
            assert_eq!(sheet["rootTopic"]["markers"], json!([other,{"markerId":state}]));
        }
        apply(&mut sheet, "r", "task").unwrap();
        assert_eq!(sheet["rootTopic"]["markers"], json!([other]));
    }

    #[test]
    fn singleton_range_and_label_resolution() {
        let mut sheet = json!({"rootTopic":{"id":"r","children":{"attached":[{"id":"a"},{"id":"b"}]}}});
        apply(&mut sheet, "b", "boundary").unwrap();
        let boundary = &sheet["rootTopic"]["boundaries"][0];
        assert_eq!(boundary["range"], "(1,1)");
        assert_eq!(boundary["title"], "外框");
        let selection = [String::from("b")];
        insert_selected_summaries(&mut sheet, &selection).unwrap();
        let label = &sheet["rootTopic"]["children"]["summary"][0];
        let id = label["id"].as_str().unwrap().to_string();
        assert_eq!(label["title"], "概要");
        assert_eq!(sheet["rootTopic"]["summaries"][0]["range"], "(1,1)");
        assert_eq!(sheet["rootTopic"]["summaries"][0]["topicId"], id);
        let before = sheet.clone();
        assert!(insert_selected_summaries(&mut sheet, &[id]).is_err());
        assert_eq!(sheet, before);
        apply(&mut sheet, "b", "boundary").unwrap();
        assert_eq!(sheet["rootTopic"]["boundaries"], json!([]));
    }

    #[test]
    fn malformed_import_yields_error_without_mutation() {
        let mut sheet = json!({"rootTopic":{"id":"r","children":{"attached":[{"id":"a"}],"summary":{}}}});
        let before = sheet.clone();
        assert!(insert_selected_summaries(&mut sheet, &[String::from("a")]).is_err());
        assert_eq!(sheet, before);
        assert!(apply(&mut sheet, "missing", "task").is_err());
        assert_eq!(sheet, before);
    }

    #[test]
    fn interoperates_with_imported_boundaries_and_summaries() {
        let mut schedule = vec![
            json!({"id":"s0","rootTopic":{"id":"r0"}}),
            json!({"id":"s1","rootTopic":{"id":"r1","children":{"attached":[{"id":"c0"},{"id":"c1"},{"id":"c2"}]},"boundaries":[{"id":"b0","range":"(0,0)","title":"外框 A"},{"id":"b1","range":"(1,2)","title":"外框 B"}]}}),
        ];
        let mut expected = schedule[1]["rootTopic"].clone();
        expected["boundaries"].as_array_mut().unwrap().retain(|b| b["range"] != "(0,0)");
        apply(&mut schedule[1], "c0", "boundary").unwrap();
        assert_eq!(schedule[1]["rootTopic"], expected);

        let mut notes = vec![
            json!({"id":"s2","rootTopic":{"id":"r2","children":{"attached":[{"id":"n0"},{"id":"n1"},{"id":"n2"}],"summary":[{"id":"sum0","title":"已有概要"}]},"summaries":[{"id":"s0","range":"(0,1)","topicId":"sum0"}]}}),
        ];
        let before = notes[0].clone();
        assert!(insert_selected_summaries(&mut notes[0], &[String::from("n0"), String::from("n1")]).is_err());
        assert_eq!(notes[0], before);
    }
}

fn append_summary(owner: &mut Value, range: String) -> Result<String, String> {
    check_list(owner, "summaries")?;
    check_list(&owner["children"], "summary")?;
    let label = topic("概要");
    let id = label["id"].as_str().unwrap().to_owned();
    list(owner, "summaries").push(json!({"id":topic("")["id"], "range":range, "topicId":id}));
    list(&mut owner["children"], "summary").push(label);
    Ok(id)
}

/// The editor commits this working sheet only after every range succeeds.
pub fn insert_selected_summaries(sheet: &mut Value, ids: &[String]) -> Result<Vec<String>, String> {
    use std::collections::{HashMap, HashSet};
    let root = sheet.get_mut("rootTopic").ok_or("画布缺少中心主题")?;
    let mut paths = Vec::with_capacity(ids.len());
    for id in ids {
        let mut path = Vec::new();
        if !locate(root, id, &mut path) { return Err("找不到所选主题".into()); }
        if matches!(path.last(), Some(("summary" | "detached", _))) {
            return Err("请选择分支上的主题来创建概要".into());
        }
        paths.push(path);
    }
    let selected: HashSet<_> = paths.iter().map(Vec::as_slice).collect();
    let mut groups: Vec<(&[Step], Vec<usize>)> = Vec::new();
    let mut positions = HashMap::new();
    for path in &paths {
        let Some((&("attached", index), parent)) = path.split_last() else { continue; };
        if (0..path.len()).any(|n| selected.contains(&path[..n])) { continue; }
        let group = *positions.entry(parent).or_insert_with(|| {
            groups.push((parent, Vec::new())); groups.len() - 1
        });
        groups[group].1.push(index);
    }
    let mut created = Vec::new();
    for (parent, mut indices) in groups {
        let owner = at(root, parent);
        indices.sort_unstable();
        indices.dedup();
        for run in indices.chunk_by(|a,b| *b == *a + 1) {
            let range = format!("({},{})", run[0], run[run.len()-1]);
            if owner["summaries"].as_array().is_some_and(|s| s.iter().any(|v| v["range"] == range)) { continue; }
            created.push(append_summary(owner, range)?);
        }
    }
    if created.is_empty() { return Err("所选范围没有可新建的概要".into()); }
    Ok(created)
}

/// Toggle a boundary on a branch's attached children, or on one attached
/// leaf at its parent. A task cycles through unstarted, done, and unmarked.
pub fn apply(sheet: &mut Value, id: &str, kind: &str) -> Result<(), String> {
    let field = match kind {
        "boundary" => "boundaries", "task" => "markers",
        _ => return Err(format!("未知操作：{kind}")),
    };
    let root = sheet.get_mut("rootTopic").ok_or("画布缺少中心主题")?;
    let mut path = Vec::new();
    if id.is_empty() || !locate(root, id, &mut path) { return Err("找不到所选主题".into()); }
    let selected = at(root, &path);
    if kind == "task" { return toggle_task(selected); }
    if let Some(c) = selected.get("children") { check_list(c, "attached")?; }
    let count = selected["children"]["attached"].as_array().map_or(0, Vec::len);
    let own_range = format!("(0,{})", count.saturating_sub(1));
    check_list(selected, field)?;
    if let Some(i) = selected[field].as_array().and_then(|a| a.iter().position(|v| {
        (count > 0 && v["range"] == own_range) || v["range"] == "master"
    })) {
        list(selected, field).remove(i);
        return Ok(());
    }

    if let Some((&("attached", index), parent_path)) = path.split_last() {
        let parent = at(root, parent_path);
        let singleton = format!("({index},{index})");
        if let Some(i) = parent[field].as_array().and_then(|a| a.iter().position(|v| v["range"] == singleton)) {
            list(parent, field).remove(i);
            return Ok(());
        }
    }

    let range = if count > 0 { own_range }
        else if let Some(("attached", index)) = path.last().copied() {
            path.pop();
            format!("({index},{index})")
        } else { "master".into() };
    let owner = at(root, &path);
    check_list(owner, field)?;
    let structure_id = topic("")["id"].clone();
    list(owner, field).push(json!({"id":structure_id,"range":range,"title":"外框"}));
    Ok(())
}
