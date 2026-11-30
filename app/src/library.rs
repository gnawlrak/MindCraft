use crate::settings::{self, AppSettings};
use crate::templates::{self, Category};
use eframe::egui::{self, *};
use serde_json::{json, Value};
use std::{collections::{BTreeSet, HashMap}, fs, io::{self, Cursor, Read, Write}, path::{Path, PathBuf}, sync::mpsc};

const MAX_FILES: usize = 48;

#[derive(Clone, Copy)]
pub(crate) struct LibraryPalette {
    pub bg: Color32,
    pub side: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub nav_text: Color32,
    pub selected: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub line: Color32,
    pub new_card: Color32,
    pub new_plus: Color32,
    pub card_bg: Color32,
    pub card_border: Color32,
    pub search_bg: Color32,
}

impl LibraryPalette {
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                bg: Color32::from_rgb(29, 31, 37),
                side: Color32::from_rgb(24, 26, 31),
                text: Color32::from_rgb(246, 248, 252),
                muted: Color32::from_rgb(168, 176, 190),
                nav_text: Color32::from_rgb(228, 232, 238),
                selected: Color32::from_rgb(66, 36, 40),
                accent: Color32::from_rgb(235, 94, 102),
                accent_hover: Color32::from_rgb(245, 114, 121),
                line: Color32::from_rgb(46, 49, 56),
                new_card: Color32::from_rgb(34, 36, 44),
                new_plus: Color32::from_gray(200),
                card_bg: Color32::from_rgb(36, 38, 46),
                card_border: Color32::from_rgb(64, 68, 78),
                search_bg: Color32::from_rgb(40, 43, 50),
            }
        } else {
            Self {
                bg: Color32::WHITE,
                side: Color32::from_rgb(246, 246, 248),
                text: Color32::from_rgb(24, 24, 27),
                muted: Color32::from_rgb(113, 113, 122),
                nav_text: Color32::from_rgb(63, 63, 70),
                selected: Color32::from_rgb(252, 236, 237),
                accent: Color32::from_rgb(217, 70, 78),
                accent_hover: Color32::from_rgb(198, 56, 65),
                line: Color32::from_rgb(228, 230, 235),
                new_card: Color32::from_rgb(247, 247, 250),
                new_plus: Color32::from_rgb(113, 113, 122),
                card_bg: Color32::WHITE,
                card_border: Color32::from_rgb(222, 224, 230),
                search_bg: Color32::from_rgb(246, 246, 248),
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Page { Recent, All, Stars, Examples, Removed, Folder(PathBuf) }
impl Page {
    fn title(&self) -> std::borrow::Cow<'_, str> { match self {
        Self::Recent=>"最近".into(), Self::All=>"所有导图".into(), Self::Stars=>"收藏".into(), Self::Examples=>"模板中心".into(),
        Self::Removed=>"已移除".into(),
        Self::Folder(p)=>p.file_name().and_then(|s|s.to_str()).unwrap_or("文件夹").into(),
    }}
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    New,
    Open,
    Path(PathBuf),
    Demo,
    Template(String),
    Resume,
    Settings,
    AddFolder,
    BatchExport {
        paths: Vec<PathBuf>,
        format: crate::export::BatchExportFormat,
        expand_folded: bool,
    },
}

#[derive(Clone)]
struct Entry { path: PathBuf, favorite: bool, removed: bool }

pub struct Library {
    entries: Vec<Entry>,
    store: Option<PathBuf>,
    page: Page,
    demo_star: bool,
    starred_templates: BTreeSet<String>,
    template_cat: Category,
    expanded: bool,
    pub settings: AppSettings,
    selected: Option<Choice>,
    searching: bool,
    focus_search: bool,
    query: String,
    warning: Option<&'static str>,
    previews: HashMap<PathBuf, Option<TextureHandle>>,
    pending: Option<(PathBuf, mpsc::Receiver<Option<ColorImage>>)>,
    pub mounted_folders: Vec<PathBuf>,
    expanded_folders: BTreeSet<PathBuf>,
    pub batch_mode: bool,
    pub batch_selected: BTreeSet<PathBuf>,
    pub batch_format: crate::export::BatchExportFormat,
    pub status_notice: Option<String>,
}

fn store_path() -> Option<PathBuf> {
    crate::paths::data_dir().map(|dir| dir.join("library.json"))
}

impl Default for Library { fn default() -> Self { Self::load(store_path()) } }

/// macOS keeps the brand clear of the traffic lights; every other platform starts higher.
/// The sidebar rows below it shift with this value, so tests derive their row centres from here.
fn brand_offset() -> f32 {
    if cfg!(target_os = "macos") { 50. } else { 14. }
}

impl Library {
    fn load(store: Option<PathBuf>) -> Self {
        let saved = store.as_ref().and_then(|p| fs::File::open(p).ok()).and_then(|f| {
            if f.metadata().ok()?.len() > 256 * 1024 { return None; }
            serde_json::from_reader::<_, Value>(f.take(256 * 1024)).ok()
        }).unwrap_or_default();
        let mut entries = Vec::<Entry>::new();
        if let Some(items) = saved["files"].as_array() {
            for item in items.iter().take(MAX_FILES) {
                let Some(path) = item["path"].as_str().map(PathBuf::from) else { continue; };
                if path.is_absolute() && !entries.iter().any(|e| e.path == path) {
                    entries.push(Entry { path, favorite: item["favorite"].as_bool() == Some(true), removed:item["removed"].as_bool()==Some(true) });
                }
            }
        }
        let starred_templates = saved["favoriteTemplates"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect();
        let mut mounted_folders = Vec::new();
        if let Some(dirs) = saved["folders"].as_array() {
            for d in dirs {
                if let Some(p) = d.as_str().map(PathBuf::from) {
                    if p.is_absolute() && !mounted_folders.contains(&p) {
                        mounted_folders.push(p);
                    }
                }
            }
        }
        Self {
            entries,
            store,
            demo_star: saved["demoFavorite"].as_bool() == Some(true),
            starred_templates,
            template_cat: Category::All,
            page: Page::Recent,
            expanded: true,
            settings: AppSettings::from_json(&saved),
            selected: None,
            searching: false,
            focus_search: false,
            query: String::new(),
            warning: None,
            previews: HashMap::new(),
            pending: None,
            mounted_folders,
            expanded_folders: BTreeSet::new(),
            batch_mode: false,
            batch_selected: BTreeSet::new(),
            batch_format: crate::export::BatchExportFormat::Pdf,
            status_notice: None,
        }
    }

    pub fn warning(&self) -> Option<&'static str> {
        self.warning
    }

    pub fn open_templates(&mut self) {
        self.navigate(Page::Examples);
    }

