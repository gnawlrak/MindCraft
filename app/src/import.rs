use crate::document::{self, sheet, topic, Document};
use serde_json::{json, Value};

fn unescape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp + 1..];
        if let Some(semi) = rest.find(';') {
            let entity = &rest[..semi];
            let replaced = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    u32::from_str_radix(&entity[2..], 16).ok().and_then(char::from_u32)
                }
                _ if entity.starts_with('#') => entity[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            };
            if let Some(ch) = replaced {
                out.push(ch);
                rest = &rest[semi + 1..];
            } else {
                out.push('&');
            }
        } else {
            out.push('&');
            break;
        }
    }
    out.push_str(rest);
    out
}

/// Lightweight XML token stream for OPML, FreeMind (.mm), and legacy Xmind content.xml.
enum XmlToken<'a> {
    Open { name: &'a str, attrs: Vec<(&'a str, String)>, self_closing: bool },
    Close(&'a str),
    Text(String),
}

fn parse_attrs(raw: &str) -> Vec<(&str, String)> {
    let mut attrs = Vec::new();
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let name_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' && bytes[i] != b'/' {
            i += 1;
        }
        if i == name_start {
            break;
        }
        let name = &raw[name_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let quote = bytes[i];
                i += 1;
                let val_start = i;
                while i < bytes.len() && bytes[i] != quote {
                    i += 1;
                }
                let val = unescape_xml(&raw[val_start..i]);
                if i < bytes.len() {
                    i += 1;
                }
                attrs.push((name, val));
            }
        }
    }
    attrs
}

fn tokenize_xml(xml: &str) -> Vec<XmlToken<'_>> {
    let mut tokens = Vec::new();
    let mut rest = xml;
    while let Some(lt) = rest.find('<') {
        if lt > 0 {
            let text = unescape_xml(&rest[..lt]);
            if !text.trim().is_empty() {
                tokens.push(XmlToken::Text(text));
            }
        }
        rest = &rest[lt + 1..];
        if rest.starts_with("!--") {
            if let Some(end) = rest.find("-->") {
                rest = &rest[end + 3..];
            } else {
                break;
            }
        } else if rest.starts_with('?') {
            if let Some(end) = rest.find("?>") {
                rest = &rest[end + 2..];
            } else {
                break;
            }
        } else if rest.starts_with("![CDATA[") {
            if let Some(end) = rest.find("]]>") {
                tokens.push(XmlToken::Text(rest[8..end].to_owned()));
                rest = &rest[end + 3..];
            } else {
                break;
            }
        } else if let Some(gt) = rest.find('>') {
            let tag = rest[..gt].trim();
            rest = &rest[gt + 1..];
            if let Some(name) = tag.strip_prefix('/') {
                tokens.push(XmlToken::Close(name.trim()));
            } else {
                let (inner, self_closing) = if let Some(stripped) = tag.strip_suffix('/') {
                    (stripped.trim_end(), true)
                } else {
                    (tag, false)
                };
                let split = inner.find(char::is_whitespace).unwrap_or(inner.len());
                let name = &inner[..split];
                let attrs = parse_attrs(&inner[split..]);
                tokens.push(XmlToken::Open { name, attrs, self_closing });
            }
        } else {
            break;
        }
    }
    tokens
}

fn attr<'a>(attrs: &'a [(&str, String)], key: &str) -> Option<&'a str> {
    attrs.iter().find(|(k, _)| *k == key).map(|(_, v)| v.as_str())
}

fn append_child(parent: &mut Value, child: Value) {
    if !parent["children"]["attached"].is_array() {
        parent["children"]["attached"] = json!([]);
    }
    parent["children"]["attached"].as_array_mut().unwrap().push(child);
}

fn append_note(node: &mut Value, line: &str) {
    let prev = node
        .pointer("/notes/plain/content")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let next = if prev.is_empty() {
        line.to_owned()
    } else {
        format!("{prev}\n{line}")
    };
    node["notes"] = json!({"plain":{"content":next}});
}

fn strip_list_prefix(s: &str) -> (&str, Option<&'static str>) {
    if let Some(rest) = s.strip_prefix("- [x] ").or_else(|| s.strip_prefix("- [X] ")) {
        return (rest.trim_start(), Some("task-done"));
    }
    if let Some(rest) = s.strip_prefix("- [ ] ") {
        return (rest.trim_start(), Some("task-start"));
    }
    for prefix in ["- ", "* ", "+ "] {
        if let Some(rest) = s.strip_prefix(prefix) {
            return (rest.trim_start(), None);
        }
    }
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i > 0 && i + 1 < bytes.len() && (bytes[i] == b'.' || bytes[i] == b')') && bytes[i + 1] == b' ' {
        return (s[i + 2..].trim_start(), None);
    }
    (s, None)
}

