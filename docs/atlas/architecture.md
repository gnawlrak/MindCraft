# Architecture

## Crate & Source Layout (`app/src/`)
- `main.rs`: Application entry point (`eframe::run_native`), CLI/URL file-open handling, and `Workspace` initialization.
- `workspace.rs`: Top-level `eframe::App` (`Workspace`) managing Home vs. Editor mode, multi-tab `Vec<Editor>`, global shortcuts (`⌘W`, `⌘,`, `⌘1~9`, `Esc`, `⌘T`), recovery prompt, and `SettingsModal`.
- `library.rs`: Home workspace (`Library`) with a flush `228pt` macOS sidebar, `52pt` top action bar (`+ 新建导图`, `批量导出` & search), local multi-level folder mounting (`Page::Folder`), local library persistence (`library.json`), multi-select batch export bar, and async `.xmind` thumbnail decoding.
- `interface.rs`: Editor chrome (`ChromePalette`, `Editor::command_bar` 44pt unified top toolbar with Freeform toggle & warning modal, `Editor::footer` 30pt bottom status bar, `Editor::inspector` docked left/right sidebars, and `Editor::update_workspace`).
- `editor.rs`: Core `Editor` state, undo/redo snapshots, keyboard shortcuts, Freeform Mode (`.mindcraft` guard), Markdown sync polling, and `Action` application (`apply`).
- `canvas.rs` / `layouts.rs` / `navigation.rs` / `structures.rs` / `zones.rs` / `rich_text.rs`: Owned mind-map layout engine with `LayoutCache` (`sheet_hash`, `layout`, `palette`, `dark_paper`, `font_gen`, `ppp`), inline rich text spans (`==高亮==`, `**加粗**`, `` `代码` ``, `{#hex|颜色}`), enhanced relationship routing (`curve`/`straight`/`elbow`, dual arrows, patterns), hit-testing, inline editing, summary/boundary/zone rendering, and keyboard spatial navigation.
- `format_sidebar.rs` / `topic_inspector.rs` / `map_inspector.rs` / `fonts.rs`: 2-tab Format Inspector (`样式` / `画布`) at `276pt` width, inline markup strip, plus `fonts.rs` curated/user font catalog & lazy `FontFamily::Name` loader.
- `slide_sidebar.rs` / `pitch.rs`: Dedicated `Panel::Slide` sidebar and fullscreen Pitch presentation mode.
- `search_sidebar.rs` / `task_sidebar.rs` / `marker_sidebar.rs`: Left `280pt` Search/Replace and Task scheduling sidebars, plus right Markers/Stickers/Illustrations sidebar.
- `outliner.rs` / `gantt.rs`: Outliner view and real-date Gantt chart view.
- `settings.rs`: `AppSettings` JSON persistence and macOS left-rail `SettingsModal` (`General`, `Editor`, `Calendar`, `Export`, `Shortcuts`).
- `document.rs` / `import.rs` / `export.rs` / `pdf_export.rs` / `md_sync.rs` / `recovery.rs` / `templates.rs`: `.xmind` & `.mindcraft` ZIP read/write with thumbnail generation, bidirectional `.md` sync (`md_sync.rs`), external format import/export (including Markdown image asset extraction, batch export, and multi-page vector PDF via `ttf-parser` + `flate2`), crash recovery snapshots, and built-in templates.
- `macos_window.rs`: Cocoa FFI for macOS traffic-light positioning (`TITLEBAR_H = 44.0`, `TRAFFIC_LIGHT_CENTER_Y = 22.0`), app menu localization, dock icon sync, and Finder open-file events.