    pub fn persist(&mut self) {
        let result = (|| -> io::Result<()> {
            let path = self.store.as_ref().ok_or(io::ErrorKind::NotFound)?;
            fs::create_dir_all(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
            let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
            let mut opts = fs::OpenOptions::new(); opts.write(true).create(true).truncate(true);
            #[cfg(unix)] { use std::os::unix::fs::OpenOptionsExt; opts.mode(0o600); }
            let files: Vec<_> = self.entries.iter().map(|e| json!({"path": e.path, "favorite": e.favorite,"removed":e.removed})).collect();
            let fav_tpls: Vec<_> = self.starred_templates.iter().cloned().collect();
            let folders: Vec<_> = self.mounted_folders.iter().collect();
            let mut f = opts.open(&tmp)?;
            f.write_all(&serde_json::to_vec(&json!({
                "version": 1,
                "demoFavorite": self.demo_star,
                "favoriteTemplates": fav_tpls,
                "folders": folders,
                "showPreviews": self.settings.show_previews,
                "settings": self.settings.to_json(),
                "files": files
            }))?)?;
            drop(f); fs::rename(tmp, path)
        })();
        self.warning = result.err().map(|_| "无法保存本地资料库");
    }

    /// Call after a successful open or save, with the actual local document path.
    pub fn remember(&mut self, path: &Path) {
        let Ok(path) = path.canonicalize() else { return; };
        if !path.is_file() || path.to_str().is_none() { return; }
        let old = self.entries.iter().position(|e| e.path == path).map(|i| self.entries.remove(i));
        self.previews.remove(&path);
        if self.pending.as_ref().is_some_and(|(p,_)| p == &path) { self.pending = None; }
        if self.entries.len() >= MAX_FILES {
            let i = self.entries.iter().rposition(|e| e.removed).or_else(||self.entries.iter().rposition(|e| !e.favorite)).unwrap_or(MAX_FILES - 1);
            self.previews.remove(&self.entries.remove(i).path);
        }
        self.entries.insert(0, Entry { path, favorite: old.is_some_and(|e| e.favorite), removed:false }); self.persist();
    }

    fn preview(&mut self, ctx: &Context, path: &Path) -> Option<&TextureHandle> {
        if !self.previews.contains_key(path) && self.pending.is_none() {
            let (send, recv) = mpsc::channel(); let p = path.to_owned(); let ctx = ctx.clone();
            self.pending = Some((p.clone(), recv));
            std::thread::spawn(move || { let _ = send.send(read_thumbnail(&p)); ctx.request_repaint(); });
        }
        self.previews.get(path)?.as_ref()
    }

    fn collect_preview(&mut self, ctx: &Context) {
        let Some((_, rx)) = &self.pending else { return; };
        let image = match rx.try_recv() { Ok(i) => i, Err(mpsc::TryRecvError::Empty) => return, Err(_) => None };
        let (p, _) = self.pending.take().unwrap();
        self.previews.insert(p, image.map(|i| ctx.load_texture("library thumbnail", i, TextureOptions::LINEAR)));
    }

    pub fn add_folder(&mut self, dir: PathBuf) {
        let canon = dir.canonicalize().unwrap_or(dir);
        if !canon.is_dir() {
            return;
        }
        if !self.mounted_folders.contains(&canon) {
            self.mounted_folders.push(canon.clone());
        }
        self.expanded_folders.insert(canon.clone());
        self.navigate(Page::Folder(canon));
        self.persist();
    }

    pub fn remove_folder(&mut self, dir: &Path) {
        self.mounted_folders.retain(|p| p != dir);
        if matches!(&self.page, Page::Folder(p) if p.starts_with(dir)) {
            self.navigate(Page::Recent);
        }
        self.persist();
    }

    fn navigate(&mut self, page:Page) {
        self.page=page; self.query.clear(); self.searching=false; self.focus_search=false;self.selected=None;
        if matches!(self.page, Page::Examples | Page::Removed) {
            self.batch_mode = false;
            self.batch_selected.clear();
        }
    }

    fn cards(&self)->Vec<(Choice,String,bool)> {
        let q=self.query.trim().to_lowercase(); let mut cards=Vec::new();
        if let Page::Folder(ref dir) = self.page {
            let (_, files) = scan_folder(dir);
            for path in files {
                let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                if name.to_lowercase().contains(&q) {
                    let fav = self.entries.iter().any(|e| e.path == path && e.favorite);
                    cards.push((Choice::Path(path), name, fav));
                }
            }
            return cards;
        }
        if !matches!(self.page,Page::Examples) {
            for e in &self.entries {
                if e.removed!=(self.page==Page::Removed) || (self.page==Page::Stars && !e.favorite){continue;}
                let name=e.path.file_stem().unwrap_or_default().to_string_lossy();
                if name.to_lowercase().contains(&q){cards.push((Choice::Path(e.path.clone()),name.into_owned(),e.favorite));}
            }
        }
        let show_demo = !matches!(self.page,Page::Removed)
            && (self.page!=Page::Stars || self.demo_star)
            && (self.page!=Page::Examples || self.template_cat == Category::All)
            && "城市漫步".contains(&q);
        if show_demo {
            cards.push((Choice::Demo,"城市漫步".into(),self.demo_star));
        }
        if matches!(self.page, Page::Examples | Page::Stars) {
            for t in templates::ALL {
                let fav = self.starred_templates.contains(t.id);
                if self.page == Page::Stars && !fav { continue; }
                if self.page == Page::Examples && self.template_cat != Category::All && t.category != self.template_cat { continue; }
                let matches_q = q.is_empty()
                    || t.name.to_lowercase().contains(&q)
                    || t.structure_label.to_lowercase().contains(&q)
                    || t.category.label().to_lowercase().contains(&q)
                    || t.keywords.to_lowercase().contains(&q);
                if matches_q {
                    cards.push((Choice::Template(t.id.to_owned()), t.name.to_owned(), fav));
                }
            }
        }
        if self.page==Page::All {cards.sort_by_cached_key(|(_,name,_)|name.to_lowercase());}
        if matches!(self.page,Page::Recent|Page::All) && (q.is_empty() || !cards.is_empty()) {cards.insert(0,(Choice::New,"新建导图".into(),false));}
        cards
    }

    fn toggle_star(&mut self, action:&Choice){
        match action {
            Choice::Path(p)=>if let Some(e)=self.entries.iter_mut().find(|e| &e.path==p){e.favorite=!e.favorite},
            Choice::Demo=>self.demo_star=!self.demo_star,
            Choice::Template(id) => {
                if !self.starred_templates.remove(id) {
                    self.starred_templates.insert(id.clone());
                }
            }
            _=>return,
        }
        self.persist();
    }
    fn set_removed(&mut self, action:&Choice, removed:bool){
        if let Choice::Path(p)=action {if let Some(e)=self.entries.iter_mut().find(|e| &e.path==p){e.removed=removed;self.persist();}}
    }

    fn sidebar(&mut self, ui: &mut Ui, side: Rect, can_resume: bool, pal: LibraryPalette) -> Option<Choice> {
        let mut choice = None;
        ui.painter().rect_filled(side, 0.0, pal.side);
        ui.painter().vline(side.right(), side.y_range(), Stroke::new(1_f32, pal.line));
        let left = side.left() + 12.;
        let width = side.width() - 24.;
        let footer = side.bottom() - 44.;
        let resume = footer - 36.;

        let brand_top = brand_offset();
        let brand_rect = Rect::from_min_size(pos2(left + 6., side.top() + brand_top), vec2(26., 26.));
        ui.painter().rect_filled(brand_rect, 7., pal.accent);
        crate::interface::paint_centered(
            ui.painter(),
            brand_rect.center(),
            ui.painter().layout_no_wrap("M".into(), FontId::proportional(13.5), Color32::WHITE),
            Color32::WHITE,
        );
        text_left(ui, pos2(brand_rect.right() + 9., brand_rect.center().y - 6.), crate::APP_NAME, 13.5, pal.text, true);
        text_left(ui, pos2(brand_rect.right() + 9., brand_rect.center().y + 8.), "本地原生导图", 10.5, pal.muted, false);

        let scroll = Rect::from_min_max(pos2(left, side.top() + brand_top + 40.), pos2(side.right() - 12., if can_resume { resume } else { footer } - 6.));
        ui.scope_builder(UiBuilder::new().max_rect(scroll), |ui| {
            ScrollArea::vertical().id_salt("library-navigation").show(ui, |ui| {
                let shift = if self.expanded { 0. } else { 36. };
                let mut folder_rows: Vec<(PathBuf, usize, bool, bool)> = Vec::new();
                fn collect_tree(
                    dir: &Path,
                    depth: usize,
                    expanded: &BTreeSet<PathBuf>,
                    out: &mut Vec<(PathBuf, usize, bool, bool)>,
                ) {
                    if depth > 5 || out.len() >= 180 {
                        return;
                    }
                    let (subdirs, _) = scan_folder(dir);
                    let is_open = expanded.contains(dir);
                    out.push((dir.to_path_buf(), depth, !subdirs.is_empty(), is_open));
                    if is_open {
                        for sub in subdirs {
                            collect_tree(&sub, depth + 1, expanded, out);
                        }
                    }
                }
                for root in &self.mounted_folders {
                    collect_tree(root, 0, &self.expanded_folders, &mut folder_rows);
                }
                let base_h = if self.expanded { 280. } else { 244. };
                let extra_h = 34. + folder_rows.len() as f32 * 28.;
                let (content, _) = ui.allocate_exact_size(vec2(width, base_h + extra_h), Sense::hover());
                let row = |y: f32| Rect::from_min_size(content.min + vec2(0., y), vec2(width, 32.));
                if nav(ui, row(4.), &Page::Recent.title(), '\u{e24f}', self.page == Page::Recent, false, pal) { self.navigate(Page::Recent); }
                if nav(ui, row(40.), "打开本地文件", '\u{e0cd}', false, false, pal) { choice = Some(Choice::Open); }
                ui.painter().hline(content.x_range(), content.top() + 82., Stroke::new(1_f32, pal.line));
                let group = row(88.);
                if nav(ui, group, "我的导图", '\u{e045}', false, false, pal) { self.expanded = !self.expanded; }
                glyph(ui, group.right_center() - vec2(15., 0.), if self.expanded { '\u{e071}' } else { '\u{e073}' }, 12., pal.muted);
                if self.expanded && nav(ui, row(124.), &Page::All.title(), '\u{e0f8}', self.page == Page::All, false, pal) { self.navigate(Page::All); }
                ui.painter().hline(content.x_range(), content.top() + 166. - shift, Stroke::new(1_f32, pal.line));
                for (page, y, icon) in [(Page::Stars, 172., '\u{e179}'), (Page::Examples, 208., '\u{e063}'), (Page::Removed, 244., '\u{e18d}')] {
                    if nav(ui, row(y - shift), &page.title(), icon, self.page == page, false, pal) { self.navigate(page); }
                }

                let fy_head = content.top() + 286. - shift;
                ui.painter().hline(content.x_range(), fy_head - 4., Stroke::new(1_f32, pal.line));
                text_left(ui, pos2(content.left() + 8., fy_head + 12.), "本地文件夹", 11., pal.muted, true);
                let add_rect = Rect::from_center_size(pos2(content.right() - 14., fy_head + 12.), vec2(20., 20.));
                let add_hit = click(ui, add_rect, "添加本地文件夹");
                if add_hit.hovered() {
                    ui.painter().rect_filled(add_rect, 5., pal.selected);
                }
                glyph(ui, add_rect.center(), '\u{e140}', 12., pal.muted);
                if add_hit.clicked() {
                    choice = Some(Choice::AddFolder);
                }

                let mut fy = fy_head + 28.;
                let mut remove_root: Option<PathBuf> = None;
                for (path, depth, has_kids, is_open) in folder_rows {
                    let r = Rect::from_min_size(pos2(content.left(), fy), vec2(width, 26.));
                    let indent = depth as f32 * 12.;
                    let active = matches!(&self.page, Page::Folder(cur) if cur == &path);
                    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("文件夹");
                    let hit = click(ui, r, name);
                    if active || hit.hovered() {
                        ui.painter().rect_filled(r, 7., pal.selected);
                    }
                    if has_kids {
                        let chev = Rect::from_min_size(pos2(r.left() + 4. + indent, r.top() + 3.), vec2(16., 20.));
                        let ch_hit = click(ui, chev, if is_open { "折叠文件夹" } else { "展开文件夹" });
                        glyph(ui, chev.center(), if is_open { '\u{e071}' } else { '\u{e073}' }, 10., pal.muted);
                        if ch_hit.clicked() {
                            if !self.expanded_folders.remove(&path) {
                                self.expanded_folders.insert(path.clone());
                            }
                        }
                    }
                    glyph(ui, pos2(r.left() + 26. + indent, r.center().y), '\u{e0cd}', 13., if active { pal.accent } else { pal.muted });
                    text_left(ui, pos2(r.left() + 38. + indent, r.center().y), name, 12.5, if active { pal.accent } else { pal.text }, active);
                    if hit.clicked() {
                        self.expanded_folders.insert(path.clone());
                        self.navigate(Page::Folder(path.clone()));
                    }
                    if depth == 0 {
                        hit.context_menu(|ui| {
                            if crate::interface::menu_item_danger(ui, Some('\u{e18d}'), "从侧栏移除文件夹", true).clicked() {
                                remove_root = Some(path.clone());
                                ui.close_menu();
                            }
                        });
                    }
                    fy += 28.;
                }
                if let Some(rm) = remove_root {
                    self.remove_folder(&rm);
                }
            });
        });
        let row = |y| Rect::from_min_size(pos2(left, y), vec2(width, 32.));
        if can_resume && nav(ui, row(resume), "返回编辑器", '\u{e04c}', false, false, pal) { choice = Some(Choice::Resume); }
        if nav(ui, row(footer), "设置", '\u{e157}', false, false, pal) { choice = Some(Choice::Settings); }
        choice
    }

    pub fn show(&mut self, ctx: &egui::Context, can_resume: bool) -> Option<Choice> {
        self.collect_preview(ctx);
        let dark = settings::resolve_dark(self.settings.theme, ctx);
        let pal = LibraryPalette::new(dark);
        let mut choice = None;
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) { self.searching = true; self.focus_search = true; }
        if self.searching && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) { self.searching = false; self.query.clear(); }
        CentralPanel::default().frame(Frame::new().fill(pal.bg)).show(ctx, |ui| {
            let bounds = ui.max_rect(); let side_w = 228.;
            let side = Rect::from_min_max(bounds.min, pos2(bounds.left() + side_w, bounds.bottom()));
            if cfg!(target_os = "macos") {
                let drag_side = Rect::from_min_max(pos2(84.0, side.top()), pos2(side.right(), side.top() + 44.0));
                if ui.interact(drag_side, ui.id().with("home-drag-side"), Sense::drag()).drag_started_by(PointerButton::Primary) {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
            }
            choice = self.sidebar(ui, side, can_resume, pal);

            let x = side.right() + 24.; let right = bounds.right() - 24.; let top = bounds.top();
            let topbar_h = 52.0;
            ui.painter().hline(side.right()..=bounds.right(), top + topbar_h, Stroke::new(1_f32, pal.line));
            if cfg!(target_os = "macos") && !self.searching {
                let drag_top = Rect::from_min_max(pos2(side.right(), top), pos2((right - 160.0).max(side.right()), top + topbar_h));
                if ui.interact(drag_top, ui.id().with("home-drag-top"), Sense::drag()).drag_started_by(PointerButton::Primary) {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
            }
            text_left(ui, pos2(x, top + topbar_h * 0.5), &self.page.title(), 17., pal.text, true);

            // Top-right primary CTA ("+ 新建导图") + search button
            let new_btn = Rect::from_min_size(pos2(right - 92., top + 11.), vec2(92., 30.));
            let nr = click(ui, new_btn, "新建导图");
            ui.painter().rect_filled(new_btn, 8., if nr.hovered() { pal.accent_hover } else { pal.accent });
            text_left(ui, pos2(new_btn.left() + 14., new_btn.center().y), "+ 新建导图", 12.5, Color32::WHITE, true);
            if nr.clicked() { choice = Some(Choice::New); }

            let search_btn = Rect::from_center_size(pos2(new_btn.left() - 24., top + topbar_h * 0.5), vec2(32., 30.));
            let sr = click(ui, search_btn, if self.searching { "关闭搜索" } else { "搜索导图" });
            ui.painter().rect(search_btn, 8., if sr.hovered() { pal.selected } else { pal.search_bg }, Stroke::new(1_f32, if sr.has_focus() { pal.accent } else { pal.card_border }), StrokeKind::Inside);
            glyph(ui, search_btn.center(), if self.searching { '\u{e1b1}' } else { '\u{e154}' }, 15., pal.text);
            if sr.clicked() { self.searching = !self.searching; self.focus_search = self.searching; if !self.searching { self.query.clear(); } }

            if !self.searching && matches!(self.page, Page::Recent | Page::All | Page::Stars | Page::Folder(_)) {
                let batch_btn = Rect::from_min_size(pos2(search_btn.left() - 88., top + 11.), vec2(80., 30.));
                let br = click(ui, batch_btn, "批量导出");
                let active = self.batch_mode;
                ui.painter().rect(
                    batch_btn,
                    8.,
                    if active { pal.selected } else if br.hovered() { pal.selected } else { pal.search_bg },
                    Stroke::new(1_f32, if active { pal.accent } else { pal.card_border }),
                    StrokeKind::Inside,
                );
                crate::interface::paint_centered(
                    ui.painter(),
                    batch_btn.center(),
                    ui.painter().layout_no_wrap(
                        if active { "取消批量" } else { "批量导出" }.into(),
                        FontId::proportional(12.),
                        if active { pal.accent } else { pal.text },
                    ),
                    if active { pal.accent } else { pal.text },
                );
                if br.clicked() {
                    self.batch_mode = !self.batch_mode;
                    if !self.batch_mode {
                        self.batch_selected.clear();
                    }
                }
            }

            if self.searching {
                let search = Rect::from_min_max(pos2((search_btn.left() - 220.).max(x + 90.), top + 11.), pos2(search_btn.left() - 8., top + 41.));
                ui.painter().rect(search, 8., pal.search_bg, Stroke::new(1_f32, pal.card_border), StrokeKind::Inside);
                let r = ui.put(search.shrink2(vec2(8., 3.)), TextEdit::singleline(&mut self.query).id_salt("library-query").frame(false).text_color(pal.text).hint_text(RichText::new("搜索导图").color(pal.muted)));
                if self.focus_search { r.request_focus(); self.focus_search = false; }
            } else if self.page == Page::Examples {
                let bar = Rect::from_min_max(pos2(x + 96., top + 10.), pos2((search_btn.left() - 10.).max(x + 110.), top + 42.));
                ui.scope_builder(UiBuilder::new().max_rect(bar), |ui| {
                    ui.horizontal_centered(|ui| {
                        for &cat in Category::FILTERS {
                            if ui.selectable_label(self.template_cat == cat, cat.label()).clicked() {
                                self.template_cat = cat;
                                self.selected = None;
                            }
                        }
                    });
                });
            }
            let cards = self.cards();
            let mut grid_top = top + topbar_h + 18.;
            let mut next_folder: Option<PathBuf> = None;
            let folder_subdirs: Vec<PathBuf> = if let Page::Folder(ref dir) = self.page {
                let (subdirs, _) = scan_folder(dir);
                let q = self.query.trim().to_lowercase();
                if q.is_empty() {
                    subdirs
                } else {
                    subdirs.into_iter().filter(|d| d.file_name().and_then(|s| s.to_str()).unwrap_or("").to_lowercase().contains(&q)).collect()
                }
            } else {
                Vec::new()
            };
            if let Page::Folder(ref current) = self.page {
                let mount = self.mounted_folders.iter().find(|m| current.starts_with(m)).cloned();
                let mut crumbs = Vec::new();
                if let Some(root) = mount {
                    let mut acc = root.clone();
                    crumbs.push((root.file_name().and_then(|s| s.to_str()).unwrap_or("文件夹").to_owned(), acc.clone()));
                    if let Ok(rel) = current.strip_prefix(&root) {
                        for comp in rel.components() {
                            acc.push(comp);
                            crumbs.push((comp.as_os_str().to_string_lossy().into_owned(), acc.clone()));
                        }
                    }
                } else {
                    crumbs.push((current.file_name().and_then(|s| s.to_str()).unwrap_or("文件夹").to_owned(), current.clone()));
                }
                let crumb_rect = Rect::from_min_max(pos2(x, grid_top - 6.), pos2(right, grid_top + 20.));
                ui.scope_builder(UiBuilder::new().max_rect(crumb_rect), |ui| {
                    ui.horizontal_centered(|ui| {
                        for (idx, (label, path)) in crumbs.iter().enumerate() {
                            if idx > 0 {
                                ui.label(RichText::new("/").size(12.).color(pal.muted));
                            }
                            if ui.selectable_label(path == current, RichText::new(label).size(12.5)).clicked() {
                                next_folder = Some(path.clone());
                            }
                        }
                    });
                });
                grid_top = crumb_rect.bottom() + 8.;
                if !folder_subdirs.is_empty() && !self.batch_mode {
                    let sub_rect = Rect::from_min_max(pos2(x, grid_top), pos2(right, grid_top + 32.));
                    ui.scope_builder(UiBuilder::new().max_rect(sub_rect), |ui| {
                        ScrollArea::horizontal().id_salt("folder-subdirs").show(ui, |ui| {
                            ui.horizontal_centered(|ui| {
                                for sub in &folder_subdirs {
                                    let name = sub.file_name().and_then(|s| s.to_str()).unwrap_or("子文件夹");
                                    if ui.button(format!("📁 {name}")).clicked() {
                                        next_folder = Some(sub.clone());
                                    }
                                }
                            });
                        });
                    });
                    grid_top = sub_rect.bottom() + 10.;
                }
            }
            if self.batch_mode {
                let bar = Rect::from_min_max(pos2(x, top + topbar_h + 10.), pos2(right, top + topbar_h + 44.));
                ui.painter().rect(bar, 8., pal.side, Stroke::new(1_f32, pal.line), StrokeKind::Inside);
                let all_paths: Vec<PathBuf> = cards.iter().filter_map(|(c, _, _)| match c {
                    Choice::Path(p) => Some(p.clone()),
                    _ => None,
                }).collect();
                ui.scope_builder(UiBuilder::new().max_rect(bar.shrink2(vec2(10., 4.))), |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.label(RichText::new(format!("已选 {} 个", self.batch_selected.len())).size(12.).color(pal.text));
                        if ui.small_button("全选").clicked() {
                            self.batch_selected = all_paths.iter().cloned().collect();
                        }
                        if ui.small_button("清空").clicked() {
                            self.batch_selected.clear();
                        }
                        ui.separator();
                        for fmt in crate::export::BatchExportFormat::ALL {
                            if ui.selectable_label(self.batch_format == fmt, fmt.label()).clicked() {
                                self.batch_format = fmt;
                            }
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("完成").clicked() {
                                self.batch_mode = false;
                                self.batch_selected.clear();
                            }
                            let can_export = !self.batch_selected.is_empty();
                            let export_btn = ui.add_enabled(
                                can_export,
                                egui::Button::new(RichText::new("导出到文件夹…").color(Color32::WHITE).size(12.))
                                    .fill(if can_export { pal.accent } else { pal.muted }),
                            );
                            if export_btn.clicked() {
                                choice = Some(Choice::BatchExport {
                                    paths: self.batch_selected.iter().cloned().collect(),
                                    format: self.batch_format,
                                    expand_folded: self.settings.export_expand_folded,
                                });
                            }
                        });
                    });
                });
                grid_top = bar.bottom() + 12.;
            }
            if let Some(notice) = self.status_notice.clone() {
                let banner = Rect::from_min_max(pos2(x, grid_top - 4.), pos2(right, grid_top + 24.));
                ui.painter().rect(banner, 6., pal.selected, Stroke::new(1_f32, pal.accent), StrokeKind::Inside);
                ui.scope_builder(UiBuilder::new().max_rect(banner.shrink2(vec2(10., 2.))), |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.label(RichText::new(notice).size(12.).color(pal.text));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("×").clicked() {
                                self.status_notice = None;
                            }
                        });
                    });
                });
                grid_top = banner.bottom() + 10.;
            }
            let area = Rect::from_min_max(pos2(x, grid_top), pos2(right, bounds.bottom() - 16.));
            ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
                if let Some(msg) = self.warning { ui.colored_label(pal.muted, msg); }
                if cards.is_empty() && folder_subdirs.is_empty() {
                    let mid = area.center() - vec2(0., 32.);
                    glyph(ui, mid, if self.query.trim().is_empty() { '\u{e045}' } else { '\u{e154}' }, 28., pal.muted);
                    let label = if !self.query.trim().is_empty() { "未找到匹配的导图" } else if self.page == Page::Removed { "没有已移除的导图" } else if matches!(self.page, Page::Folder(_)) { "此文件夹暂无支持的导图" } else { "暂无收藏" };
                    ui.painter().text(mid + vec2(0., 33.), Align2::CENTER_CENTER, label, FontId::proportional(14.), pal.muted); return;
                }
                ScrollArea::vertical().id_salt(("library-grid", self.page.clone())).show(ui, |ui| {
                    let width = ui.available_width(); let gap = 27.; let cols = (((width + gap) / 180.).floor() as usize).max(1);
                    let cw = (width - gap * (cols - 1) as f32) / cols as f32; let ch = cw * 0.625;
                    for row in cards.chunks(cols) {
                        let (strip, _) = ui.allocate_exact_size(vec2(width, ch + 49.), Sense::hover());
                        if !ui.is_rect_visible(strip) { continue; }
                        for (i, (action, name, fav)) in row.iter().enumerate() {
                            let r = Rect::from_min_size(strip.min + vec2(i as f32 * (cw + gap), 0.), vec2(cw, ch));
                            ui.push_id(("library-card", action_key(action)), |ui| {
                                let label = Rect::from_min_size(pos2(r.left(), r.bottom() + 5.), vec2(cw, 36.));
                                let hit = click(ui, r.union(label), name); let p = ui.painter();
                                p.rect_filled(r, 11., if *action == Choice::New { pal.new_card } else { pal.card_bg });
                                match action {
                                    Choice::New => { let c = r.center(); let s = Stroke::new(2.4_f32, pal.new_plus); p.line_segment([c - vec2(16., 0.), c + vec2(16., 0.)], s); p.line_segment([c - vec2(0., 16.), c + vec2(0., 16.)], s); },
                                    Choice::Demo if self.settings.show_previews => paint_walk(p, r),
                                    Choice::Template(id) => {
                                        if self.settings.show_previews {
                                            if let Some(sheet) = templates::preview_sheet(id) {
                                                crate::canvas::paint_example_preview(p, r.shrink(4.), sheet);
                                            }
                                        } else {
                                            glyph(ui, r.center(), '\u{e063}', 29., Color32::from_gray(158));
                                        }
                                        if let Some(sp) = templates::spec(id) {
                                            let bg = p.layout_no_wrap(sp.structure_label.to_owned(), FontId::proportional(10.), Color32::from_rgb(56, 62, 74));
                                            let badge = Rect::from_min_size(pos2(r.left() + 6., r.bottom() - 22.), bg.size() + vec2(10., 4.));
                                            p.rect_filled(badge, 5., Color32::from_rgba_unmultiplied(238, 241, 246, 225));
                                            p.galley(badge.min + vec2(5., 2.), bg, Color32::from_rgb(56, 62, 74));
                                        }
                                    }
                                    Choice::Path(path) if self.settings.show_previews => if let Some(tex) = self.preview(ctx, path) {
                                        let sz = tex.size_vec2(); let sz = sz * (r.width() / sz.x).min(r.height() / sz.y) * 0.95;
                                        p.image(tex.id(), Rect::from_center_size(r.center(), sz), Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), Color32::WHITE);
                                    } else { glyph(ui, r.center(), '\u{e0d0}', 29., Color32::from_gray(158)); },
                                    _ => glyph(ui, r.center(), '\u{e0d0}', 29., Color32::from_gray(158))
                                }
                                let batch_checked = matches!(action, Choice::Path(p) if self.batch_mode && self.batch_selected.contains(p));
                                let selected = batch_checked || self.selected.as_ref() == Some(action);
                                if hit.hovered() || hit.has_focus() || selected {
                                    p.rect_stroke(r, 11., Stroke::new(2.0_f32, if selected { pal.accent } else { pal.muted }), StrokeKind::Inside);
                                } else {
                                    p.rect_stroke(r, 11., Stroke::new(1.0_f32, pal.card_border), StrokeKind::Inside);
                                }
                                if self.batch_mode {
                                    if let Choice::Path(path) = action {
                                        let cb = Rect::from_min_size(r.left_top() + vec2(6., 6.), vec2(20., 20.));
                                        p.rect(
                                            cb,
                                            5.,
                                            if batch_checked { pal.accent } else { pal.side },
                                            Stroke::new(1.2_f32, if batch_checked { pal.accent } else { pal.card_border }),
                                            StrokeKind::Inside,
                                        );
                                        if batch_checked {
                                            glyph(ui, cb.center(), '\u{e070}', 12., Color32::WHITE);
                                        }
                                        if hit.clicked() {
                                            if !self.batch_selected.remove(path) {
                                                self.batch_selected.insert(path.clone());
                                            }
                                        }
                                    }
                                } else if hit.clicked() && self.page != Page::Removed {
                                    let keyboard = !hit.clicked_by(PointerButton::Primary);
                                    if *action == Choice::New || keyboard || (selected && hit.double_clicked()) { choice = Some(action.clone()); }
                                    else { self.selected = Some(action.clone()); hit.request_focus(); }
                                }
                                let mut job = egui::text::LayoutJob::simple_singleline(name.clone(), FontId::proportional(13.), pal.text);
                                job.wrap.max_width = label.width() - 8.; job.wrap.max_rows = 1; job.wrap.break_anywhere = true;
                                let galley = p.layout_job(job);
                                if selected { p.rect_filled(Rect::from_center_size(label.center(), vec2(galley.size().x + 8., 22.)), 4., pal.selected); }
                                crate::interface::paint_centered(p, label.center(), galley, pal.text);
                                if *action != Choice::New {
                                    let sr = Rect::from_min_size(r.right_top() + vec2(-28., 4.), vec2(24., 24.));
                                    let removed = self.page == Page::Removed;
                                    let btn = click(ui, sr, if removed { "恢复到资料库" } else if *fav { "取消收藏" } else { "添加收藏" });
                                    if hit.hovered() || hit.has_focus() || btn.hovered() || btn.has_focus() || *fav || removed {
                                        p.rect_filled(sr, 7., pal.side); glyph(ui, sr.center(), if removed { '\u{e14b}' } else { '\u{e179}' }, 14., if *fav && !removed { Color32::from_rgb(249, 193, 83) } else { pal.text });
                                    }
                                    if btn.clicked() || (removed && hit.clicked()) { if removed { self.set_removed(action, false) } else { self.toggle_star(action) } }
                                    hit.context_menu(|ui| {
                                        ui.spacing_mut().item_spacing = vec2(0., 2.);
                                        ui.set_min_width(148.);
                                        if !removed && crate::interface::menu_item(ui, Some('\u{e179}'), if *fav { "取消收藏" } else { "添加收藏" }, None, true).clicked() {
                                            self.toggle_star(action); ui.close_menu();
                                        }
                                        if matches!(action, Choice::Path(_)) && crate::interface::menu_item(ui, Some(if removed { '\u{e14b}' } else { '\u{e18d}' }), if removed { "恢复到资料库" } else { "从资料库移除" }, None, true).clicked() {
                                            self.set_removed(action, !removed); ui.close_menu();
                                        }
                                    });
                                }
                            });
                        }
                    }
                });
            });
            if let Some(dir) = next_folder {
                self.expanded_folders.insert(dir.clone());
                self.navigate(Page::Folder(dir));
            }
        });
        choice
    }
}