/// Parses multi-line indented text or Markdown into a forest of topic values.
pub fn parse_indented_text(input: &str) -> Vec<Value> {
    let lines: Vec<&str> = input.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.is_empty() {
        return vec![];
    }
    if lines.len() == 1 && !lines[0].trim_start().starts_with('#') && !lines[0].trim_start().starts_with("- [") {
        let (title, marker) = strip_list_prefix(lines[0].trim());
        let mut t = topic(title);
        if let Some(m) = marker {
            t["markers"] = json!([{"markerId": m}]);
        }
        return vec![t];
    }

    let mut stack: Vec<(usize, Value)> = Vec::new();
    let mut roots: Vec<Value> = Vec::new();
    let mut heading_base: Option<usize> = None;
    let mut indent_unit: Option<usize> = None;

    let flush = |target_level: usize, stack: &mut Vec<(usize, Value)>, roots: &mut Vec<Value>| {
        while stack.last().is_some_and(|(lvl, _)| *lvl >= target_level) {
            let (_, node) = stack.pop().unwrap();
            if let Some((_, parent)) = stack.last_mut() {
                append_child(parent, node);
            } else {
                roots.push(node);
            }
        }
    };

    for raw in lines {
        let trimmed_start = raw.trim_start();
        if let Some(quote) = trimmed_start.strip_prefix("> ") {
            if let Some((_, last)) = stack.last_mut() {
                append_note(last, quote.trim());
            } else if let Some(last) = roots.last_mut() {
                append_note(last, quote.trim());
            }
            continue;
        }

        let hashes = trimmed_start.bytes().take_while(|&b| b == b'#').count();
        let (level, title, marker) = if hashes > 0 && trimmed_start.as_bytes().get(hashes) == Some(&b' ') {
            let h = hashes - 1;
            heading_base = Some(heading_base.map_or(h, |b| b.min(h)));
            let rel = h - heading_base.unwrap_or(0);
            (rel, trimmed_start[hashes + 1..].trim(), None)
        } else {
            let mut tabs = 0usize;
            let mut spaces = 0usize;
            for b in raw.bytes() {
                match b {
                    b'\t' => tabs += 1,
                    b' ' => spaces += 1,
                    _ => break,
                }
            }
            if spaces > 0 && indent_unit.is_none() {
                indent_unit = Some(spaces.max(2));
            }
            let unit = indent_unit.unwrap_or(2);
            let indent_lvl = tabs + spaces.div_ceil(unit);
            let base_offset = heading_base.map(|_| {
                stack.iter().rev().find_map(|(_, n)| n.get("_is_heading").map(|_| ()))
                    .map(|_| stack.iter().filter(|(_, n)| n.get("_is_heading").is_some()).count())
                    .unwrap_or(0)
            }).unwrap_or(0);
            let (title, marker) = strip_list_prefix(trimmed_start);
            (base_offset + indent_lvl, title, marker)
        };

        let mut node = topic(title);
        if hashes > 0 && trimmed_start.as_bytes().get(hashes) == Some(&b' ') {
            node["_is_heading"] = json!(true);
        }
        if let Some(m) = marker {
            node["markers"] = json!([{"markerId": m}]);
        }
        flush(level, &mut stack, &mut roots);
        stack.push((level, node));
    }
    flush(0, &mut stack, &mut roots);

    fn strip_internal(n: &mut Value) {
        if let Some(obj) = n.as_object_mut() {
            obj.remove("_is_heading");
        }
        if let Some(arr) = n["children"]["attached"].as_array_mut() {
            for c in arr {
                strip_internal(c);
            }
        }
    }
    for r in &mut roots {
        strip_internal(r);
    }
    roots
}

pub fn import_markdown(text: &str, fallback_title: &str) -> Document {
    let mut roots = parse_indented_text(text);
    let mut s = sheet(fallback_title);
    if roots.len() == 1 {
        let mut root = roots.pop().unwrap();
        root["structureClass"] = json!("org.xmind.ui.map.clockwise");
        s["rootTopic"] = root;
    } else {
        s["rootTopic"]["title"] = json!(fallback_title);
        if !roots.is_empty() {
            s["rootTopic"]["children"]["attached"] = Value::Array(roots);
        }
    }
    Document::from_sheets(vec![s])
}

