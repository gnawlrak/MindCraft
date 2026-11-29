# MindCraft

**MindCraft** is a fast, pure-local desktop mind-mapping application built with **Rust**, **eframe / egui**, and **wgpu**, featuring native `.xmind` compatibility, multi-tab editing, 14 professional layouts, and offline multi-format export.

[中文文档](app/README.md) · [Contributing](CONTRIBUTING.md) · [Changelog](CHANGELOG.md)

## Features

- **Native `.xmind` Compatibility & Fast Local Storage**
  - Opens and saves modern `.xmind` (`content.json`) and imports legacy `content.xml` archives while preserving unknown fields, embedded assets, and attachments.
  - Compresses archives with ZIP Deflate and automatically generates real `Thumbnails/thumbnail.png` previews on save.
  - Supports macOS Finder double-click / "Open With" (`kAEOpenDocuments`) — opening directly into a new tab or focusing an already-open tab.
- **14 Professional Layouts & Mixed Branch Structures**
  - Mind Map, Logic (Right/Left), Org Chart (Down/Up), Tree (Left/Right), Fishbone (Left/Right/Double), Timeline (Horizontal/Vertical), Matrix, and Tree Table, with per-branch `structureClass` overrides.
- **18 Built-in Daily Templates**
  - Covers Work, Analysis, Learning, Organization, and Life scenarios with category filtering, keyword search, favorites, and live vector previews.
- **Multi-Tab Workspace & Floating Preferences (`⌘,`)**
  - Multi-document tabs (`⌘T`, `⌘W`, `⌘1~9`) with periodic auto-save and crash recovery snapshots.
  - Apple-style 5-tab floating Settings modal (`General`, `Editor`, `Calendar`, `Export`, `Shortcuts`) supporting Light / Dark / System themes, scroll wheel pan/zoom mode, quick-add `+` toggle, auto-edit on insert, default layout & palette, calendar week-start & date format, transparent PNG export, and thumbnail toggle.
- **Multi-View & Rich Topic Objects**
  - Interactive Outliner, Gantt chart with task roll-ups, Fullscreen Pitch Mode, Focus Mode with timer & word counter.
  - Callouts, local images, hyperlinks & internal `xmind:#id` jumps, file attachments, LaTeX math rendering, boundaries, summaries, relationships, zones, style painter, tapered branches, and hand-drawn style.
- **Pure-Local Import & Export**
  - Import: `.xmind`, Markdown, OPML, FreeMind `.mm`.
  - Export: `.xmind`, PNG (1x/2x/3x, optional transparent background), SVG, PDF, Markdown, OPML, Word (`.docx`), Excel (`.xlsx`), PowerPoint (`.pptx`).

## Quick Start

### Download (macOS Apple Silicon)
Download `MindCraft-0.1.0-macos-arm64.dmg` from [GitHub Releases](https://github.com/gnawlrak/MindCraft/releases), open the `.dmg`, and drag `MindCraft.app` into **Applications**.

> **Unsigned / Ad-hoc Signed Build Note**: Because this release is not notarized with an Apple Developer ID certificate, macOS Gatekeeper may block first launch. After copying to `/Applications`, run:
> ```zsh
> xattr -cr /Applications/MindCraft.app
> ```
> (or right-click `MindCraft.app` → **Open**, or allow it in **System Settings → Privacy & Security**).

### Prerequisites
- Rust toolchain (stable, Edition 2021)
- macOS (Xcode Command Line Tools) or Linux (`libxcb`, `libxkbcommon`, `libgtk-3` dev packages)

### Build & Test

```zsh
cd app
cargo test --locked
cargo run --release --locked
```

### Package macOS App Bundle

```zsh
cd app
zsh package.zsh
```

This builds an optimized Release binary (`lto = "thin"`, stripped symbols), bundles `MindCraft.app` with `.xmind` UTI associations and adaptive Light/Dark icon assets, and ad-hoc signs it.

## Project Structure

```text
app/
├── Cargo.toml / Cargo.lock   # Rust crate & locked dependencies
├── package.zsh               # macOS .app Release packager
├── packaging/                # Info.plist & adaptive app icons
├── docs/atlas/               # Architecture, feature map & dev notes
└── src/                      # Application source code
    ├── main.rs               # Entry point & viewport configuration
    ├── workspace.rs          # Multi-tab workspace & global shortcuts
    ├── library.rs            # Home library, recents, favorites & templates
    ├── settings.rs           # AppSettings & floating 5-tab SettingsModal
    ├── editor.rs             # Workbook state, undo/redo & keyboard actions
    ├── canvas.rs             # Layout engine, rendering & pointer interactions
    ├── document.rs           # .xmind ZIP archive reader/writer
    ├── import.rs / export.rs # Local importers & PNG/SVG/PDF/Office exporters
    ├── macos_window.rs       # Traffic-light alignment & Finder open-file handler
    └── ...                   # Outliner, Gantt, Pitch, Zones, Math, Templates
```

## Trademark & Independence Notice

MindCraft is an independent open-source project implementing support for the open `.xmind` file format. It is not affiliated with, endorsed by, or sponsored by Xmind Ltd.

## License

MindCraft is licensed under the [MIT License](LICENSE).
Lucide icons (`app/lucide.ttf`) are licensed under the ISC License (see [`app/LUCIDE-LICENSE`](app/LUCIDE-LICENSE)).
