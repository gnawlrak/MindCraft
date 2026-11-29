# Changelog

All notable changes to MindCraft will be documented in this file.

## [0.1.0] - 2026-11-29

### Added
- Pure-local Rust + `eframe`/`egui` (`wgpu`) desktop mind-mapping app with `.xmind` read/write support.
- Multi-tab workspace (`⌘T`, `⌘W`, `⌘1~9`) with periodic auto-save and crash recovery.
- Floating 5-tab macOS-style Settings modal (`⌘,`) with General, Editor, Calendar, Export, and Shortcuts tabs.
- 14 professional layouts with per-branch mixed `structureClass` support.
- 18 built-in daily templates across 5 categories with search, favorites, and live previews.
- Outliner, Gantt chart, Fullscreen Pitch Mode, and Focus Mode views.
- Local import (`.xmind`, legacy `content.xml`, Markdown, OPML, FreeMind `.mm`) and export (`.xmind`, PNG with optional transparent background, SVG, PDF, Markdown, OPML, DOCX, XLSX, PPTX).
- ZIP Deflate compression and automatic `Thumbnails/thumbnail.png` generation on save.
- macOS `.app` Release packaging (`zsh package.zsh`), Finder `.xmind` double-click support (`kAEOpenDocuments`), and adaptive Light/Dark icon & theme support.