pub fn import_opml(xml: &str, fallback_title: &str) -> Result<Document, String> {
    let mut doc_title = fallback_title.to_owned();
    let mut in_title = false;
    let mut stack: Vec<Value> = Vec::new();
    let mut roots: Vec<Value> = Vec::new();

    for tok in tokenize_xml(xml) {
        match tok {
            XmlToken::Open { name, attrs, self_closing } => {
                if name.eq_ignore_ascii_case("title") {
                    in_title = !self_closing;
                } else if name.eq_ignore_ascii_case("outline") {
                    let title = attr(&attrs, "text")
                        .or_else(|| attr(&attrs, "title"))
                        .unwrap_or("未命名主题");
                    let mut node = topic(title);
                    if let Some(note) = attr(&attrs, "_note").filter(|n| !n.is_empty()) {
                        append_note(&mut node, note);
                    }
                    if self_closing {
                        if let Some(parent) = stack.last_mut() {
                            append_child(parent, node);
                        } else {
                            roots.push(node);
                        }
                    } else {
                        stack.push(node);
                    }
                }
            }
            XmlToken::Text(t) => {
                if in_title {
                    let trimmed = t.trim();
                    if !trimmed.is_empty() {
                        doc_title = trimmed.to_owned();
                    }
                }
            }
            XmlToken::Close(name) => {
                if name.eq_ignore_ascii_case("title") {
                    in_title = false;
                } else if name.eq_ignore_ascii_case("outline") {
                    if let Some(node) = stack.pop() {
                        if let Some(parent) = stack.last_mut() {
                            append_child(parent, node);
                        } else {
                            roots.push(node);
                        }
                    }
                }
            }
        }
    }
    if roots.is_empty() {
        return Err("OPML 中未找到 outline 节点".into());
    }
    let mut s = sheet(&doc_title);
    if roots.len() == 1 {
        let mut root = roots.pop().unwrap();
        root["structureClass"] = json!("org.xmind.ui.map.clockwise");
        s["rootTopic"] = root;
    } else {
        s["rootTopic"]["title"] = json!(doc_title);
        s["rootTopic"]["children"]["attached"] = Value::Array(roots);
    }
    Ok(Document::from_sheets(vec![s]))
}

pub fn import_freemind(xml: &str, fallback_title: &str) -> Result<Document, String> {
    let mut stack: Vec<Value> = Vec::new();
    let mut root: Option<Value> = None;
    let mut in_rich_note = false;
    let mut note_buf = String::new();

    for tok in tokenize_xml(xml) {
        match tok {
            XmlToken::Open { name, attrs, self_closing } => {
                if name.eq_ignore_ascii_case("node") {
                    let title = attr(&attrs, "TEXT").unwrap_or("未命名主题");
                    let mut node = topic(title);
                    if let Some(link) = attr(&attrs, "LINK").filter(|l| !l.is_empty()) {
                        node["href"] = json!(link);
                    }
                    if self_closing {
                        if let Some(parent) = stack.last_mut() {
                            append_child(parent, node);
                        } else if root.is_none() {
                            root = Some(node);
                        }
                    } else {
                        stack.push(node);
                    }
                } else if name.eq_ignore_ascii_case("richcontent")
                    && attr(&attrs, "TYPE").is_some_and(|t| t.eq_ignore_ascii_case("NOTE"))
                {
                    in_rich_note = !self_closing;
                    note_buf.clear();
                }
            }
            XmlToken::Text(t) => {
                if in_rich_note {
                    if !note_buf.is_empty() {
                        note_buf.push(' ');
                    }
                    note_buf.push_str(t.trim());
                }
            }
            XmlToken::Close(name) => {
                if name.eq_ignore_ascii_case("richcontent") && in_rich_note {
                    in_rich_note = false;
                    let text = note_buf.trim().to_owned();
                    if !text.is_empty() {
                        if let Some(curr) = stack.last_mut() {
                            append_note(curr, &text);
                        }
                    }
                    note_buf.clear();
                } else if name.eq_ignore_ascii_case("node") {
                    if let Some(node) = stack.pop() {
                        if let Some(parent) = stack.last_mut() {
                            append_child(parent, node);
                        } else if root.is_none() {
                            root = Some(node);
                        }
                    }
                }
            }
        }
    }
    let mut root_topic = root.ok_or_else(|| "FreeMind 文件中未找到根节点".to_owned())?;
    root_topic["structureClass"] = json!("org.xmind.ui.map.clockwise");
    let title = root_topic["title"].as_str().filter(|s| !s.is_empty()).unwrap_or(fallback_title).to_owned();
    let mut s = sheet(&title);
    s["rootTopic"] = root_topic;
    Ok(Document::from_sheets(vec![s]))
}

