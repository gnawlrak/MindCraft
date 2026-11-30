# Changelog

All notable changes to MindCraft will be documented in this file.

## [Unreleased]

### Added
- `灵活自由主题` is a toolbar switch next to `自由模式` (the four-way arrow). Turning it on or off raises a warning band under the toolbar — coral border, `注意` heading, dismissible, nine seconds — that spells out what changes: floating topics stop being pushed clear of the other topics, so a drag can leave them on any spot and on top of something else. The canvas inspector row of the same name keeps working and stays in sync, because both read `floatingTopicFlexible` off the sheet.

### Changed
- `手绘风格` is now drawn in world space: branches take three inked passes whose wobble comes from a stable per-topic seed, and topic borders are resampled and nudged along their own normal — the sketch therefore looks the same at 25 % and at 400 % instead of re-rolling as you zoom, and reads as pen on paper rather than a compressed bitmap.
- `渐细分支` is a real wedge: the curve is sampled in world space, the width follows a `(1-t)^1.4` ramp from `1.9×` to `0.14×` of the line width, and the band is filled as a triangle-strip mesh — `convex_polygon` used to triangulate the concave band into blobs.
- `主题层叠` now affects the layout: with the switch off, floating topics that land on top of each other are pushed apart vertically (children travel with their parent) before the map is measured, and the drag preview runs the same `settle_rect` solver so it previews the landing spot. With the switch on the stored coordinates are kept, matching Xmind's `topicOverlapping`.

### Fixed
- The fading end of a hand-drawn branch no longer produces a `NaN` vertex: `sin(pi)` is a hair below zero in `f32`, so the taper is clamped before its square root.
- `手绘风格` keeps a dashed or dotted border dashed: the two inked outlines now run through the line-pattern walker instead of being drawn solid.
- `渐细分支` and the hand-drawn strokes thicken once per zoom, not twice: the brushes rebuild their geometry in map units, so they receive the sheet's line width instead of the already `v.z`-scaled screen width that made a 200 % zoom draw a wedge twice as fat as asked.
- `主题层叠` settles whole subtrees: children travel with their floating parent, so the collision check measures the subtree footprint — a wide child could previously end up underneath the neighbouring topic even though the parent had been pushed clear.
- Rendered images obey their size budget on every platform. `ceil(bounds * scale)` came back one pixel over the requested `max_dim` on x86 (the multiply contracts into an FMA, aarch64 does not), so a 480 px thumbnail was 481 px wide on Windows. The fitted size is now clamped to the bound; scenes large enough to hit the deliberate 0.25 scale floor still render larger rather than being crushed.

## [0.3.0] - 2026-11-30

### Added
- Layout cache: the mind-map layout is built once per document/style change instead of every frame (large maps stay smooth while panning and zooming).
- True-vector multi-page PDF export (outlined Latin/CJK text, alpha, images), `导出全部画布为 PDF…`, auto-expand folded branches on export, Markdown export with extracted images, and batch export from the Home library.
- Freeform Mode with an explicit `.xmind` incompatibility warning and the native `.mindcraft` format.
- Enhanced relationships: curve/straight/elbow routing, line patterns, independent start/end arrows, flip and reset.
- Local multi-level folder library with breadcrumbs; two-way Markdown sync (frontmatter-preserving, external-change reload with conflict prompt).
- Inline rich text in topic titles and a Markdown notes preview.
- Windows/Linux layout & shortcut-hint parity; CI on macOS/Ubuntu/Windows and a tag-triggered release workflow.

## [0.2.2] - 2026-11-30

### Changed
- The `分支` inspector now offers five line shapes (`曲线`, `直线`, `折角`, `圆角折角`, `方括号`), seven arrow ends (`无`, `三角`, `圆点`, `方块`, `菱形`, `竖杠`, `空心圆`) and six line patterns (`实线`, `虚线`, `长虚线`, `点线`, `点划线`, `无`) instead of 3/3/4.
- The `字体` menu, `全局字体`, `中日韩字体` and `系统字体` pickers now list the catalog above instead of three hard-coded names, and a pick repaints the canvas in that face.
- Fullscreen Pitch Mode rebuilt as a presentation player: it now shares the sidebar preview's theme palette (all 7 `slide-appearance` themes), honours `slide-aspect-ratio` with a darkened letterbox mat, shows the ancestor breadcrumb, treats list delivery (`one-by-one-drill-in` / `all-at-once`) and `topic-slide-visibility` per topic, and folds the sheet title, root agenda and root note into the cover.
- Slide typography is now relative to the slide box (`stage.height()/720`, clamped `0.55..2.4`) and shrinks bullet type (30/26/22/18 → 12) until the list fits, so text scales with the window in both `Auto` and fixed aspect ratios.

### Added
- `方括号` branch style: siblings share one upright rail next to the parent (`branch_rail`), so a group of branches reads as a single bracket instead of a zig-zag.
- The `分支形状` button now draws the shape that is selected (four fork/elbow variants plus a brace), so the five options are tellable apart before the menu is opened.
- `app/src/fonts.rs`: a real font catalog — curated macOS families grouped as `中文字体` (PingFang SC, Hiragino Sans GB, Heiti SC/Light, Songti SC, Kaiti SC, Yuanti SC, Hiragino Mincho), `无衬线`, `衬线`, `手写与展示`, `等宽代码`, plus everything found in `/Library/Fonts` and `~/Library/Fonts`. Families load lazily on first use (validated by a throwaway render before registration) so startup is unaffected and text symbols never lose their fallback.
- Pitch player chrome that hides itself while presenting: progress line, `N / total` counter, key hint (`空格 下一张 · ← 上一张 · N 备注 · F 全屏 · Esc 退出`), a presenter-notes band on `N`, `F` fullscreen toggle, `Home`/`End`/`PageUp`/`PageDown`, click-to-advance, right-click to go back, and an auto-hidden cursor after 2.2 s idle.

### Fixed
- Branch options are now all rendered: `line-class`, `arrow-end-class` and `line-pattern` used to be switched on in the painter for a shorter list than the menus offered, so adding a choice would have been silently ignored.

- Picking a font no longer does nothing: `字体` used to offer `NeverMind` / `无衬线` / `等宽` where the first two rendered identically, and `全局字体` only accepted names the renderer never loaded.
- The cover no longer eats the first `Space`: advancing from the cover now moves to the next slide instead of silently incrementing a counter.
- Deck building no longer drops every topic past the 11th (`if idx > 9 { break }`), and no longer walks past 12 painted bullets without telling the presenter (`还有 N 项未显示`).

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
