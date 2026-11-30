# MindCraft Agent Guide

MindCraft is a local, GPU-accelerated Rust (`eframe`/`egui`/`wgpu`) desktop mind-mapping application natively compatible with `.xmind` archives and `.mindcraft` (Freeform Mode) documents.

## 1. Project Atlas (Read First)

Before doing broad source reads, consult `docs/atlas/INDEX.md` and the relevant atlas files:
- `docs/atlas/INDEX.md` — Atlas entry point
- `docs/atlas/architecture.md` — Module layout, window/workspace shell, and UI chrome hierarchy
- `docs/atlas/logic-map.md` — State ownership, command/action dispatch, persistence, and rendering flow
- `docs/atlas/feature-map.md` — User-facing capabilities mapped to source files and tests
- `docs/atlas/dev-rules.md` — Build, test, packaging, and UI token conventions
- `docs/atlas/handoff.md` (and `app/docs/atlas/handoff.md`) — Latest verified state, release notes, and open TODOs

Update only the affected atlas sections after verified code or project-state changes.

## 2. Key Paths & Modules

| Path | Purpose |
| :--- | :--- |
| `app/Cargo.toml`, `app/Cargo.lock` | Rust crate manifest (`mindcraft`, v0.3.0) |
| `app/src/main.rs` | Entry point (`eframe::run_native`), CLI/URL open handling, `Workspace` boot |
| `app/src/workspace.rs` | Top-level `eframe::App` (`Workspace`), Home vs. Editor, multi-tab `Vec<Editor>`, global shortcuts |
| `app/src/library.rs` | Home workspace (`Library`), `library.json`, local multi-level folder mounting, batch export, async thumbnails |
| `app/src/interface.rs` | Editor chrome (`ChromePalette`, 44pt toolbar, Freeform toggle & modal, docked sidebars, 30pt footer) |
| `app/src/editor.rs` | `Editor` state, undo/redo snapshots, keyboard shortcuts, Freeform Mode, `.md` sync polling, `Action` dispatch |
| `app/src/canvas.rs` | Owned layout engine, `LayoutCache`, relationship routing (`curve`/`straight`/`elbow`), hit-testing, inline edit |
| `app/src/layouts.rs`, `navigation.rs`, `structures.rs`, `zones.rs` | 14+ map structures, spatial keyboard navigation, summaries/boundaries, zones |
| `app/src/rich_text.rs` | Topic inline rich text (`==highlight==`, `**bold**`, `*italic*`, `~~strike~~`, `` `code` ``, `{#hex|color}`) & notes Markdown preview |
| `app/src/fonts.rs` | Curated + user font catalog & lazy `FontFamily::Name` loader |
| `app/src/format_sidebar.rs`, `topic_inspector.rs`, `map_inspector.rs` | 2-tab Format Inspector (`样式` / `画布`) at `276pt` width |
| `app/src/slide_sidebar.rs`, `pitch.rs` | `Panel::Slide` sidebar and fullscreen Pitch presentation player |
| `app/src/outliner.rs`, `gantt.rs` | Interactive Outliner view and real-date Gantt chart view |
| `app/src/document.rs`, `import.rs`, `export.rs`, `pdf_export.rs`, `md_sync.rs` | `.xmind`/`.mindcraft` ZIP I/O, multi-format import/export, vector PDF (`ttf-parser` + `flate2`), bidirectional `.md` sync |
| `app/src/settings.rs`, `recovery.rs`, `templates.rs` | `AppSettings` JSON + 5-tab Settings modal, crash recovery, built-in templates |
| `app/src/macos_window.rs` | Cocoa FFI for macOS traffic lights, app menu localization, dock icon, Finder open-file events |
| `app/packaging/Info.plist`, `app/package.zsh` | macOS bundle metadata (`.xmind` + `.mindcraft` UTIs) and `.app` packaging script |
| `.github/workflows/ci.yml`, `release.yml` | Cross-platform CI and release workflows (macOS, Windows, Linux) |

## 3. Build, Test & Packaging Commands

- **Unit tests (all 164 must pass without skipped assertions)**:
  ```zsh
  cargo test --locked --manifest-path "app/Cargo.toml"
  ```
- **Release compile check**:
  ```zsh
  cargo check --release --manifest-path "app/Cargo.toml"
  ```
- **Run dev build**:
  ```zsh
  cargo run --manifest-path "app/Cargo.toml"
  ```
- **Build macOS `.app` bundle**:
  ```zsh
  zsh app/package.zsh
  ```
- **Update local `/Applications/MindCraft.app`** (never run `rm -rf` on `/Applications/...`):
  ```zsh
  osascript -e 'tell application "MindCraft" to quit' 2>/dev/null || true
  ditto "app/MindCraft.app" /Applications/MindCraft.app
  ```

## 4. Architectural & Compatibility Invariants

- **Theme & workbook defaults**: Keep `ChromePalette`, `LibraryPalette`, `SettingsModal`, `canvas::FOCUS`, and `gantt` aligned on the Coral Red brand accent (`#D9464E` light / `#EB5E66` dark). Do **not** alter `canvas::PALETTES` or `centralTopic` `#3949ab` defaults — `.xmind` compatibility and layout tests depend on them.
- **Window & toolbar chrome**:
  - Top toolbar is `44pt` (`TITLEBAR_H = 44.0`, `TRAFFIC_LIGHT_CENTER_Y = 22.0`). Keep `doc-tabs` strictly below `editor-toolbar` so macOS traffic lights (`x=20..74, y=15..29`) are never overlapped.
  - Toolbar controls must fit within the `760pt` minimum width (`floating_controls_fit_and_receive_pointer_events` test).
  - Keep `SidePanel::left("search-navigation")` bounded inside `UiBuilder::new().max_rect(rect)` with `clip_rect` so `resizable(true)` never drifts across frames.
- **Layout cache & fonts**:
  - `Canvas::layout_cache` is keyed by `(sheet_hash, layout, palette, dark_paper, fonts::generation(ctx), ppp_bits)`.
  - Font generation must stay scoped per `egui::Context` via `temp_data` (never a global atomic) so parallel tests do not invalidate each other's caches.
  - Lazy-loaded fonts (`fonts::ensure_family`) must defer `FontFamily::Name` usage until the next frame after `ctx.set_fonts(...)` and always preserve `"cjk"`, `"symbols"`, and `"lucide"` fallbacks.
- **Format compatibility**:
  - Preserve unknown `.xmind` fields, extra ZIP entries, and the `branchbookPalette` key.
  - Freeform Mode records free topic positions, blocks `.xmind` export to avoid corrupting tree files, and defaults to `.mindcraft` while staying cleanly reversible to tree layout.

## 5. Git & Release Rules

- Always work on feature branches and merge via PRs (`main` is branch-protected).
- Stage files explicitly (`git add <file1> <file2>`); **never** use `git add -A` or `git add --all`.
- When cutting a release, keep version and build numbers synchronized across `app/Cargo.toml`, `app/Cargo.lock`, `app/packaging/Info.plist`, `CHANGELOG.md`, `README.md`, `app/README.md`, and `docs/atlas/`.
