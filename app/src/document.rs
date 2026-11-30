use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Cursor, Read, Seek, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

const CONTENT: &str = "content.json";
const ARCHIVE_LIMIT: u64 = 512 * 1024 * 1024;
const CONTENT_LIMIT: u64 = 32 * 1024 * 1024;
const IMAGE_LIMIT: u64 = 8 * 1024 * 1024;

// Clones used by undo keep the same immutable resource backing. Reopening the
// same path (even with identical sheet IDs) must invalidate cached textures.
fn workbook_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone)]
pub struct Document {
    pub sheets: Vec<Value>,
    // Keep a snapshot: Save As must still work if the original file goes away.
    archive: Option<Arc<Vec<u8>>>,
    // Undo snapshots contain sheet references. Keep bytes available for redo,
    // but only export newly created resources still used in the saved sheets.
    added_images: BTreeMap<String, Arc<Vec<u8>>>,
    added_marker_defs: BTreeSet<(String,String,String)>,
    pub(crate) resource_id: u64,
}

fn id() -> String {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let time = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    format!("{:x}-{:x}-{:x}", time, std::process::id(), SEQUENCE.fetch_add(1, Ordering::Relaxed))
}

pub fn topic(title: &str) -> Value {
    json!({"id":id(), "class":"topic", "title":title})
}

pub fn sheet(title: &str) -> Value {
    let mut root = topic("中心主题");
    root["structureClass"] = json!("org.xmind.ui.map.clockwise");
    json!({"id":id(), "class":"sheet", "title":title, "rootTopic":root})
}

fn validate(sheets: &[Value]) -> Result<(), String> {
    if sheets.is_empty() { return Err("content.json 中没有画布".into()); }
    for (i, s) in sheets.iter().enumerate() {
        if !s["rootTopic"].is_object() {
            return Err(format!("第 {} 张画布缺少 rootTopic", i + 1));
        }
    }
    Ok(())
}

fn read_limited(reader: impl Read, limit: u64, label: &str) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    reader.take(limit + 1).read_to_end(&mut bytes).map_err(|e| format!("{label}: {e}"))?;
    if bytes.len() as u64 > limit { return Err(format!("{label} 超过大小限制")); }
    Ok(bytes)
}

impl Document {
    pub(crate) fn from_sheets(sheets: Vec<Value>) -> Self {
        Self { sheets, archive: None, added_images: BTreeMap::new(), added_marker_defs: BTreeSet::new(), resource_id: workbook_id() }
    }

    pub fn blank() -> Self {
        Self::from_sheets(vec![sheet("画布 1")])
    }

    pub fn demo() -> Self {
        let mut s = sheet("周末路线");
        let root = &mut s["rootTopic"];
        root["title"] = json!("城市漫步");
        let branches = [
            ("清晨市集", ["挑一束花", "尝鲜豆浆"]),
            ("沿河慢走", ["过石桥", "听船笛"]),
            ("午后书店", ["翻旧地图", "写张明信片"]),
            ("日落天台", ["看晚霞", "拍合影"]),
        ];
        root["children"]["attached"] = Value::Array(branches.into_iter().map(|(title, leaves)| {
            let mut branch = topic(title);
            branch["children"]["attached"] = Value::Array(leaves.into_iter().map(topic).collect());
            branch
        }).collect());
        Self { sheets: vec![s], archive: None, added_images: BTreeMap::new(), added_marker_defs: BTreeSet::new(), resource_id: workbook_id() }
    }

