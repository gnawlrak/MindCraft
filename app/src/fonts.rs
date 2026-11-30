use eframe::egui::{self, FontData, FontFamily};
use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
};

pub fn generation(ctx: &egui::Context) -> u64 {
    ctx.data(|d| d.get_temp::<u64>(egui::Id::new("mindcraft-font-gen")).unwrap_or(0))
}

#[derive(Clone, Debug)]
pub struct FontEntry {
    pub label: String,
    pub family: String,
    pub path: PathBuf,
    pub cjk: bool,
    pub group: &'static str,
}

#[derive(Default)]
struct FontRegistry {
    loaded: HashMap<String, Arc<FontData>>,
    failed: BTreeSet<String>,
    global_override: Option<(String, Arc<FontData>)>,
}

fn registry() -> &'static Mutex<FontRegistry> {
    static REG: OnceLock<Mutex<FontRegistry>> = OnceLock::new();
    REG.get_or_init(|| Mutex::new(FontRegistry::default()))
}

fn index_dir(dir: &Path, depth: u8, map: &mut HashMap<String, PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if depth > 0 {
                index_dir(&p, depth - 1, map);
            }
            continue;
        }
        let Some(ext) = p.extension().and_then(|s| s.to_str()) else { continue };
        if !matches!(ext.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc") {
            continue;
        }
        if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
            map.entry(name.to_ascii_lowercase()).or_insert(p);
        }
    }
}

fn system_font_index() -> HashMap<String, PathBuf> {
    let mut map = HashMap::new();
    let mut dirs = vec![
        PathBuf::from("/System/Library/Fonts"),
        PathBuf::from("/Library/Fonts"),
        PathBuf::from("/usr/share/fonts"),
        PathBuf::from("C:/Windows/Fonts"),
    ];
    if let Some(h) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(h).join("Library/Fonts"));
    }
    for dir in dirs {
        index_dir(&dir, 2, &mut map);
    }
    if let Ok(assets) = std::fs::read_dir("/System/Library/AssetsV2") {
        for entry in assets.flatten() {
            let p = entry.path();
            if p.file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|n| n.starts_with("com_apple_MobileAsset_Font"))
            {
                index_dir(&p, 3, &mut map);
            }
        }
    }
    map
}

fn is_non_text_font(stem: &str) -> bool {
    let lower = stem.to_ascii_lowercase();
    lower.contains("lastresort")
        || lower.contains("braille")
        || lower.contains("keyboard")
        || lower.contains("emoji")
        || lower == "symbol"
        || lower == "zapfdingbats"
        || lower.starts_with("stixint")
        || lower.starts_with("stixsiz")
        || lower.starts_with("stixvar")
        || lower.starts_with("stixnonuni")
        || lower.contains("adtnumeric")
        || lower.contains("ornaments")
}

