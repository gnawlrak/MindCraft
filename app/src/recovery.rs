use crate::document::Document;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub fn default_dir() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    let home = || std::env::var_os("HOME").map(PathBuf::from);
    let base = if cfg!(target_os = "macos") {
        home()?.join("Library/Application Support")
    } else if cfg!(windows) {
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| home().map(|h| h.join(".local/share")))?
    };
    Some(base.join("Branchbook/recovery"))
}

pub fn write_snapshot(dir: &Path, doc: &Document, source: Option<&Path>) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let archive = dir.join("autosave.xmind");
    doc.save(&archive)?;
    let meta = json!({
        "source": source.and_then(|p| p.to_str()),
        "title": doc.sheets.first().and_then(|s| s["rootTopic"]["title"].as_str()).unwrap_or("未命名导图"),
    });
    let meta_path = dir.join("meta.json");
    let data = serde_json::to_vec(&meta).map_err(|e| e.to_string())?;
    fs::write(meta_path, data).map_err(|e| e.to_string())
}

pub fn read_snapshot(dir: &Path) -> Option<(Document, Option<PathBuf>, String)> {
    let archive = dir.join("autosave.xmind");
    if !archive.is_file() {
        return None;
    }
    let doc = Document::open(&archive).ok()?;
    let meta: Value = fs::read(dir.join("meta.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let source = meta["source"].as_str().map(PathBuf::from);
    let title = meta["title"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or("未命名导图")
        .to_owned();
    Some((doc, source, title))
}

pub fn clear_snapshot(dir: &Path) {
    let _ = fs::remove_file(dir.join("autosave.xmind"));
    let _ = fs::remove_file(dir.join("meta.json"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_write_read_and_clear() {
        let dir = std::env::temp_dir().join(format!("mindcraft-recovery-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut doc = Document::blank();
        doc.sheets[0]["rootTopic"]["title"] = json!("自动恢复测试");
        let src = PathBuf::from("/tmp/example.xmind");
        write_snapshot(&dir, &doc, Some(&src)).unwrap();
        let (loaded, source, title) = read_snapshot(&dir).unwrap();
        assert_eq!(title, "自动恢复测试");
        assert_eq!(source.as_deref(), Some(src.as_path()));
        assert_eq!(loaded.sheets[0]["rootTopic"]["title"], "自动恢复测试");
        clear_snapshot(&dir);
        assert!(read_snapshot(&dir).is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
