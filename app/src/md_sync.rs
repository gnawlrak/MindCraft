use crate::document::Document;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Debug)]
pub struct MarkdownSource {
    pub path: PathBuf,
    pub frontmatter: Option<String>,
    pub last_mtime: Option<SystemTime>,
    pub last_hash: u64,
}

pub fn content_hash(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in s.as_bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub fn file_mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok().and_then(|m| m.modified().ok())
}

pub fn split_frontmatter(text: &str) -> (Option<String>, &str) {
    let rest = if let Some(r) = text.strip_prefix("---\n") {
        r
    } else if let Some(r) = text.strip_prefix("---\r\n") {
        r
    } else {
        return (None, text);
    };
    let mut offset = text.len() - rest.len();
    for line in rest.split_inclusive('\n') {
        let trimmed = line.trim_end_matches(['\r', '\n']);
        offset += line.len();
        if trimmed == "---" {
            let fm = text[..offset].to_owned();
            return (Some(fm), &text[offset..]);
        }
    }
    (None, text)
}

pub fn parse_markdown_file(text: &str, fallback_title: &str) -> (Document, Option<String>) {
    let (frontmatter, body) = split_frontmatter(text);
    let doc = crate::import::import_markdown(body, fallback_title);
    (doc, frontmatter)
}

pub fn serialize_markdown_file(
    doc: &Document,
    frontmatter: Option<&str>,
    asset_dir_name: Option<&str>,
) -> (String, Vec<(String, Vec<u8>)>) {
    let (body, assets) = if let Some(dir) = asset_dir_name {
        crate::export::to_markdown_with_assets(doc, None, dir)
    } else {
        (crate::export::to_markdown(doc, None), Vec::new())
    };
    let mut out = String::new();
    if let Some(fm) = frontmatter {
        out.push_str(fm);
        if !fm.ends_with('\n') {
            out.push('\n');
        }
    }
    out.push_str(&body);
    (out, assets)
}

pub fn write_markdown_back(doc: &Document, src: &mut MarkdownSource) -> Result<usize, String> {
    let stem = src
        .path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("MindCraft");
    let asset_dir_name = format!("{stem}_assets");
    let (text, assets) =
        serialize_markdown_file(doc, src.frontmatter.as_deref(), Some(&asset_dir_name));

    std::fs::write(&src.path, text.as_bytes()).map_err(|e| e.to_string())?;
    if !assets.is_empty() {
        if let Some(parent) = src.path.parent() {
            let dir = parent.join(&asset_dir_name);
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            for (name, bytes) in &assets {
                std::fs::write(dir.join(name), bytes).map_err(|e| e.to_string())?;
            }
        }
    }
    src.last_hash = content_hash(&text);
    src.last_mtime = file_mtime(&src.path);
    Ok(assets.len())
}

pub fn poll_external_change(src: &MarkdownSource) -> Option<(String, Option<SystemTime>, u64)> {
    let mtime = file_mtime(&src.path);
    if let (Some(a), Some(b)) = (mtime, src.last_mtime) {
        if a == b {
            return None;
        }
    }
    let text = std::fs::read_to_string(&src.path).ok()?;
    let hash = content_hash(&text);
    if hash == src.last_hash {
        return None;
    }
    Some((text, mtime, hash))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frontmatter_round_trip_and_bidirectional_write_and_external_reload() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("mindcraft-md-sync-{}-{nonce}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let md_path = dir.join("note.md");
        let initial = "---\ntitle: 测试笔记\ntags: [mindmap]\n---\n# 中心主题\n## 分支 A\n## 分支 B\n";
        std::fs::write(&md_path, initial).unwrap();

        let (mut doc, fm) = parse_markdown_file(initial, "note");
        assert!(fm.as_deref().unwrap().contains("tags: [mindmap]"));
        assert_eq!(doc.sheets[0]["rootTopic"]["title"], "中心主题");

        let mut src = MarkdownSource {
            path: md_path.clone(),
            frontmatter: fm,
            last_mtime: file_mtime(&md_path),
            last_hash: content_hash(initial),
        };
        assert!(poll_external_change(&src).is_none());

        // Edit in MindCraft and write back, preserving frontmatter.
        doc.sheets[0]["rootTopic"]["children"]["attached"][0]["title"] = serde_json::json!("分支 A（已修改）");
        write_markdown_back(&doc, &mut src).unwrap();
        let written = std::fs::read_to_string(&md_path).unwrap();
        assert!(written.starts_with("---\ntitle: 测试笔记\ntags: [mindmap]\n---\n"));
        assert!(written.contains("## 分支 A（已修改）"));
        assert!(poll_external_change(&src).is_none());

        // Simulate external edit (e.g. Obsidian/VS Code).
        let external = "---\ntitle: 测试笔记\ntags: [mindmap]\n---\n# 中心主题\n## 分支 A（外部更新）\n## 分支 C\n";
        std::fs::write(&md_path, external).unwrap();
        // Force mtime check to see change even within same filesystem timestamp granularity.
        src.last_mtime = None;
        let (reloaded_text, _, new_hash) = poll_external_change(&src).expect("external edit detected");
        assert_ne!(new_hash, src.last_hash);
        let (reloaded_doc, _) = parse_markdown_file(&reloaded_text, "note");
        assert_eq!(
            reloaded_doc.sheets[0]["rootTopic"]["children"]["attached"][1]["title"],
            "分支 C"
        );
    }
}