pub fn catalog() -> &'static [FontEntry] {
    static CATALOG: OnceLock<Vec<FontEntry>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let index = system_font_index();
        let mut out = Vec::new();
        let mut seen_paths = BTreeSet::new();
        let mut seen_families = BTreeSet::new();

        let curated: &[(&str, &str, &str, bool, &[&str])] = &[
            // 中文字体
            ("苹方", "PingFang SC", "中文字体", true, &["PingFang.ttc", "msyh.ttc", "NotoSansCJK-Regular.ttc"]),
            ("冬青黑体", "Hiragino Sans GB", "中文字体", true, &["Hiragino Sans GB.ttc"]),
            ("华文黑体", "Heiti SC", "中文字体", true, &["STHeiti Medium.ttc", "STHEITI.ttf", "simhei.ttf"]),
            ("华文细黑", "Heiti Light", "中文字体", true, &["STHeiti Light.ttc"]),
            ("宋体", "Songti SC", "中文字体", true, &["Songti.ttc", "simsun.ttc", "NotoSerifCJK-Regular.ttc"]),
            ("楷体", "Kaiti SC", "中文字体", true, &["Kaiti.ttc", "simkai.ttf"]),
            ("圆体", "Yuanti SC", "中文字体", true, &["Yuanti.ttc", "ヒラギノ丸ゴ ProN W4.ttc"]),
            ("明朝体", "Hiragino Mincho", "中文字体", true, &["ヒラギノ明朝 ProN.ttc"]),
            // 无衬线
            ("SF Pro", "SF Pro", "无衬线", false, &["SFNS.ttf"]),
            ("SF Rounded", "SF Rounded", "无衬线", false, &["SFNSRounded.ttf"]),
            ("Helvetica Neue", "Helvetica Neue", "无衬线", false, &["HelveticaNeue.ttc"]),
            ("Avenir Next", "Avenir Next", "无衬线", false, &["Avenir Next.ttc"]),
            ("Futura", "Futura", "无衬线", false, &["Futura.ttc"]),
            ("Optima", "Optima", "无衬线", false, &["Optima.ttc"]),
            ("Gill Sans", "Gill Sans", "无衬线", false, &["GillSans.ttc"]),
            ("Arial", "Arial", "无衬线", false, &["Arial.ttf", "arial.ttf"]),
            ("Verdana", "Verdana", "无衬线", false, &["Verdana.ttf", "verdana.ttf"]),
            ("Trebuchet MS", "Trebuchet MS", "无衬线", false, &["Trebuchet MS.ttf"]),
            // 衬线
            ("New York", "New York", "衬线", false, &["NewYork.ttf"]),
            ("Georgia", "Georgia", "衬线", false, &["Georgia.ttf", "georgia.ttf"]),
            ("Times New Roman", "Times New Roman", "衬线", false, &["Times New Roman.ttf", "times.ttf"]),
            ("Palatino", "Palatino", "衬线", false, &["Palatino.ttc"]),
            ("Baskerville", "Baskerville", "衬线", false, &["Baskerville.ttc"]),
            ("Didot", "Didot", "衬线", false, &["Didot.ttc"]),
            ("Charter", "Charter", "衬线", false, &["Charter.ttc"]),
            ("Iowan Old Style", "Iowan Old Style", "衬线", false, &["Iowan Old Style.ttc"]),
            ("American Typewriter", "American Typewriter", "衬线", false, &["AmericanTypewriter.ttc"]),
            // 手写与展示
            ("Marker Felt", "Marker Felt", "手写与展示", false, &["MarkerFelt.ttc"]),
            ("Noteworthy", "Noteworthy", "手写与展示", false, &["Noteworthy.ttc"]),
            ("Chalkboard SE", "Chalkboard SE", "手写与展示", false, &["ChalkboardSE.ttc"]),
            ("Bradley Hand", "Bradley Hand", "手写与展示", false, &["Bradley Hand Bold.ttf"]),
            ("Apple Chancery", "Apple Chancery", "手写与展示", false, &["Apple Chancery.ttf"]),
            ("Comic Sans MS", "Comic Sans MS", "手写与展示", false, &["Comic Sans MS.ttf"]),
            ("Copperplate", "Copperplate", "手写与展示", false, &["Copperplate.ttc"]),
            // 等宽代码
            ("SF Mono", "SF Mono", "等宽代码", false, &["SFNSMono.ttf"]),
            ("Menlo", "Menlo", "等宽代码", false, &["Menlo.ttc"]),
            ("Monaco", "Monaco", "等宽代码", false, &["Monaco.ttf"]),
            ("Courier New", "Courier New", "等宽代码", false, &["Courier New.ttf", "cour.ttf"]),
            ("Andale Mono", "Andale Mono", "等宽代码", false, &["Andale Mono.ttf"]),
        ];

        for &(label, family, group, cjk, files) in curated {
            for &file in files {
                if let Some(path) = index.get(&file.to_ascii_lowercase()) {
                    seen_paths.insert(path.clone());
                    seen_families.insert(family.to_ascii_lowercase());
                    out.push(FontEntry {
                        label: label.to_owned(),
                        family: family.to_owned(),
                        path: path.clone(),
                        cjk,
                        group,
                    });
                    break;
                }
            }
        }

        // User-installed fonts from /Library/Fonts and ~/Library/Fonts
        let mut user_dirs = vec![PathBuf::from("/Library/Fonts")];
        if let Some(h) = std::env::var_os("HOME") {
            user_dirs.push(PathBuf::from(h).join("Library/Fonts"));
        }
        let mut user_fonts = Vec::new();
        for dir in user_dirs {
            let Ok(entries) = std::fs::read_dir(dir) else { continue };
            for entry in entries.flatten() {
                let p = entry.path();
                if seen_paths.contains(&p) {
                    continue;
                }
                let Some(ext) = p.extension().and_then(|s| s.to_str()) else { continue };
                if !matches!(ext.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc") {
                    continue;
                }
                let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else { continue };
                if is_non_text_font(stem) || !seen_families.insert(stem.to_ascii_lowercase()) {
                    continue;
                }
                seen_paths.insert(p.clone());
                user_fonts.push(FontEntry {
                    label: stem.to_owned(),
                    family: stem.to_owned(),
                    path: p,
                    cjk: false,
                    group: "用户字体",
                });
            }
        }
        user_fonts.sort_by(|a, b| a.label.cmp(&b.label));
        user_fonts.truncate(64);
        out.extend(user_fonts);
        out
    })
}

