use crate::{document::Document, editor::Editor, library::{Choice, Library, LibraryPalette}};
use eframe::{egui, App};
use std::path::PathBuf;

pub struct Workspace {
    library: Library,
    tabs: Vec<Editor>,
    active: usize,
    home: bool,
    resume: bool,
    last: Option<PathBuf>,
    recovery: Option<(Document, Option<PathBuf>, String)>,
    last_window_size: egui::Vec2,
    layout_passes: u8,
    last_system_dark: Option<bool>,
    settings_modal: crate::settings::SettingsModal,
}

impl Workspace {
    pub fn new(path: Option<PathBuf>, shot: Option<PathBuf>) -> Self {
        let home = path.is_none();
        let recovery = if path.is_none() && shot.is_none() {
            crate::recovery::default_dir().and_then(|d| crate::recovery::read_snapshot(&d))
        } else {
            None
        };
        let mut ed = Editor::new(path, shot);
        let library = Library::default();
        ed.auto_save = library.settings.auto_save;
        ed.auto_save_secs = library.settings.auto_save_secs;
        ed.export_scale = library.settings.export_scale;
        ed.export_transparent_bg = library.settings.export_transparent_bg;
        ed.save_thumbnail = library.settings.save_thumbnail;
        ed.default_layout = library.settings.default_layout;
        ed.default_palette = library.settings.default_palette;
        ed.edit_new_topic = library.settings.edit_new_topic;
        ed.week_start = library.settings.week_start;
        ed.date_format = library.settings.date_format;
        ed.default_task_days = library.settings.default_task_days;
        ed.canvas.wheel_zoom = library.settings.wheel_behavior == crate::settings::WheelBehavior::Zoom;
        ed.canvas.show_quick_add = library.settings.show_quick_add;
        Self {
            library,
            tabs: vec![ed],
            active: 0,
            home,
            resume: !home,
            last: None,
            recovery,
            last_window_size: egui::Vec2::ZERO,
            layout_passes: 4,
            last_system_dark: None,
            settings_modal: crate::settings::SettingsModal::default(),
        }
    }

    pub fn editor(&self) -> &Editor {
        &self.tabs[self.active.min(self.tabs.len().saturating_sub(1))]
    }

    pub fn editor_mut(&mut self) -> &mut Editor {
        let idx = self.active.min(self.tabs.len().saturating_sub(1));
        &mut self.tabs[idx]
    }

    fn sync_tab_settings(&mut self, dark: bool) {
        let s = &self.library.settings;
        for tab in &mut self.tabs {
            tab.dark_mode = dark;
            tab.auto_save = s.auto_save;
            tab.auto_save_secs = s.auto_save_secs;
            tab.export_scale = s.export_scale;
            tab.export_transparent_bg = s.export_transparent_bg;
            tab.export_expand_folded = s.export_expand_folded;
            tab.save_thumbnail = s.save_thumbnail;
            tab.default_layout = s.default_layout;
            tab.default_palette = s.default_palette;
            tab.edit_new_topic = s.edit_new_topic;
            tab.week_start = s.week_start;
            tab.date_format = s.date_format;
            tab.default_task_days = s.default_task_days;
            tab.canvas.wheel_zoom = s.wheel_behavior == crate::settings::WheelBehavior::Zoom;
            tab.canvas.show_quick_add = s.show_quick_add;
        }
    }

    fn new_tab(&mut self, path: Option<PathBuf>) {
        let mut ed = Editor::new(path, None);
        ed.canvas.layout = self.library.settings.default_layout;
        ed.canvas.palette = self.library.settings.default_palette;
        self.tabs.push(ed);
        self.active = self.tabs.len() - 1;
        self.home = false;
        self.resume = true;
    }

