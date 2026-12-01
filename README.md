<p align="center">
  <img src="docs/images/app-icon.png" width="108" height="108" alt="MindCraft icon">
</p>

<h1 align="center">MindCraft</h1>

<p align="center">
  <strong>Fast, pure-local mind-mapping studio built in Rust — natively compatible with <code>.xmind</code>.</strong>
</p>

<p align="center">
  <a href="https://github.com/gnawlrak/MindCraft/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/gnawlrak/MindCraft/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/gnawlrak/MindCraft/releases"><img alt="Latest Release" src="https://img.shields.io/github/v/release/gnawlrak/MindCraft?style=flat-square&color=d9464e"></a>
  <img alt="Platforms" src="https://img.shields.io/badge/Platforms-macOS%20%C2%B7%20Linux%20%C2%B7%20Windows-2b68bf?style=flat-square">
  <img alt="Stack" src="https://img.shields.io/badge/Built%20with-Rust%20%C2%B7%20egui%20%C2%B7%20wgpu-1f2328?style=flat-square">
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/License-MIT-16816e?style=flat-square"></a>
</p>

<p align="center">
  <a href="https://github.com/gnawlrak/MindCraft/releases/latest"><img alt="Download for macOS" src="https://img.shields.io/badge/Download%20for%20macOS-Apple%20Silicon%20DMG-d9464e?style=for-the-badge&logo=apple&logoColor=white"></a>
</p>

<p align="center">
  <a href="app/README.md"><b>简体中文文档</b></a> ·
  <a href="#what-works-today">What works</a> ·
  <a href="#showcase">Showcase</a> ·
  <a href="#downloads">Downloads</a> ·
  <a href="#keyboard-shortcuts">Shortcuts</a> ·
  <a href="#build-from-source">Build from source</a> ·
  <a href="#architecture">Architecture</a>
</p>

> [!NOTE]
> **Pure local, zero cloud lock-in, zero telemetry.** MindCraft ships as a **12 MB** native GPU-accelerated binary that opens and saves standard `.xmind` workbooks offline, preserves unknown fields and attachments, and renders crisply in Light and Dark mode.

<p align="center">
  <img alt="MindCraft editor with unified 44pt toolbar, mind-map canvas, and 2-tab Format Inspector" src="docs/images/hero-editor.png" width="900"><br>
  <sub>MindCraft v0.3.0 editor — 44pt unified toolbar, 30pt status bar, live canvas rendering, and 2-tab Format Inspector</sub>
</p>

---

## What works today

MindCraft is built for speed, clarity, and complete local ownership of your maps.

- **Think & Structure**: 14 professional layouts — Mind Map, Logic (Right/Left), Org Chart (Down/Up), Tree (Left/Right), Fishbone (Left/Right/Double), Timeline (Horizontal/Vertical), Matrix, and Tree Table — with per-branch mixed `structureClass` overrides and 18 built-in daily templates across 5 scenarios.
- **Style & Illustrate**: In-place multi-line text editing, system fonts, tapered branches, hand-drawn lines, custom color palettes, Style Painter, Callouts, local images, hyperlinks & internal `xmind:#id` jumps, file attachments, LaTeX math, Boundaries, Summaries, Relationships, Zones, and custom SVG markers/stickers.
- **Present & Plan**: Interactive Outliner (`Tab`/`Shift+Tab`/`Option+Arrows`), Gantt chart with real calendar date headers (`MM/DD`) and automatic parent task roll-ups, dedicated Pitch Slide sidebar + Fullscreen Pitch Mode (theme- and aspect-matched to the preview, breadcrumbed section slides, one-by-one or all-at-once bullets, presenter notes, auto-hiding chrome and cursor), and Focus Mode with live timer & word counter.
- **Exchange Files**: Open modern `.xmind` (`content.json`) and legacy `content.xml` archives, Markdown, OPML, and FreeMind `.mm`. Save with ZIP Deflate compression and auto-generated `Thumbnails/thumbnail.png`, or export offline to **PNG** (1x/2x/3x, optional transparent background), **SVG**, true-vector multi-page **PDF** (outlined CJK text, auto-expand folded branches), **Markdown** (with extracted images), **OPML**, **Word (`.docx`)**, **Excel (`.xlsx`)**, and **PowerPoint (`.pptx`)**.
- **Freeform Mode (`.mindcraft`)**: One click in the toolbar turns a map into a free canvas — drag any topic anywhere. Freeform maps cannot be saved or exported as Xmind-compatible `.xmind` (clearly warned before switching) and default to MindCraft's own `.mindcraft` format; switch back to tree auto-layout any time without losing content.
- **Markdown-native Workflow**: Open `.md` files with two-way sync — YAML frontmatter is preserved, `⌘S` writes back in place, and external edits (Obsidian, VS Code…) hot-reload automatically. Topic titles support inline rich text (`==highlight==`, `**bold**`, `` `code` ``, `{#D9464E|color}`) and notes have a Markdown preview.
- **Local Library**: Mount local folders as a multi-level tree with breadcrumbs, and batch-export selected maps to PDF / PNG / SVG / Markdown.
- **Native macOS Experience**: Docked `44pt` unified toolbar (with exposed Undo/Redo & traffic-light centering), multi-tab workspace (`⌘T`, `⌘W`, `⌘1~9`), macOS left-rail Preferences modal (`⌘,`), full-height Home workspace, Finder double-click `.xmind` association (`kAEOpenDocuments`), system symbol font fallback (`⇧`/`⌥`/`⌘`), adaptive Light/Dark sync, and periodic auto-save with crash recovery.