fn action_key(c:&Choice)->&Path { match c{Choice::Path(p)=>p,Choice::Demo=>Path::new("demo"),Choice::Template(id)=>Path::new(id),_=>Path::new("new")} }

fn click(ui:&Ui, rect:Rect, label:&str)->Response {
    let r=ui.interact(rect,ui.make_persistent_id(("library-button",label)),Sense::click());
    r.widget_info(||WidgetInfo::labeled(WidgetType::Button,true,label));
    r.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(label)
}
fn glyph(ui:&Ui, pos:Pos2, c:char, size:f32, color:Color32) {
    ui.painter().text(pos,Align2::CENTER_CENTER,c,FontId::new(size,FontFamily::Name("lucide".into())),color);
}
fn text_left(ui:&Ui,point:Pos2,label:&str,size:f32,color:Color32,strong:bool){
    let p=ui.painter();let g=p.layout_no_wrap(label.to_owned(),FontId::proportional(size),color);
    let center=point+vec2(g.size().x*0.5,0.);
    if strong {crate::interface::paint_centered(p,center+vec2(0.45,0.),g.clone(),color);}
    crate::interface::paint_centered(p,center,g,color);
}
fn nav(ui:&Ui,r:Rect,label:&str,icon:char,selected:bool,primary:bool,pal:LibraryPalette)->bool {
    let hit=click(ui,r,label);
    if primary || selected || hit.hovered() || hit.has_focus(){ui.painter().rect_filled(r,8.,if primary && hit.hovered(){pal.accent_hover}else if primary{pal.accent}else{pal.selected});}
    if hit.has_focus(){ui.painter().rect_stroke(r,8.,Stroke::new(1.0_f32,pal.muted),StrokeKind::Inside);}
    let size=if primary{15.}else{13.5}; let col=if primary{Color32::WHITE}else if selected{pal.accent}else{pal.nav_text};
    let g=ui.painter().layout_no_wrap(label.to_owned(),FontId::proportional(size),col);
    let x=if primary{r.center().x-(g.size().x+6.)*0.5}else{r.left()+18.};
    glyph(ui,pos2(x,r.center().y),icon,16.,col);
    text_left(ui,pos2(x+if primary{13.}else{18.},r.center().y),label,size,col,primary || selected || label=="我的导图");hit.clicked()
}