pub fn cjk_entries() -> Vec<&'static FontEntry> {
    catalog().iter().filter(|e| e.cjk).collect()
}

pub fn find_entry(family: &str) -> Option<&'static FontEntry> {
    let q = family.trim();
    if q.is_empty() {
        return None;
    }
    catalog()
        .iter()
        .find(|e| e.family.eq_ignore_ascii_case(q) || e.label.eq_ignore_ascii_case(q))
}

pub fn display_label(family: &str) -> String {
    match family.trim() {
        "" | "NeverMind" => "默认".to_owned(),
        "sans-serif" => "无衬线".to_owned(),
        "monospace" => "等宽".to_owned(),
        other => find_entry(other)
            .map(|e| e.label.clone())
            .unwrap_or_else(|| other.to_owned()),
    }
}

fn load_font_data(path: &Path) -> Option<Arc<FontData>> {
    const MAX_FONT_BYTES: u64 = 128 * 1024 * 1024;
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_FONT_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let mut face = FontData::from_owned(bytes);
    if path
        .file_name()
        .and_then(|s| s.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("Hiragino Sans GB.ttc"))
    {
        face.tweak.y_offset_factor = 0.24;
    }
    let arc = Arc::new(face);
    let probe_data = arc.clone();
    let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let mut defs = egui::FontDefinitions::empty();
        defs.font_data.insert("probe".into(), probe_data);
        defs.families
            .insert(FontFamily::Proportional, vec!["probe".into()]);
        let probe_ctx = egui::Context::default();
        probe_ctx.set_fonts(defs);
        let _ = probe_ctx.run(egui::RawInput::default(), |ctx| {
            ctx.fonts(|f| {
                let _ = f.layout_no_wrap(
                    "A中".into(),
                    egui::FontId::proportional(14.0),
                    egui::Color32::WHITE,
                );
            });
        });
    }))
    .is_ok();
    ok.then_some(arc)
}