---

## Showcase

<table>
  <tr>
    <td width="50%"><img alt="Home library and template gallery with live previews" src="docs/images/home-library.png"><br><sub>Home library, favorites, and 18 daily templates with live vector previews</sub></td>
    <td width="50%"><img alt="Markers, stickers, and illustrations sidebar" src="docs/images/markers-panel.png"><br><sub>Markers, custom stickers, and illustrations sidebar with drag-and-drop</sub></td>
  </tr>
  <tr>
    <td width="50%"><img alt="Paired Task Calendar and Slide preview sidebars" src="docs/images/task-slide.png"><br><sub>Paired Task Calendar (configurable week-start & date format) and Pitch Slide preview</sub></td>
    <td width="50%"><img alt="Global Search and Replace alongside the Format Inspector" src="docs/images/search-format.png"><br><sub>Global Search & Replace with canvas highlighting alongside the Format Inspector</sub></td>
  </tr>
</table>

---

## Downloads

| Platform | Artifact | Notes |
| :--- | :--- | :--- |
| **macOS (Apple Silicon / `arm64`)** | [`MindCraft-0.3.0-macos-arm64.dmg`](https://github.com/gnawlrak/MindCraft/releases/latest) | Universal `.xmind` UTI association, adaptive Light/Dark icon, ~7.1 MB compressed DMG |
| **Windows (x64) / Linux (x64)** | `MindCraft-0.3.0-windows-x64.zip` / `MindCraft-0.3.0-linux-x64.tar.gz` | Built by the tag-triggered GitHub Actions release workflow (attached to the release when CI finishes) |
| **Intel macOS** | Build from source | Compiles natively with `cargo build --release --locked` |

> [!TIP]
> **Unsigned / Ad-hoc Signed macOS Build**: Releases are ad-hoc signed without an Apple Developer ID notarization certificate. After dragging `MindCraft.app` into `/Applications`, run this once in Terminal if Gatekeeper blocks first launch:
> ```zsh
> xattr -cr /Applications/MindCraft.app
> ```

---

## Keyboard Shortcuts

<details>
<summary>View keyboard shortcuts</summary>

| Shortcut | Action |
| :--- | :--- |
| `Tab` / `Return` | Add child topic / Add sibling topic |
| `Space` / `⇧Return` | Edit topic title / New line inside title |
| `⌘T` / `⌘W` / `⌘1~9` | New tab / Close tab / Switch tabs |
| `⌘O` / `⌘S` / `⌘,` | Open / Save / Floating Preferences |
| `⌘F` / `⌘/` / `⌘;` | Global Find & Replace / Fold branch / Drill-down focus |
| `⌘⌥1` – `⌘⌥9` | Expand selected branch to level 1–9 |
| `⌥↑` / `⌥↓` | Reorder sibling topics |
| `⌘⇧[` / `⌘⇧]` | Switch sheets |
| `Esc` | Exit inline edit / Focus Mode / Gantt / Settings |

</details>

---

## Build from Source

### Prerequisites
- Rust toolchain (stable, Edition 2021)
- **macOS**: Xcode Command Line Tools
- **Linux**: `libxcb-render0-dev`, `libxcb-shape0-dev`, `libxcb-xfixes0-dev`, `libxkbcommon-dev`, `libgtk-3-dev`, `libssl-dev`

```zsh
git clone https://github.com/gnawlrak/MindCraft.git
cd MindCraft/app

# Run all 168 unit tests offline
cargo test --locked

# Run optimized Release build
cargo run --release --locked

# Package macOS .app bundle (Thin LTO + stripped symbols + ad-hoc codesign)
zsh package.zsh
```

---

## Architecture

```text
docs/atlas/                   # Architecture, feature map & logic notes
app/
├── Cargo.toml / Cargo.lock   # Rust crate & locked dependencies
├── package.zsh               # macOS .app Release packager & UTI registrar
├── packaging/                # Info.plist & adaptive Light/Dark app icons
└── src/
    ├── main.rs               # Entry point & native viewport configuration
    ├── workspace.rs          # Multi-tab workspace & global shortcuts
    ├── library.rs            # Native Home library, local folders, batch export
    ├── md_sync.rs            # Two-way Markdown sync (frontmatter-safe)
    ├── rich_text.rs          # Inline rich text & Markdown notes preview
    ├── pdf_export.rs         # Multi-page vector PDF writer
    ├── settings.rs           # AppSettings & macOS left-rail SettingsModal
    ├── editor.rs             # Workbook state, undo/redo & keyboard actions
    ├── canvas.rs             # 14-layout engine, rendering & pointer interactions
    ├── document.rs           # .xmind Deflate ZIP reader/writer & thumbnails
    ├── import.rs / export.rs # Local importers & PNG/SVG/PDF/Office exporters
    ├── macos_window.rs       # Traffic-light alignment & Finder open-file handler
    └── ...                   # Outliner, Gantt, Pitch, Zones, Math, Templates
```

---

## Trademark & Independence Notice

MindCraft is an independent open-source project implementing support for the open `.xmind` file format. It is not affiliated with, endorsed by, or sponsored by Xmind Ltd.

## License & Credits

- **Code**: Licensed under the [MIT License](LICENSE).
- **Icons**: Lucide icon font (`app/lucide.ttf`) is licensed under the ISC License (see [`app/LUCIDE-LICENSE`](app/LUCIDE-LICENSE)).
- **Stack**: Powered by Rust, [`eframe`](https://github.com/emilk/egui), `egui`, and `wgpu`.