    pub fn open(path: &Path) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::from_archive(read_limited(file, ARCHIVE_LIMIT, "Xmind")?)
    }

    pub fn from_archive(bytes: Vec<u8>) -> Result<Self, String> {
        let mut zip = ZipArchive::new(Cursor::new(&bytes)).map_err(|e| format!("Xmind ZIP: {e}"))?;
        let sheets: Vec<Value> = if zip.index_for_name(CONTENT).is_some() {
            let file = zip.by_name(CONTENT).map_err(|e| format!("{CONTENT}: {e}"))?;
            let content = read_limited(file, CONTENT_LIMIT, CONTENT)?;
            serde_json::from_slice(&content).map_err(|e| format!("{CONTENT}: {e}"))?
        } else if zip.index_for_name("content.xml").is_some() {
            let file = zip.by_name("content.xml").map_err(|e| format!("content.xml: {e}"))?;
            let content = read_limited(file, CONTENT_LIMIT, "content.xml")?;
            let xml = String::from_utf8(content).map_err(|e| format!("content.xml: {e}"))?;
            crate::import::parse_legacy_xmind_xml(&xml)?
        } else {
            return Err(format!("{CONTENT}: 未找到画布内容"));
        };
        validate(&sheets)?;
        Ok(Self { sheets, archive: Some(Arc::new(bytes)), added_images: BTreeMap::new(), added_marker_defs: BTreeSet::new(), resource_id: workbook_id() })
    }

    pub(crate) fn embed_art(&mut self, pixels: image::RgbaImage) -> Result<String, String> {
        let mut out = Cursor::new(Vec::new());
        pixels.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
        let bytes = out.into_inner();
        if let Some((member, _)) = self.added_images.iter().find(|(_, b)| b.as_slice() == bytes) {
            return Ok(format!("xap:{member}"));
        }
        let member = format!("resources/{}.png", id());
        self.added_images.insert(member.clone(), Arc::new(bytes));
        Ok(format!("xap:{member}"))
    }

    pub(crate) fn embed_attachment(&mut self, filename: &str, bytes: Vec<u8>) -> Result<String, String> {
        if bytes.len() as u64 > IMAGE_LIMIT {
            return Err("附件超过 8 MiB 大小限制".into());
        }
        let safe: String = filename
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' })
            .take(80)
            .collect();
        let safe = if safe.is_empty() { "file.bin".to_owned() } else { safe };
        let member = format!("resources/att-{}-{safe}", id());
        self.added_images.insert(member.clone(), Arc::new(bytes));
        Ok(format!("xap:{member}"))
    }

    pub(crate) fn image_member(src: &str) -> Option<&str> {
        let member = src.strip_prefix("xap:")?;
        let name = member.strip_prefix("resources/")?;
        if name.len() > 512 || name.contains(['/', '\\', '\0']) { return None; }
        let ext = name.rsplit_once('.')?.1;
        ["png", "jpg", "jpeg"].iter().any(|e| ext.eq_ignore_ascii_case(e)).then_some(member)
    }

    pub(crate) fn resource_member(src: &str) -> Option<&str> {
        let member = src.strip_prefix("xap:")?;
        let name = member.strip_prefix("resources/")?;
        (!name.is_empty() && name.len() <= 512 && !name.contains(['/', '\\', '\0'])).then_some(member)
    }

    // The marker importer passes a decoded, size-checked PNG and its native
    // content-addressed member. Reuse an imported workbook's identical member.
    pub(crate) fn embed_marker_png(&mut self, filename:&str, bytes: Vec<u8>) -> Result<String,String> {
        let member=format!("resources/{filename}.png"); let src=format!("xap:{member}");
        if filename.len()!=64 || !filename.bytes().all(|x|x.is_ascii_hexdigit()) || bytes.len() as u64 > IMAGE_LIMIT {return Err("无效的标记资源".into());}
        if let Some(old)=self.added_images.get(&member){return if old.as_slice()==bytes {Ok(src)}else{Err("标记资源冲突".into())};}
        if let Some(backing)=&self.archive {
            let mut archive=ZipArchive::new(Cursor::new(backing.as_slice())).map_err(|e|e.to_string())?;
            if archive.index_for_name(&member).is_some(){let f=archive.by_name(&member).map_err(|e|e.to_string())?;
                return if read_limited(f,IMAGE_LIMIT,"marker")?==bytes{Ok(src)}else{Err("工作簿标记资源冲突".into())};}
        }
        self.added_images.insert(member,Arc::new(bytes));Ok(src)
    }

    pub(crate) fn register_marker_def(&mut self,sheet:usize,group:&str,marker:&str){
        if let Some(id)=self.sheets[sheet]["id"].as_str(){self.added_marker_defs.insert((id.to_owned(),group.to_owned(),marker.to_owned()));}
    }

    fn export_sheets(&self)->std::borrow::Cow<'_,[Value]>{
        if self.added_marker_defs.is_empty(){return std::borrow::Cow::Borrowed(&self.sheets);}
        fn used(v:&Value,out:&mut BTreeSet<String>){match v{
            Value::Object(m)=>{if let Some(id)=m.get("markerId").and_then(Value::as_str){out.insert(id.into());}for child in m.values(){used(child,out);}},
            Value::Array(a)=>for child in a{used(child,out);},_=>(),}}
        let mut sheets=self.sheets.clone();for sheet in &mut sheets{
            let Some(id)=sheet["id"].as_str().map(str::to_owned)else{continue;};let mut refs=BTreeSet::new();used(&sheet["rootTopic"],&mut refs);
            if let Some(groups)=sheet.get_mut("customMarkerGroups").and_then(Value::as_array_mut){groups.retain_mut(|g|{
                let Some(gid)=g["id"].as_str().map(str::to_owned)else{return true;};let Some(ms)=g.get_mut("markers").and_then(Value::as_array_mut)else{return true;};
                let before=ms.len();ms.retain(|m|m["id"].as_str().is_none_or(|mid|refs.contains(mid)||m.as_object().is_none_or(|o|o.len()!=3)||!self.added_marker_defs.contains(&(id.clone(),gid.clone(),mid.to_owned()))));
                !ms.is_empty()||before==0||g.as_object().is_none_or(|o|o.len()!=2)
            });}}
        std::borrow::Cow::Owned(sheets)
    }

    pub(crate) fn read_resource_bytes(&self, member: &str) -> Option<Vec<u8>> {
        if let Some(bytes) = self.added_images.get(member) {
            return Some(bytes.as_ref().clone());
        }
        let backing = self.archive.as_ref()?;
        let mut archive = ZipArchive::new(Cursor::new(backing.as_slice())).ok()?;
        let entry = archive.by_name(member).ok()?;
        if entry.encrypted() || entry.size() > IMAGE_LIMIT {
            return None;
        }
        read_limited(entry, IMAGE_LIMIT, "image").ok()
    }

    pub(crate) fn image_job(&self, member: &str) -> Option<impl FnOnce() -> Option<image::RgbaImage> + Send + 'static> {
        let backing = self.archive.clone();
        let added = self.added_images.get(member).cloned();
        if backing.is_none() && added.is_none() { return None; }
        let member = member.to_owned();
        Some(move || {
            if let Some(bytes) = added {
                return image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).ok().map(|im| im.into_rgba8());
            }
            let backing = backing?;
            let mut archive = ZipArchive::new(Cursor::new(backing.as_slice())).ok()?;
            let entry = archive.by_name(&member).ok()?;
            if entry.encrypted() || entry.size() > IMAGE_LIMIT { return None; }
            let data = read_limited(entry, IMAGE_LIMIT, "image").ok()?;
            let format = image::guess_format(&data).ok()?;
            if !matches!(format, image::ImageFormat::Png | image::ImageFormat::Jpeg) { return None; }
            let mut reader = image::ImageReader::with_format(Cursor::new(data), format);
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(4096); limits.max_image_height = Some(4096);
            limits.max_alloc = Some(48 * 1024 * 1024);
            reader.limits(limits);
            let decoded = reader.decode().ok()?;
            Some(if decoded.width() > 384 || decoded.height() > 256 {
                decoded.thumbnail(384, 256).into_rgba8()
            } else { decoded.into_rgba8() })
        })
    }

    fn write_archive<W: Write + Seek>(&self, output: W, thumbnail: Option<&[u8]>) -> Result<W, Box<dyn std::error::Error>> {
        let mut zip = ZipWriter::new(output);
        let text_opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let binary_opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let sheets=self.export_sheets();
        let data = serde_json::to_vec(sheets.as_ref())?;
        if data.len() as u64 > CONTENT_LIMIT { return Err("content.json 超过大小限制".into()); }
        zip.start_file(CONTENT, text_opts)?;
        zip.write_all(&data)?;
        fn referenced<'a>(value: &'a Value, added: &BTreeMap<String, Arc<Vec<u8>>>, found: &mut BTreeSet<&'a str>) {
            match value {
                Value::String(s) => { if let Some(key) = Document::resource_member(s) { if added.contains_key(key) { found.insert(key); } } }
                Value::Array(a) => for v in a { referenced(v, added, found); },
                Value::Object(o) => for v in o.values() { referenced(v, added, found); },
                _ => (),
            }
        }
        let mut additions = BTreeSet::new();
        if !self.added_images.is_empty() {
            for sheet in sheets.iter() { referenced(sheet, &self.added_images, &mut additions); }
        }
        let rewrite_manifest = self.archive.is_none() || !additions.is_empty() || thumbnail.is_some();
        let mut manifest = json!({"file-entries":{"content.json":{},"metadata.json":{}}});
        if let Some(bytes) = &self.archive {
            let mut input = ZipArchive::new(Cursor::new(bytes.as_slice()))?;
            zip.set_raw_comment(input.comment().into());
            for i in 0..input.len() {
                let member = input.by_index_raw(i)?;
                if member.name() == "manifest.json" && rewrite_manifest {
                    drop(member);
                    manifest = serde_json::from_slice(&read_limited(input.by_index(i)?, CONTENT_LIMIT, "manifest.json")?)?;
                } else if member.name() == "Thumbnails/thumbnail.png" && thumbnail.is_some() {
                    continue;
                } else if member.name() != CONTENT {
                    if member.encrypted() { return Err("不支持加密附件".into()); }
                    zip.raw_copy_file(member)?;
                }
            }
        } else {
            zip.start_file("metadata.json", text_opts)?;
            let freeform = sheets.iter().any(|s| s["mindcraftFreeform"] == true);
            let meta = if freeform {
                json!({"dataStructureVersion":"3","mindcraftFormat":1})
            } else {
                json!({"dataStructureVersion":"3"})
            };
            serde_json::to_writer(&mut zip, &meta)?;
        }
        if let Some(png) = thumbnail {
            zip.start_file("Thumbnails/thumbnail.png", binary_opts)?;
            zip.write_all(png)?;
        }
        if rewrite_manifest {
            let entries = manifest["file-entries"].as_object_mut().ok_or("manifest.json 缺少 file-entries")?;
            if thumbnail.is_some() {
                entries.insert("Thumbnails/thumbnail.png".to_owned(), json!({}));
            }
            for name in additions {
                let opts = if Self::image_member(&format!("xap:{name}")).is_some() { binary_opts } else { text_opts };
                zip.start_file(name, opts)?;
                zip.write_all(&self.added_images[name])?;
                entries.insert(name.to_owned(), json!({}));
            }
            zip.start_file("manifest.json", text_opts)?;
            serde_json::to_writer(&mut zip, &manifest)?;
        }
        Ok(zip.finish()?)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        self.save_with_thumbnail(path, None)
    }

    pub fn save_with_thumbnail(&self, path: &Path, thumbnail: Option<&[u8]>) -> Result<(), String> {
        validate(&self.sheets)?;
        let temp = path.with_file_name(format!(".mindcraft-{}.tmp", id()));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let file = options.open(&temp).map_err(|e| format!("{}: {e}", temp.display()))?;
        let result = (|| -> Result<(), Box<dyn std::error::Error>> {
            let file = self.write_archive(file, thumbnail)?;
            if file.metadata()?.len() > ARCHIVE_LIMIT { return Err("Xmind 超过大小限制".into()); }
            if let Ok(existing) = fs::metadata(path) { file.set_permissions(existing.permissions())?; }
            file.sync_all()?;
            drop(file);
            fs::rename(&temp, path)?;
            Ok(())
        })();
        if result.is_err() { let _ = fs::remove_file(&temp); }
        result.map_err(|e| format!("{}: {e}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, HashSet};

    fn members(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
        let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
        (0..archive.len()).map(|i| {
            let mut entry = archive.by_index(i).unwrap();
            let mut body = Vec::new();
            entry.read_to_end(&mut body).unwrap();
            (entry.name().to_owned(), body)
        }).collect()
    }

    #[test]
    fn added_png_round_trip_merges_manifest_and_skips_unused_images() {
        let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default();
        archive.start_file(CONTENT, options).unwrap();
        serde_json::to_writer(&mut archive, &Document::blank().sheets).unwrap();
        archive.start_file("manifest.json", options).unwrap();
        serde_json::to_writer(&mut archive, &json!({"extension":7,"file-entries":{"other":{"media-type":"example"}}})).unwrap();
        archive.start_file("other", options).unwrap();archive.write_all(b"preserve").unwrap();
        let mut doc = Document::from_archive(archive.finish().unwrap().into_inner()).unwrap();
        let pixels = image::RgbaImage::from_pixel(4, 5, image::Rgba([33, 44, 55, 128]));
        let src = doc.embed_art(pixels.clone()).unwrap();
        assert_eq!(doc.embed_art(pixels.clone()).unwrap(), src);
        let name=Document::image_member(&src).unwrap();
        let before=members(&doc.write_archive(Cursor::new(Vec::new()), None).unwrap().into_inner());
        assert!(!before.contains_key(name));
        doc.sheets[0]["rootTopic"]["image"]=json!({"src":src});
        let written=doc.write_archive(Cursor::new(Vec::new()), None).unwrap().into_inner();
        let files=members(&written);assert_eq!(files["other"],b"preserve");
        let manifest:Value=serde_json::from_slice(&files["manifest.json"]).unwrap();
        assert_eq!(manifest["extension"],7);assert_eq!(manifest["file-entries"]["other"]["media-type"],"example");
        assert_eq!(manifest["file-entries"][name],json!({}));
        let reopened=Document::from_archive(written).unwrap();
        assert_eq!(reopened.sheets[0]["rootTopic"]["image"]["src"],src);
        assert_eq!(reopened.image_job(name).unwrap()().unwrap(),pixels);
    }

    #[test]
    fn embedded_preview_decodes_png_and_jpeg_without_changing_archive_members() {
        let sheet = json!({"rootTopic":{"id":"r","image":{"src":"xap:resources/p.png","align":"right"}}});
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let opt = SimpleFileOptions::default();
        zip.start_file(CONTENT, opt).unwrap();
        serde_json::to_writer(&mut zip, &vec![sheet]).unwrap();
        let input = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(3,2,image::Rgb([12,67,130])));
        for (path,format) in [("resources/p.png", image::ImageFormat::Png),("resources/j.jpeg", image::ImageFormat::Jpeg)] {
            let mut bytes=Cursor::new(Vec::new());input.write_to(&mut bytes,format).unwrap();
            zip.start_file(path,opt).unwrap();zip.write_all(bytes.get_ref()).unwrap();
        }
        zip.start_file("resources/vector.svg",opt).unwrap();zip.write_all(b"<svg/>").unwrap();
        zip.start_file("resources/bad.png",opt).unwrap();zip.write_all(b"not an image").unwrap();
        let original=zip.finish().unwrap().into_inner();let expected=members(&original);
        let doc=Document::from_archive(original).unwrap();
        for (name,tolerance) in [("p.png",0),("j.jpeg",5)] {
            let src=format!("xap:resources/{name}");let member=Document::image_member(&src).unwrap();
            let im=doc.image_job(member).unwrap()().unwrap();assert_eq!(im.dimensions(),(3,2));
            for (a,b) in im.get_pixel(0,0).0.into_iter().zip([12,67,130,255]) {assert!(a.abs_diff(b)<=tolerance);}
        }
        assert!(doc.image_job("resources/bad.png").unwrap()().is_none());
        for src in ["xap:resources/vector.svg","http://example.org/p.png","file:///tmp/p.png","xap:resources/../p.png"] {
            assert!(Document::image_member(src).is_none());
        }
        let output=doc.write_archive(Cursor::new(Vec::new()), None).unwrap().into_inner();assert_eq!(members(&output),expected);
    }

    #[test]
    fn demo_has_original_outline_and_unique_ids() {
        let doc = Document::demo();
        let s = &doc.sheets[0];
        let root = &s["rootTopic"];
        assert_eq!(s["title"], "周末路线");
        assert_eq!(root["title"], "城市漫步");
        let mut ids = HashSet::from([s["id"].as_str().unwrap()]);
        assert!(ids.insert(root["id"].as_str().unwrap()));
        let branches = root["children"]["attached"].as_array().unwrap();
        assert_eq!(branches.len(), 4);
        for branch in branches {
            assert!(ids.insert(branch["id"].as_str().unwrap()));
            let leaves = branch["children"]["attached"].as_array().unwrap();
            assert_eq!(leaves.len(), 2);
            for leaf in leaves {
                assert!(ids.insert(leaf["id"].as_str().unwrap()));
                assert!(leaf.get("children").is_none());
            }
        }
    }

    #[test]
    fn save_open_edit_and_failed_overwrite() {
        let path = std::env::temp_dir().join(format!("{}.xmind", id()));
        let mut doc = Document::blank();
        doc.sheets.push(sheet("第二张"));
        doc.sheets[1]["rootTopic"]["custom"] = json!({"nested":[false, 42]});
        doc.save(&path).unwrap();
        let mut zip = ZipArchive::new(File::open(&path).unwrap()).unwrap();
        for i in 0..zip.len() {
            assert_eq!(zip.by_index(i).unwrap().compression(), zip::CompressionMethod::Deflated);
        }
        let mut opened = Document::open(&path).unwrap();
        assert_eq!(opened.sheets, doc.sheets);
        opened.sheets[0]["title"] = json!("改名");
        opened.save(&path).unwrap();
        assert_eq!(opened.sheets, Document::open(&path).unwrap().sheets);
        let before = fs::read(&path).unwrap();
        let entries = members(&before);
        assert_eq!(serde_json::from_slice::<Value>(&entries["metadata.json"]).unwrap()["dataStructureVersion"], "3");
        assert!(serde_json::from_slice::<Value>(&entries["manifest.json"]).unwrap()["file-entries"]["content.json"].is_object());
        opened.sheets.clear();
        assert!(opened.save(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), before);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn save_with_thumbnail_writes_png_and_updates_manifest() {
        let path = std::env::temp_dir().join(format!("{}-thumb.xmind", id()));
        let doc = Document::demo();
        let thumb = crate::export::to_thumbnail_png(&doc.sheets[0], &doc, 0, 0).unwrap();
        doc.save_with_thumbnail(&path, Some(&thumb)).unwrap();
        let entries = members(&fs::read(&path).unwrap());
        assert_eq!(entries["Thumbnails/thumbnail.png"], thumb);
        let manifest: Value = serde_json::from_slice(&entries["manifest.json"]).unwrap();
        assert!(manifest["file-entries"]["Thumbnails/thumbnail.png"].is_object());
        let reopened = Document::open(&path).unwrap();
        let mut new_png = Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(2, 2, image::Rgba([9, 80, 140, 255]))
            .write_to(&mut new_png, image::ImageFormat::Png)
            .unwrap();
        reopened.save_with_thumbnail(&path, Some(new_png.get_ref())).unwrap();
        let updated = members(&fs::read(&path).unwrap());
        assert_eq!(updated["Thumbnails/thumbnail.png"], new_png.into_inner());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn imported_workbook_keeps_unknown_fields_and_all_extra_entries() {
        let mut sheets = Document::blank().sheets;
        sheets[0]["theme"] = json!({"id":"custom-theme","customAttr":42});
        sheets[0]["extensions"] = json!([{"provider":"example.custom.ext","content":{"flag":true}}]);
        sheets[0]["relationships"] = json!([{"id":"rel-1","end1Id":"a","end2Id":"b"}]);
        sheets[0]["rootTopic"]["customField"] = json!({"nested":[1, "keep"]});

        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        zip.set_raw_comment(b"workbook-comment".to_vec().into());
        let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let deflated = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file(CONTENT, stored).unwrap();
        serde_json::to_writer(&mut zip, &sheets).unwrap();
        zip.start_file("metadata.json", stored).unwrap();
        serde_json::to_writer(&mut zip, &json!({"dataStructureVersion":"3","creator":{"name":"Test"}})).unwrap();
        zip.start_file("manifest.json", stored).unwrap();
        serde_json::to_writer(&mut zip, &json!({"file-entries":{"content.json":{},"metadata.json":{},"Thumbnails/thumbnail.png":{},"resources/sample.bin":{}}})).unwrap();
        zip.start_file("Thumbnails/thumbnail.png", stored).unwrap();
        zip.write_all(b"\x89PNG\r\n\x1a\nfake-thumb").unwrap();
        zip.start_file("resources/sample.bin", deflated).unwrap();
        zip.write_all(&vec![0x5a; 256]).unwrap();

        let fixture = zip.finish().unwrap().into_inner();
        let mut expected = members(&fixture);
        let mut expected_sheets: Vec<Value> = serde_json::from_slice(&expected.remove(CONTENT).unwrap()).unwrap();
        expected_sheets[0]["rootTopic"]["title"] = json!("测试改名");

        let mut doc = Document::from_archive(fixture).unwrap();
        doc.sheets[0]["rootTopic"]["title"] = json!("测试改名");
        let path = std::env::temp_dir().join(format!("{}.xmind", id()));
        doc.save(&path).unwrap();
        let saved = fs::read(&path).unwrap();
        let mut actual = members(&saved);
        assert_eq!(serde_json::from_slice::<Vec<Value>>(&actual.remove(CONTENT).unwrap()).unwrap(), expected_sheets);
        assert_eq!(actual, expected);
        assert_eq!(ZipArchive::new(Cursor::new(saved)).unwrap().comment(), b"workbook-comment");
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn opens_legacy_xmind_content_xml_archive() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<xmap-content><sheet id="s1"><title>XML 画布</title>
<topic id="r1"><title>旧版根</title><children><topics type="attached"><topic id="c1"><title>子节点</title></topic></topics></children></topic>
</sheet></xmap-content>"#;
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let opt = SimpleFileOptions::default();
        zip.start_file("content.xml", opt).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
        let doc = Document::from_archive(zip.finish().unwrap().into_inner()).unwrap();
        assert_eq!(doc.sheets[0]["title"], "XML 画布");
        assert_eq!(doc.sheets[0]["rootTopic"]["children"]["attached"][0]["title"], "子节点");
    }
}