fn rebuild_fonts(ctx: &egui::Context, reg: &FontRegistry) {
    let mut defs = crate::interface::font_definitions();
    let prop_defaults = defs
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    if let Some((ref name, ref data)) = reg.global_override {
        let key = format!("global:{name}");
        defs.font_data.insert(key.clone(), data.clone());
        if let Some(fam) = defs.families.get_mut(&FontFamily::Proportional) {
            fam.insert(0, key);
        }
    }

    for (family_name, data) in &reg.loaded {
        let key = format!("custom:{family_name}");
        defs.font_data.insert(key.clone(), data.clone());
        let mut chain = Vec::with_capacity(prop_defaults.len() + 1);
        chain.push(key);
        chain.extend(prop_defaults.iter().cloned());
        defs.families
            .insert(FontFamily::Name(family_name.clone().into()), chain);
    }

    ctx.data_mut(|d| {
        let next = d.get_temp::<u64>(egui::Id::new("mindcraft-font-gen")).unwrap_or(0) + 1;
        d.insert_temp(egui::Id::new("mindcraft-font-gen"), next);
    });
    ctx.set_fonts(defs);
    ctx.request_repaint();
}

pub fn font_data_for_family(family: &str) -> Option<Arc<FontData>> {
    let entry = find_entry(family)?;
    let mut reg = registry().lock().unwrap();
    if let Some(data) = reg.loaded.get(&entry.family) {
        return Some(data.clone());
    }
    if reg.failed.contains(&entry.family) {
        return None;
    }
    let Some(data) = load_font_data(&entry.path) else {
        reg.failed.insert(entry.family.clone());
        return None;
    };
    reg.loaded.insert(entry.family.clone(), data.clone());
    Some(data)
}

pub fn ensure_family(ctx: &egui::Context, family: &str) -> Option<FontFamily> {
    match family.trim() {
        "" | "NeverMind" | "sans-serif" => None,
        "monospace" => Some(FontFamily::Monospace),
        other => {
            let entry = find_entry(other)?;
            let fam = FontFamily::Name(entry.family.clone().into());
            if ctx.fonts(|f| f.families().contains(&fam)) {
                return Some(fam);
            }
            let pending_id = egui::Id::new(("font-pending", entry.family.as_str()));
            if ctx.data(|d| d.get_temp::<bool>(pending_id).unwrap_or(false)) {
                ctx.request_repaint();
                return None;
            }
            let mut reg = registry().lock().unwrap();
            if reg.failed.contains(&entry.family) {
                return None;
            }
            if !reg.loaded.contains_key(&entry.family) {
                let Some(data) = load_font_data(&entry.path) else {
                    reg.failed.insert(entry.family.clone());
                    return None;
                };
                reg.loaded.insert(entry.family.clone(), data);
            }
            ctx.data_mut(|d| d.insert_temp(pending_id, true));
            rebuild_fonts(ctx, &reg);
            None
        }
    }
}

pub fn apply_global_system_font(ctx: &egui::Context, name: &str, path: &Path) -> bool {
    let Some(data) = load_font_data(path) else {
        return false;
    };
    let mut reg = registry().lock().unwrap();
    reg.global_override = Some((name.to_owned(), data));
    rebuild_fonts(ctx, &reg);
    true
}