/// Parses legacy Xmind 8 `content.xml` into modern JSON sheet values.
pub fn parse_legacy_xmind_xml(xml: &str) -> Result<Vec<Value>, String> {
    let mut sheets: Vec<Value> = Vec::new();
    let mut current_sheet: Option<Value> = None;
    let mut topic_stack: Vec<(Value, String)> = Vec::new(); // (topic, active_group)
    let mut group_stack: Vec<String> = Vec::new();
    let mut capture_tag: Option<&str> = None;
    let mut text_buf = String::new();

    for tok in tokenize_xml(xml) {
        match tok {
            XmlToken::Open { name, attrs, self_closing } => {
                match name {
                    "sheet" if !self_closing => {
                        let mut s = sheet("画布");
                        if let Some(id) = attr(&attrs, "id") {
                            s["id"] = json!(id);
                        }
                        current_sheet = Some(s);
                    }
                    "topic" => {
                        let mut t = topic("");
                        if let Some(id) = attr(&attrs, "id") {
                            t["id"] = json!(id);
                        }
                        if let Some(sc) = attr(&attrs, "structure-class") {
                            t["structureClass"] = json!(sc);
                        }
                        if let Some(href) = attr(&attrs, "xlink:href") {
                            t["href"] = json!(href);
                        }
                        let grp = group_stack.last().cloned().unwrap_or_else(|| "attached".into());
                        if self_closing {
                            if let Some((parent, _)) = topic_stack.last_mut() {
                                if !parent["children"][&grp].is_array() {
                                    parent["children"][&grp] = json!([]);
                                }
                                parent["children"][&grp].as_array_mut().unwrap().push(t);
                            }
                        } else {
                            topic_stack.push((t, grp));
                        }
                    }
                    "topics" if !self_closing => {
                        let grp = attr(&attrs, "type").unwrap_or("attached").to_owned();
                        group_stack.push(grp);
                    }
                    "title" | "plain" | "label" if !self_closing => {
                        capture_tag = Some(name);
                        text_buf.clear();
                    }
                    "marker-ref" => {
                        if let (Some(mid), Some((t, _))) = (attr(&attrs, "marker-id"), topic_stack.last_mut()) {
                            if !t["markers"].is_array() {
                                t["markers"] = json!([]);
                            }
                            t["markers"].as_array_mut().unwrap().push(json!({"markerId": mid}));
                        }
                    }
                    "relationship" => {
                        if let (Some(s), Some(e1), Some(e2)) = (
                            current_sheet.as_mut(),
                            attr(&attrs, "end1"),
                            attr(&attrs, "end2"),
                        ) {
                            if !s["relationships"].is_array() {
                                s["relationships"] = json!([]);
                            }
                            let rid = attr(&attrs, "id").map(str::to_owned).unwrap_or_else(|| document::topic("")["id"].as_str().unwrap().to_owned());
                            s["relationships"].as_array_mut().unwrap().push(json!({
                                "id": rid,
                                "end1Id": e1,
                                "end2Id": e2,
                            }));
                        }
                    }
                    _ => {}
                }
            }
            XmlToken::Text(t) => {
                if capture_tag.is_some() {
                    text_buf.push_str(&t);
                }
            }
            XmlToken::Close(name) => {
                if capture_tag == Some(name) {
                    let val = text_buf.trim().to_owned();
                    capture_tag = None;
                    text_buf.clear();
                    match name {
                        "title" => {
                            if let Some((t, _)) = topic_stack.last_mut() {
                                t["title"] = json!(val);
                            } else if let Some(s) = current_sheet.as_mut() {
                                s["title"] = json!(val);
                            }
                        }
                        "plain" => {
                            if let Some((t, _)) = topic_stack.last_mut() {
                                if !val.is_empty() {
                                    append_note(t, &val);
                                }
                            }
                        }
                        "label" => {
                            if let Some((t, _)) = topic_stack.last_mut() {
                                if !val.is_empty() {
                                    if !t["labels"].is_array() {
                                        t["labels"] = json!([]);
                                    }
                                    t["labels"].as_array_mut().unwrap().push(json!(val));
                                }
                            }
                        }
                        _ => {}
                    }
                } else if name == "topics" {
                    group_stack.pop();
                } else if name == "topic" {
                    if let Some((node, grp)) = topic_stack.pop() {
                        if let Some((parent, _)) = topic_stack.last_mut() {
                            if !parent["children"][&grp].is_array() {
                                parent["children"][&grp] = json!([]);
                            }
                            parent["children"][&grp].as_array_mut().unwrap().push(node);
                        } else if let Some(s) = current_sheet.as_mut() {
                            s["rootTopic"] = node;
                            if s["rootTopic"]["structureClass"].is_null() {
                                s["rootTopic"]["structureClass"] = json!("org.xmind.ui.map.clockwise");
                            }
                        }
                    }
                } else if name == "sheet" {
                    if let Some(s) = current_sheet.take() {
                        sheets.push(s);
                    }
                }
            }
        }
    }
    if sheets.is_empty() {
        return Err("content.xml 中未找到画布".into());
    }
    Ok(sheets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_indented_text_headings_tasks_and_notes() {
        let md = "\
# 项目规划
## 调研
- [x] 收集需求
> 重点关注离线性能
- [ ] 竞品分析
## 开发
\t核心引擎
\t\t布局算法
";
        let roots = parse_indented_text(md);
        assert_eq!(roots.len(), 1);
        assert_eq!(roots[0]["title"], "项目规划");
        let l1 = roots[0]["children"]["attached"].as_array().unwrap();
        assert_eq!(l1.len(), 2);
        assert_eq!(l1[0]["title"], "调研");
        let tasks = l1[0]["children"]["attached"].as_array().unwrap();
        assert_eq!(tasks[0]["title"], "收集需求");
        assert_eq!(tasks[0]["markers"][0]["markerId"], "task-done");
        assert_eq!(tasks[0]["notes"]["plain"]["content"], "重点关注离线性能");
        assert_eq!(tasks[1]["markers"][0]["markerId"], "task-start");
        assert_eq!(l1[1]["children"]["attached"][0]["children"]["attached"][0]["title"], "布局算法");
    }

    #[test]
    fn imports_opml_and_freemind() {
        let opml = r#"<?xml version="1.0" encoding="UTF-8"?>
<opml version="2.0"><head><title>路线图</title></head><body>
<outline text="中心 &amp; 规划">
  <outline text="阶段一" _note="第一季度"/>
  <outline text="阶段二"/>
</outline>
</body></opml>"#;
        let doc = import_opml(opml, "fallback").unwrap();
        assert_eq!(doc.sheets[0]["title"], "路线图");
        assert_eq!(doc.sheets[0]["rootTopic"]["title"], "中心 & 规划");
        assert_eq!(doc.sheets[0]["rootTopic"]["children"]["attached"][0]["notes"]["plain"]["content"], "第一季度");

        let mm = r#"<map version="1.0.1">
<node TEXT="知识库" LINK="https://example.com">
  <node TEXT="Rust"><richcontent TYPE="NOTE"><html><body><p>系统编程</p></body></html></richcontent></node>
  <node TEXT="egui"/>
</node></map>"#;
        let mm_doc = import_freemind(mm, "fallback").unwrap();
        assert_eq!(mm_doc.sheets[0]["rootTopic"]["title"], "知识库");
        assert_eq!(mm_doc.sheets[0]["rootTopic"]["href"], "https://example.com");
        assert_eq!(mm_doc.sheets[0]["rootTopic"]["children"]["attached"][0]["notes"]["plain"]["content"], "系统编程");
    }

    #[test]
    fn parses_legacy_xmind_8_xml() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<xmap-content xmlns="urn:xmind:xmap:xmlns:content:2.0">
  <sheet id="s1">
    <title>旧版画布</title>
    <topic id="r1" structure-class="org.xmind.ui.logic.right">
      <title>中心主题</title>
      <children>
        <topics type="attached">
          <topic id="c1"><title>分支 A</title><marker-refs><marker-ref marker-id="priority-1"/></marker-refs></topic>
          <topic id="c2"><title>分支 B</title><notes><plain>备注文本</plain></notes></topic>
        </topics>
      </children>
    </topic>
    <relationships><relationship id="rel1" end1="c1" end2="c2"/></relationships>
  </sheet>
</xmap-content>"#;
        let sheets = parse_legacy_xmind_xml(xml).unwrap();
        assert_eq!(sheets.len(), 1);
        assert_eq!(sheets[0]["title"], "旧版画布");
        assert_eq!(sheets[0]["rootTopic"]["structureClass"], "org.xmind.ui.logic.right");
        assert_eq!(sheets[0]["rootTopic"]["children"]["attached"][0]["markers"][0]["markerId"], "priority-1");
        assert_eq!(sheets[0]["rootTopic"]["children"]["attached"][1]["notes"]["plain"]["content"], "备注文本");
        assert_eq!(sheets[0]["relationships"][0]["end2Id"], "c2");
    }
}