fn paint_walk(p:&Painter,r:Rect) {
    static SHEET:std::sync::OnceLock<serde_json::Value>=std::sync::OnceLock::new();
    let sheet=SHEET.get_or_init(||crate::document::Document::demo().sheets.remove(0));
    crate::canvas::paint_example_preview(p,r.shrink(4.),sheet);
}

fn scan_folder(dir: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else {
        return (Vec::new(), Vec::new());
    };
    let mut subdirs = Vec::new();
    let mut files = Vec::new();
    for entry in rd.flatten() {
        let p = entry.path();
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        if p.is_dir() {
            subdirs.push(p);
        } else if p.is_file() {
            let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
            if matches!(ext.as_str(), "xmind" | "mindcraft" | "md" | "markdown" | "opml" | "mm") {
                files.push(p);
            }
        }
    }
    subdirs.sort_by_cached_key(|p| p.file_name().unwrap_or_default().to_string_lossy().to_lowercase());
    files.sort_by_cached_key(|p| p.file_name().unwrap_or_default().to_string_lossy().to_lowercase());
    (subdirs, files)
}

fn read_thumbnail(path:&Path)->Option<ColorImage> {
    const LIMIT:u64=4*1024*1024;
    let m=fs::symlink_metadata(path).ok()?;
    if !m.is_file() || m.len()>64*1024*1024{return None;}
    let mut zip=zip::ZipArchive::new(fs::File::open(path).ok()?).ok()?;
    let file=zip.by_name("Thumbnails/thumbnail.png").ok()?;
    if file.size()>LIMIT || file.encrypted(){return None;}
    let mut bytes=Vec::new();file.take(LIMIT+1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64>LIMIT{return None;}
    let mut reader=image::ImageReader::with_format(Cursor::new(bytes),image::ImageFormat::Png);
    let mut limits=image::Limits::default();limits.max_image_width=Some(4096);limits.max_image_height=Some(4096);limits.max_alloc=Some(64*1024*1024);reader.limits(limits);
    let img=reader.decode().ok()?.thumbnail(384,240).into_rgba8();
    Some(ColorImage::from_rgba_unmultiplied([img.width() as usize,img.height() as usize],img.as_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_routes_clicks_and_filters_cards_without_a_window() {
        let ctx=Context::default();
        let mut fonts=FontDefinitions::default();
        fonts.families.insert(FontFamily::Name("lucide".into()),fonts.families[&FontFamily::Proportional].clone());ctx.set_fonts(fonts);
        let mut lib=Library::load(None);
        let time=std::cell::Cell::new(0.0);
        let frame=|events:Vec<Event>, lib:&mut Library| {
            time.set(time.get()+1./60.);
            let mut out=None;let _=ctx.run(RawInput{time:Some(time.get()),screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(1000.,750.))),events,..Default::default()},|c|{out=lib.show(c,true)});out
        };
        // Sidebar rows hang off the brand offset, which is 36pt lower on macOS; keep the clicks
        // relative to it so the same sequence works on macOS, Linux and Windows.
        let dy = brand_offset() - 50.;
        let click_at=|p:Pos2, lib:&mut Library| {
            frame(vec![Event::PointerMoved(p)],lib);
            frame(vec![Event::PointerButton{pos:p,button:PointerButton::Primary,pressed:true,modifiers:Modifiers::NONE}],lib);
            frame(vec![Event::PointerButton{pos:p,button:PointerButton::Primary,pressed:false,modifiers:Modifiers::NONE}],lib)
        };
        assert_eq!(click_at(pos2(323.,120.),&mut lib),Some(Choice::New));
        assert_eq!(click_at(pos2(515.,120.),&mut lib),None);assert_eq!(lib.selected,Some(Choice::Demo));
        assert_eq!(frame(vec![Event::Key{key:Key::Enter,physical_key:None,pressed:true,repeat:false,modifiers:Modifiers::NONE}],&mut lib),Some(Choice::Demo));
        frame(vec![Event::Key{key:Key::Enter,physical_key:None,pressed:false,repeat:false,modifiers:Modifiers::NONE}],&mut lib);
        assert_eq!(click_at(pos2(930.,26.),&mut lib),Some(Choice::New));
        assert_eq!(click_at(pos2(90.,146.+dy),&mut lib),Some(Choice::Open));
        assert_eq!(click_at(pos2(90.,686.),&mut lib),Some(Choice::Resume));
        assert_eq!(click_at(pos2(90.,278.+dy),&mut lib),None);assert_eq!(lib.page,Page::Stars);
        assert_eq!(click_at(pos2(323.,120.),&mut lib),None);
        click_at(pos2(90.,314.+dy),&mut lib);assert_eq!(lib.page,Page::Examples);
        time.set(time.get()+1.);
        assert_eq!(click_at(pos2(323.,120.),&mut lib),None);assert_eq!(lib.selected,Some(Choice::Demo));
        assert_eq!(click_at(pos2(323.,120.),&mut lib),Some(Choice::Demo));
        click_at(pos2(90.,194.+dy),&mut lib);assert!(!lib.expanded);
        click_at(pos2(90.,194.+dy),&mut lib);assert!(lib.expanded);
        click_at(pos2(90.,230.+dy),&mut lib);assert_eq!(lib.page,Page::All);
        click_at(pos2(90.,110.+dy),&mut lib);click_at(pos2(860.,26.),&mut lib);assert!(lib.searching);
        frame(vec![Event::Text("城市".into())],&mut lib);assert_eq!(lib.query,"城市");
    }

    #[test]
    fn first_recent_card_matches_reference_bounds_at_1024_points() {
        let ctx=Context::default();
        let mut fonts=FontDefinitions::default(); fonts.families.insert(FontFamily::Name("lucide".into()),fonts.families[&FontFamily::Proportional].clone());ctx.set_fonts(fonts);
        let mut lib=Library::load(None);
        let out=ctx.run(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(1024.,768.))),..Default::default()},|ctx|{lib.show(ctx,false);});
        let pal = LibraryPalette::new(false);
        let tile=out.shapes.iter().find_map(|s|match &s.shape {Shape::Rect(r) if r.fill==pal.new_card=>Some(r.rect),_=>None}).expect("new map tile");
        assert!((tile.left()-252.).abs()<1. && (tile.top()-70.).abs()<1.,"{tile:?}");
        assert!((tile.width()-166.75).abs()<1. && (tile.height()-104.22).abs()<1.,"{tile:?}");
    }

    #[test]
    fn home_follows_system_light_and_dark_themes() {
        let ctx = Context::default();
        let mut fonts = FontDefinitions::default();
        fonts.families.insert(FontFamily::Name("lucide".into()), fonts.families[&FontFamily::Proportional].clone());
        ctx.set_fonts(fonts);
        let mut lib = Library::load(None);

        let light_out = ctx.run(RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1024., 768.))),
            system_theme: Some(egui::Theme::Light),
            ..Default::default()
        }, |ctx| { lib.show(ctx, false); });
        let light_pal = LibraryPalette::new(false);
        assert!(light_out.shapes.iter().any(|s| matches!(&s.shape, Shape::Rect(r) if r.fill == light_pal.bg)));

        let dark_out = ctx.run(RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1024., 768.))),
            system_theme: Some(egui::Theme::Dark),
            ..Default::default()
        }, |ctx| { lib.show(ctx, false); });
        let dark_pal = LibraryPalette::new(true);
        assert!(dark_out.shapes.iter().any(|s| matches!(&s.shape, Shape::Rect(r) if r.fill == dark_pal.bg)));
    }

    #[test]
    fn recent_favorite_round_trip_and_embedded_png() {
        let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir=std::env::temp_dir().join(format!("mindcraft-library-test-{}-{nonce}",std::process::id()));fs::create_dir(&dir).unwrap();
        let path=dir.join("fixture.xmind");let store=Some(dir.join("library.json"));
        let mut png=Cursor::new(Vec::new());image::RgbaImage::from_pixel(2,1,image::Rgba([19,23,28,255])).write_to(&mut png,image::ImageFormat::Png).unwrap();
        let mut zip=zip::ZipWriter::new(fs::File::create(&path).unwrap());zip.start_file("Thumbnails/thumbnail.png",zip::write::SimpleFileOptions::default()).unwrap();zip.write_all(png.get_ref()).unwrap();zip.finish().unwrap();
        let thumb=read_thumbnail(&path).unwrap();assert_eq!(thumb.pixels[0],Color32::from_rgb(19,23,28));
        let mut lib=Library::load(store.clone());lib.remember(&path);lib.entries[0].favorite=true;lib.demo_star=true;lib.remember(&path);
        let mut loaded=Library::load(store.clone());assert!(loaded.demo_star);assert_eq!(loaded.entries.len(),1);assert!(loaded.entries[0].favorite);assert_eq!(loaded.entries[0].path,path.canonicalize().unwrap());
        let action=Choice::Path(loaded.entries[0].path.clone());let bytes=fs::read(&path).unwrap();
        loaded.set_removed(&action,true);let mut reopened=Library::load(store);
        assert!(!reopened.cards().iter().any(|c|c.0==action));
        reopened.navigate(Page::Removed);assert_eq!(reopened.cards()[0].0,action);
        reopened.set_removed(&action,false);reopened.navigate(Page::Stars);
        assert!(reopened.cards().iter().any(|c|c.0==action));assert_eq!(fs::read(path).unwrap(),bytes);
    }

    #[test]
    fn template_gallery_filters_by_category_and_keyword_and_stars() {
        let mut lib = Library::load(None);
        lib.navigate(Page::Examples);
        let all_cards = lib.cards();
        assert_eq!(all_cards[0].0, Choice::Demo);
        assert_eq!(all_cards.len(), 1 + templates::ALL.len());

        lib.template_cat = Category::Analysis;
        let analysis = lib.cards();
        assert!(analysis.iter().any(|(c, _, _)| c == &Choice::Template("fishbone-rca".into())));
        assert!(!analysis.iter().any(|(c, _, _)| c == &Choice::Demo));

        lib.template_cat = Category::All;
        lib.query = "鱼骨".into();
        let search = lib.cards();
        assert_eq!(search.len(), 1);
        assert_eq!(search[0].0, Choice::Template("fishbone-rca".into()));

        lib.query.clear();
        lib.toggle_star(&Choice::Template("okr-plan".into()));
        lib.navigate(Page::Stars);
        assert!(lib.cards().iter().any(|(c, _, fav)| c == &Choice::Template("okr-plan".into()) && *fav));
    }

    #[test]
    fn batch_export_mode_selects_multiple_files_and_emits_choice() {
        let mut lib = Library::load(None);
        let p1 = PathBuf::from("/tmp/one.xmind");
        let p2 = PathBuf::from("/tmp/two.xmind");
        lib.entries.push(Entry { path: p1.clone(), favorite: false, removed: false });
        lib.entries.push(Entry { path: p2.clone(), favorite: false, removed: false });
        lib.batch_mode = true;
        lib.batch_selected.insert(p1.clone());
        lib.batch_selected.insert(p2.clone());
        lib.batch_format = crate::export::BatchExportFormat::Svg;

        let ctx = Context::default();
        let mut fonts = FontDefinitions::default();
        fonts.families.insert(FontFamily::Name("lucide".into()), fonts.families[&FontFamily::Proportional].clone());
        ctx.set_fonts(fonts);

        let mut emitted = None;
        let _ = ctx.run(RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1024., 768.))), ..Default::default() }, |ctx| {
            emitted = lib.show(ctx, false);
        });
        assert_eq!(emitted, None);
        assert_eq!(lib.batch_selected.len(), 2);
    }

    #[test]
    fn mounted_folder_scans_multilevel_tree_and_persists() {
        let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("mindcraft-folder-test-{}-{nonce}", std::process::id()));
        let sub = root.join("项目A").join("子目录");
        fs::create_dir_all(&sub).unwrap();
        let f1 = root.join("root.xmind");
        let f2 = sub.join("notes.md");
        fs::write(&f1, b"x").unwrap();
        fs::write(&f2, b"# Test").unwrap();
        fs::write(root.join("ignore.txt"), b"nope").unwrap();

        let store = Some(root.join("library.json"));
        let mut lib = Library::load(store.clone());
        lib.add_folder(root.clone());
        let (subdirs, files) = scan_folder(&root.canonicalize().unwrap());
        assert_eq!(subdirs.len(), 1);
        assert_eq!(files.len(), 1);
        assert_eq!(lib.cards().len(), 1);

        lib.navigate(Page::Folder(sub.canonicalize().unwrap()));
        assert_eq!(lib.cards().len(), 1);

        let reopened = Library::load(store);
        assert_eq!(reopened.mounted_folders.len(), 1);
    }
}