pub fn reset_global_system_font(ctx: &egui::Context) {
    let mut reg = registry().lock().unwrap();
    reg.global_override = None;
    rebuild_fonts(ctx, &reg);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Color32, FontId};

    #[test]
    fn catalog_discovers_curated_fonts_and_excludes_non_text_fonts() {
        let list = catalog();
        if cfg!(target_os = "macos") {
            assert!(list.len() >= 15, "expected >= 15 curated fonts, got {}", list.len());
            assert!(cjk_entries().len() >= 4, "expected >= 4 CJK fonts");
            assert!(find_entry("Georgia").is_some());
            assert!(find_entry("Songti SC").is_some());
            assert!(find_entry("Menlo").is_some());
        }
        assert!(!list.iter().any(|e| e.family.to_ascii_lowercase().contains("lastresort")));
        assert!(!list.iter().any(|e| e.family.to_ascii_lowercase().contains("braille")));
    }

    #[test]
    fn ensure_family_and_global_font_preserve_icons_cjk_and_symbols() {
        if !cfg!(target_os = "macos") {
            return;
        }
        let ctx = egui::Context::default();
        crate::interface::style(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |_| {});

        let georgia = ensure_family(&ctx, "Georgia");
        assert!(georgia.is_none(), "first frame must defer FontFamily::Name until set_fonts takes effect");
        let songti = ensure_family(&ctx, "Songti SC");
        assert!(songti.is_none());

        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            let georgia = ensure_family(ctx, "Georgia").expect("Georgia font family active on next frame");
            let songti = ensure_family(ctx, "Songti SC").expect("Songti SC font family active on next frame");
            assert!(ctx.fonts(|f| f.families().contains(&georgia)));
            assert!(ctx.fonts(|f| f.families().contains(&songti)));
            ctx.fonts(|f| {
                let fid = FontId::new(14.0, georgia.clone());
                let missing = f.layout_no_wrap("\u{10FFFE}".into(), fid.clone(), Color32::WHITE).rows[0].glyphs[0].uv_rect;
                for ch in ["中", "⇧", "⌘"] {
                    let g = f.layout_no_wrap(ch.into(), fid.clone(), Color32::WHITE);
                    assert_ne!(g.rows[0].glyphs[0].uv_rect, missing, "missing fallback glyph for {ch}");
                }
                let icon_fid = FontId::new(14.0, FontFamily::Name("lucide".into()));
                let icon_g = f.layout_no_wrap("\u{e0f8}".into(), icon_fid, Color32::WHITE);
                assert!(!icon_g.rows[0].glyphs.is_empty());
            });
        });

        let entry = find_entry("Georgia").unwrap();
        assert!(apply_global_system_font(&ctx, &entry.label, &entry.path));
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            ctx.fonts(|f| {
                let fid = FontId::proportional(14.0);
                let missing = f.layout_no_wrap("\u{10FFFE}".into(), fid.clone(), Color32::WHITE).rows[0].glyphs[0].uv_rect;
                for ch in ["中", "⇧", "⌘"] {
                    let g = f.layout_no_wrap(ch.into(), fid.clone(), Color32::WHITE);
                    assert_ne!(g.rows[0].glyphs[0].uv_rect, missing, "missing global fallback glyph for {ch}");
                }
            });
        });
        reset_global_system_font(&ctx);
    }

    #[test]
    fn switching_font_mid_frame_never_panics_and_renders_on_next_frame() {
        if !cfg!(target_os = "macos") {
            return;
        }
        let ctx = egui::Context::default();
        crate::interface::style(&ctx);
        let mut doc = crate::document::Document::demo();
        doc.sheets[0]["style"]["properties"]["cjk-font-family"] = serde_json::json!("Songti SC");
        doc.sheets[0]["rootTopic"]["style"]["properties"]["fo:font-family"] = serde_json::json!("Georgia");
        let mut canvas = crate::canvas::Canvas::default();
        let selected = doc.sheets[0]["rootTopic"]["id"].as_str().unwrap().to_owned();
        let mut edit = None;

        for _ in 0..3 {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    canvas.show(ui, &doc.sheets[0], &selected, &mut edit, &doc);
                });
            });
        }
        assert!(ensure_family(&ctx, "Georgia").is_some());
        assert!(ensure_family(&ctx, "Songti SC").is_some());
    }

    #[test]
    fn all_curated_catalog_fonts_load_and_render_without_panic() {
        let ctx = egui::Context::default();
        crate::interface::style(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |_| {});

        for entry in catalog().iter().filter(|e| e.group != "用户字体") {
            assert!(
                load_font_data(&entry.path).is_some(),
                "curated font failed validation: {} ({:?})",
                entry.family,
                entry.path
            );
            let _ = ensure_family(&ctx, &entry.family);
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                if let Some(fam) = ensure_family(ctx, &entry.family) {
                    ctx.fonts(|f| {
                        let _ = f.layout_no_wrap(
                            "MindCraft 导图 123".into(),
                            FontId::new(14.0, fam),
                            Color32::WHITE,
                        );
                    });
                }
            });
        }
    }
}
