# Changelog

All notable changes to MindCraft will be documented in this file.

## [Unreleased]

## [0.2.1] - 2026-11-29

### Added
- Sibling reordering in the canvas context menu: `上移` / `下移` (`⌥↑` / `⌥↓`) where a lane stacks downwards and `左移` / `右移` (`⌥←` / `⌥→`) where it stacks sideways, hidden automatically when the topic already sits at the edge of its lane (`Map::reorder_target`).

### Changed
- Crate renamed from `branchbook` to `mindcraft` (`app/Cargo.toml`, `app/Cargo.lock`); the user data folder is now `MindCraft/` and existing `Branchbook/` state (library index, recovery snapshots, custom markers) is migrated once on first launch (`app/src/paths.rs`).
- `⌥↑` / `⌥↓` step exactly one slot inside the painted lane (`Map::reorder_target`, `Canvas::reorder_step`) instead of trusting radial navigation, so a topic can no longer be dropped across to the other side of a mind map.
- Test counts in `README.md` and both atlas handoffs now match the real suite (128 tests).
- Drag and drop inside a lane now reorders: the whole gap between two stacked siblings is a drop band, a topic can no longer be turned into a floating topic by a near miss, the canvas auto-scrolls near its edges while dragging, and a drag starts after 4pt instead of 2pt so a click never nudges a branch.

### Fixed
- Dragging a branch into the gap between two siblings used to emit `Action::Detach` — the branch was torn out as a floating topic instead of reordered, because the insertion test only accepted an 8pt halo around a topic plus its 25% edge. The gap band (`Map` hit → nearest same-column sibling, ±24pt horizontally) now emits `Action::Beside`, and `Detach` needs 28pt of clearance from every topic.
- Silenced the three `dead_code` warnings for `concentric_radius`, `window_corner_radius`, and `sidebar_corner_radius` with a documented `#[allow(dead_code)]` instead of deleting the live-NSWindow radius primitive.

## [0.2.0] - 2026-11-29

### Added
- macOS native chrome redesign: traffic lights aligned at `TRAFFIC_LIGHT_CENTER_Y = 22.0` inside a 44pt unified toolbar, full-size content view, and no title bar.
- Unified Coral Red brand accent (`#D9464E` light / `#EB5E66` dark) across the interface, library, settings, canvas, zones, inspectors, and Gantt.
- Docked editor panels: multi-tab strip below the toolbar, 280pt / 276pt sidebars, and a 28pt status bar (no more Outliner bottom occlusion).
- Home screen rebuilt with a full-height macOS sidebar, a 52pt action bar, and live thumbnails on recent cards; Settings became a left-rail modal.
- English `docs/atlas/` (index, architecture, logic map, feature map, dev rules, handoff) and six refreshed screenshots in `docs/images/`.

### Changed
- Split `Panel::Slide` out of `Panel::Format`, leaving Format as a two-tab (`样式` | `画布`) inspector.
- Gantt axis headers show real calendar dates (`MM/DD`) instead of `D1`/`D2` placeholders.
- `README.md` and `app/README.md` rewritten around the v0.2.0 brand and feature set.

### Fixed
- Outliner bottom row was occluded by the window edge in narrow layouts.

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