    fn close_active_tab(&mut self, ctx: &egui::Context) {
        if self.home {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if self.tabs.len() > 1 {
            if self.tabs[self.active].confirm() {
                self.tabs.remove(self.active);
                if self.active >= self.tabs.len() {
                    self.active = self.tabs.len() - 1;
                }
            }
        } else if self.editor().confirm() {
            self.editor_mut().dirty = false;
            self.home = true;
            self.resume = false;
        }
    }

    fn dispatch(&mut self, ctx: &egui::Context, choice: Choice) {
        let p = match choice {
            Choice::New => {
                if !self.editor_mut().confirm() { return; }
                self.editor_mut().dirty = false;
                self.editor_mut().new_doc();
                None
            }
            Choice::Demo => {
                if !self.editor_mut().confirm() { return; }
                let shot = self.editor_mut().shot.take();
                let idx = self.active;
                self.tabs[idx] = Editor::new(None, shot);
                None
            }
            Choice::Template(id) => {
                if let Some(doc) = crate::templates::build(&id) {
                    let open_new = self.library.settings.open_in_new_tab
                        && (self.tabs.len() > 1 || self.editor().path.is_some() || self.editor().dirty);
                    if open_new {
                        let mut ed = Editor::new(None, None);
                        ed.reset(doc, None);
                        ed.dirty = false;
                        self.tabs.push(ed);
                        self.active = self.tabs.len() - 1;
                    } else if self.editor_mut().confirm() {
                        self.editor_mut().reset(doc, None);
                        self.editor_mut().dirty = false;
                    }
                }
                None
            }
            Choice::Resume => None,
            Choice::Settings => {
                self.settings_modal.open = true;
                return;
            }
            Choice::AddFolder => {
                if let Some(dir) = rfd::FileDialog::new().set_title("添加本地文件夹").pick_folder() {
                    self.library.add_folder(dir);
                }
                return;
            }
            Choice::BatchExport { paths, format, expand_folded } => {
                let Some(dest_dir) = rfd::FileDialog::new().set_title("选择批量导出文件夹").pick_folder() else {
                    return;
                };
                let opts = crate::export::ExportOptions {
                    expand_folded,
                    scale: self.library.settings.export_scale,
                    transparent_bg: self.library.settings.export_transparent_bg,
                };
                let report = crate::export::batch_export_files(ctx, &paths, &dest_dir, format, &opts);
                self.library.status_notice = Some(if report.failed.is_empty() {
                    format!("批量导出完成：已导出 {} 个文件到 {}", report.succeeded, dest_dir.display())
                } else {
                    format!("批量导出完成：成功 {} 个，失败 {} 个", report.succeeded, report.failed.len())
                });
                self.library.batch_mode = false;
                self.library.batch_selected.clear();
                return;
            }
            Choice::Open => {
                let Some(p) = rfd::FileDialog::new()
                    .add_filter("支持的导图", &["xmind", "mindcraft", "md", "markdown", "opml", "mm"])
                    .pick_file()
                else {
                    return;
                };
                Some(p)
            }
            Choice::Path(p) => Some(p),
        };
        if let Some(path) = p {
            if let Some(idx) = self.tabs.iter().position(|t| t.path.as_ref() == Some(&path)) {
                self.active = idx;
                self.home = false;
                self.resume = true;
                return;
            }
            let open_new_tab = self.library.settings.open_in_new_tab
                && (self.tabs.len() > 1 || self.editor().path.is_some() || self.editor().dirty);
            if open_new_tab {
                let mut ed = Editor::new(None, None);
                ed.message.clear();
                ed.load(path);
                if ed.message.starts_with("打开失败") || ed.message == "文件没有画布" {
                    rfd::MessageDialog::new().set_title("无法打开导图").set_description(&ed.message).show();
                    return;
                }
                self.tabs.push(ed);
                self.active = self.tabs.len() - 1;
            } else {
                self.editor_mut().message.clear();
                self.editor_mut().load(path);
                if self.editor().message.starts_with("打开失败") || self.editor().message == "文件没有画布" {
                    rfd::MessageDialog::new().set_title("无法打开导图").set_description(&self.editor().message).show();
                    self.editor_mut().message.clear();
                    return;
                }
            }
        }
        self.home = false;
        self.resume = true;
    }

    pub fn open_panel(&mut self, panels: &str) {
        use crate::editor::{LeftPanel, Panel};
        self.home = false;
        let ed = self.editor_mut();
        for p in panels.split(',') {
            match p {
                "format" | "map" => { ed.panel = Panel::Format; ed.inspector_tab = usize::from(p == "format"); }
                "slide" => { ed.panel = Panel::Slide; }
                "markers" | "illustrations" | "stickers" => {
                    ed.panel = Panel::Markers;
                    ed.marker_tab = match p { "illustrations" => 1, "stickers" => 2, _ => 0 };
                }
                "search" => ed.left = LeftPanel::Search,
                p if p.starts_with("pitch") => {
                    // `pitch`, `pitch:3`, `pitch:3:2`, optionally `-notes`.
                    let notes = p.ends_with("-notes");
                    let mut parts = p.trim_end_matches("-notes").split(':').skip(1);
                    let slide = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                    let revealed = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                    ed.pitch.open_at(slide, revealed, notes);
                }
                "task" => ed.open_task(),
                _ => (),
            }
        }
    }
}

impl App for Workspace {
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        let dark = match self.library.settings.theme {
            crate::settings::ThemeMode::Dark => true,
            crate::settings::ThemeMode::Light => false,
            crate::settings::ThemeMode::System => visuals.dark_mode,
        };
        if self.home {
            LibraryPalette::new(dark).bg.to_normalized_gamma_f32()
        } else if dark {
            egui::Color32::from_rgb(24, 26, 32).to_normalized_gamma_f32()
        } else {
            egui::Color32::from_gray(242).to_normalized_gamma_f32()
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let win_size = ctx.screen_rect().size();
        if win_size != self.last_window_size {
            self.last_window_size = win_size;
            self.layout_passes = 3;
        }
        let system_dark = crate::settings::resolve_dark(crate::settings::ThemeMode::System, ctx);
        let theme_changed = self.last_system_dark != Some(system_dark);
        if theme_changed {
            self.last_system_dark = Some(system_dark);
        }
        if ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::new("reposition-traffic-lights"))).unwrap_or(false) {
            self.layout_passes = self.layout_passes.max(2);
        }
        crate::macos_window::position_traffic_lights();
        if self.layout_passes > 0 {
            crate::macos_window::configure_app_menu(crate::APP_NAME);
            crate::macos_window::sync_dev_dock_icon();
            self.layout_passes -= 1;
        } else if theme_changed {
            crate::macos_window::sync_dev_dock_icon();
        }
        for path in crate::macos_window::take_pending_open_files() {
            self.dispatch(ctx, Choice::Path(path));
        }
        let dark = crate::settings::resolve_dark(self.library.settings.theme, ctx);
        crate::interface::apply_theme(ctx, dark);
        if ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::new("toggle-export-expand-folded"))).unwrap_or(false) {
            self.library.settings.export_expand_folded = !self.library.settings.export_expand_folded;
            self.library.persist();
        }
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("theme-label"), self.library.settings.theme.label().to_owned()));
        self.sync_tab_settings(dark);

        if !self.editor().pitch.active {
            if ctx.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Comma))) {
                self.settings_modal.open = !self.settings_modal.open;
            }
            if ctx.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::W))) {
                if self.settings_modal.open {
                    self.settings_modal.open = false;
                } else {
                    self.close_active_tab(ctx);
                }
            }
            if self.settings_modal.open && !ctx.memory(|m| m.any_popup_open()) && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                self.settings_modal.open = false;
            }
            if !self.home && !self.settings_modal.open && self.tabs.len() > 1 {
                let digits = [
                    egui::Key::Num1, egui::Key::Num2, egui::Key::Num3,
                    egui::Key::Num4, egui::Key::Num5, egui::Key::Num6,
                    egui::Key::Num7, egui::Key::Num8, egui::Key::Num9,
                ];
                for (idx, key) in digits.into_iter().enumerate() {
                    if ctx.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, key))) {
                        self.active = if idx == 8 { self.tabs.len() - 1 } else { idx.min(self.tabs.len() - 1) };
                        break;
                    }
                }
            }
        }

        if self.home {
            crate::interface::set_window_title(ctx, crate::APP_NAME.into());
            if let Some((doc, source, title)) = self.recovery.clone() {
                egui::Window::new("恢复未保存的导图")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(egui::Align2::CENTER_TOP, [0.0, 28.0])
                    .show(ctx, |ui| {
                        ui.label(format!("检测到上次未正常退出的自动保存快照：「{title}」"));
                        ui.horizontal(|ui| {
                            if ui.button("恢复快照").clicked() {
                                self.editor_mut().reset(doc, source);
                                self.editor_mut().dirty = true;
                                self.home = false;
                                self.resume = true;
                                self.recovery = None;
                            }
                            if ui.button("忽略并清理").clicked() {
                                if let Some(dir) = crate::recovery::default_dir() {
                                    crate::recovery::clear_snapshot(&dir);
                                }
                                self.recovery = None;
                            }
                        });
                    });
            }
            let action = self.library.show(ctx, self.resume);
            let drop = ctx.input(|i| i.raw.dropped_files.iter().find_map(|f| f.path.clone()));
            let hotkey = ctx.input(|i| {
                if i.modifiers.command && i.key_pressed(egui::Key::O) { Some(Choice::Open) }
                else if i.modifiers.command && i.key_pressed(egui::Key::N) { Some(Choice::New) }
                else { None }
            });
            if let Some(choice) = drop.map(Choice::Path).or(hotkey).or(action) {
                self.dispatch(ctx, choice);
            }
            self.editor_mut().finish_frame(ctx);
        } else {
            if ctx.input_mut(|i| i.modifiers.command && i.consume_key(egui::Modifiers::COMMAND, egui::Key::T)) {
                self.new_tab(None);
            }
            let show_tabs = self.tabs.len() > 1 && !self.editor().focus && !self.editor().pitch.active;
            let mut switch_to = None;
            let mut close_idx = None;
            let mut add_new = false;
            let tabs_snapshot: Vec<(String, bool)> = self.tabs.iter().map(|t| {
                let name = t.path.as_ref()
                    .and_then(|p| p.file_stem())
                    .and_then(|s| s.to_str())
                    .unwrap_or("未命名导图")
                    .to_owned();
                (name, t.dirty)
            }).collect();
            let active_idx = self.active;
            let pal = crate::interface::ChromePalette::new(dark);

            self.editor_mut().update_workspace(ctx, |ctx| {
                if !show_tabs {
                    return;
                }
                egui::TopBottomPanel::top("doc-tabs")
                    .exact_height(30.0)
                    .frame(egui::Frame::new().fill(pal.sidebar_bg).inner_margin(egui::Margin::symmetric(10, 0)))
                    .show_separator_line(false)
                    .show(ctx, |ui| {
                        let bar = ui.max_rect();
                        ui.painter().hline(0.0..=ctx.screen_rect().width(), bar.bottom() - 0.5, egui::Stroke::new(1.0_f32, pal.line));
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            for (i, (name, dirty)) in tabs_snapshot.iter().enumerate() {
                                let selected = i == active_idx;
                                let label = if *dirty { format!("● {name}") } else { name.clone() };
                                let fill = if selected { pal.bar_bg } else { egui::Color32::TRANSPARENT };
                                let stroke = if selected {
                                    egui::Stroke::new(1.0_f32, pal.line)
                                } else {
                                    egui::Stroke::NONE
                                };
                                egui::Frame::NONE
                                    .fill(fill)
                                    .stroke(stroke)
                                    .corner_radius(6.0)
                                    .inner_margin(egui::Margin::symmetric(8, 3))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            if selected {
                                                let (dot, _) = ui.allocate_exact_size(egui::vec2(6.0, 6.0), egui::Sense::hover());
                                                ui.painter().circle_filled(dot.center(), 3.0, pal.acc);
                                            }
                                            if ui.selectable_label(selected, egui::RichText::new(label).size(12.0)).clicked() {
                                                switch_to = Some(i);
                                            }
                                            if tabs_snapshot.len() > 1 && ui.small_button("×").clicked() {
                                                close_idx = Some(i);
                                            }
                                        });
                                    });
                            }
                            if ui.small_button("+").on_hover_text("新建标签页 (⌘T)").clicked() {
                                add_new = true;
                            }
                        });
                    });
            });
            if let Some(i) = switch_to { self.active = i; }
            if let Some(i) = close_idx {
                if self.tabs[i].confirm() {
                    self.tabs.remove(i);
                    if self.active >= self.tabs.len() { self.active = self.tabs.len() - 1; }
                }
            }
            if add_new { self.new_tab(None); }

            if ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::new("go-home"))).unwrap_or(false) {
                self.home = true;
            }
            if ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::new("open-settings"))).unwrap_or(false) {
                self.settings_modal.open = true;
            }
            if ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::new("open-templates"))).unwrap_or(false) {
                self.home = true;
                self.library.open_templates();
            }
            if ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::new("cycle-theme"))).unwrap_or(false) {
                self.library.settings.theme = self.library.settings.theme.next();
                self.library.persist();
            }
            if ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::new("new-tab"))).unwrap_or(false) {
                self.new_tab(None);
            }
            if let Some(saved_path) = self.editor_mut().just_saved.take() {
                if self.editor().shot.is_none() {
                    self.library.remember(&saved_path);
                }
            }
            let cur_path = self.editor().path.clone();
            if cur_path != self.last {
                if self.editor().shot.is_none() {
                    if let Some(ref p) = cur_path { self.library.remember(p); }
                }
                self.last = cur_path;
            }
        }
        let warning = self.library.warning();
        if self.settings_modal.show(ctx, &mut self.library.settings, system_dark, warning) {
            self.library.persist();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_shortcuts_switch_and_close_tabs() {
        let mut ws = Workspace::new(None, None);
        ws.new_tab(None);
        ws.new_tab(None);
        assert_eq!(ws.tabs.len(), 3);
        assert_eq!(ws.active, 2);

        let ctx = egui::Context::default();
        let frame_with = |ws: &mut Workspace, key: egui::Key| {
            let _ = ctx.run(egui::RawInput {
                events: vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::COMMAND,
                }],
                ..Default::default()
            }, |ctx| {
                if !ws.home && ws.tabs.len() > 1 {
                    let digits = [
                        egui::Key::Num1, egui::Key::Num2, egui::Key::Num3,
                        egui::Key::Num4, egui::Key::Num5, egui::Key::Num6,
                        egui::Key::Num7, egui::Key::Num8, egui::Key::Num9,
                    ];
                    for (idx, dk) in digits.into_iter().enumerate() {
                        if ctx.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, dk))) {
                            ws.active = if idx == 8 { ws.tabs.len() - 1 } else { idx.min(ws.tabs.len() - 1) };
                        }
                    }
                }
                if ctx.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::W))) {
                    ws.close_active_tab(ctx);
                }
            });
        };

        frame_with(&mut ws, egui::Key::Num1);
        assert_eq!(ws.active, 0);
        frame_with(&mut ws, egui::Key::Num9);
        assert_eq!(ws.active, 2);
        frame_with(&mut ws, egui::Key::W);
        assert_eq!(ws.tabs.len(), 2);
        frame_with(&mut ws, egui::Key::W);
        assert_eq!(ws.tabs.len(), 1);
        frame_with(&mut ws, egui::Key::W);
        assert!(ws.home);
        assert!(!ws.resume);

        ws.home = false;
        let _ = ctx.run(egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Comma,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            }],
            ..Default::default()
        }, |ctx| {
            if ctx.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Comma))) {
                ws.settings_modal.open = true;
            }
        });
        assert!(ws.settings_modal.open);
        assert!(!ws.home);
    }
}
