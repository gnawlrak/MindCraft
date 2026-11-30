# Logic Map

## UI Frame & Panel Order (`Workspace::update` -> `Editor::update_workspace`)
1. `Workspace::update` resolves system/user theme (`resolve_dark`), applies `interface::apply_theme(ctx, dark)`, handles macOS traffic lights & pending Finder open-file paths, and processes global shortcuts (`⌘,`, `⌘W`, `Esc`, `⌘1~9`).
2. In **Home mode** (`self.home == true`): `Library::show` renders the full-height sidebar (`228pt`) and top action bar (`52pt`) + card grid, returning `Option<Choice>` to `Workspace::dispatch`.
3. In **Editor mode** (`self.home == false`): `Editor::update_workspace` renders in strict top-down/outer-in order when `!self.focus`:
   - `TopBottomPanel::top("editor-toolbar")` (`44pt`, `84pt` macOS traffic-light inset, 3-zone layout: Left Home/Title/Undo `\u{e2a0}`/Redo `\u{e29f}`/Search, Center map editing tools `联系线/概要/外框/专区/标签/任务/插入`, Right Export/Markers/Format/Settings).
   - Optional `TopBottomPanel::top("doc-tabs")` (`30pt`) rendered below the 44pt toolbar when `self.tabs.len() > 1`.
   - `TopBottomPanel::bottom("editor-statusbar")` (`30pt`, left sheet tabs + `+`, right topic counter, zoom controls, and view toggles `导图/大纲/甘特图/专注模式/演说预览`).
   - `SidePanel::left` (`280pt` Search/Task) & `SidePanel::right` (`276pt` Format/Markers/Notes/Slide).
   - `CentralPanel` (`gantt::show`, `outliner::show`, or `show_zone_map`).
4. `SettingsModal::show` renders in `Order::Foreground` above either Home or Editor.

## Brand Color System
- Unified Coral Red brand accent across `ChromePalette`, `LibraryPalette`, `SettingsModal`, `canvas::FOCUS`, `zones`, `gantt`, `topic_inspector`, and `map_inspector`:
  - Light: `#D9464E` (`rgb(217, 70, 78)`), soft tint `#FCECED` (`rgb(252, 236, 237)`).
  - Dark: `#EB5E66` (`rgb(235, 94, 102)`), soft tint `#422428` (`rgb(66, 36, 40)`).

## Sibling Reordering
- `Map::reorder_target(id, delta, vertical)` (`canvas.rs`) returns the topic one slot away in the order the lane is painted plus whether it sits after this one in the sheet's JSON order. It walks only siblings on the same side, reverses that walk for a mind map's left lane (`reversed_lane`), rejects summaries/callouts, and requires the target to be mostly along the requested axis — so sideways-stacked layouts answer `vertical = false`, not `true`.
- `Canvas::reorder_step(sheet, id, Key::ArrowUp | Key::ArrowDown)` (`navigation.rs`) maps the arrow to `delta = ∓1`, builds the `Map`, and returns `Action::Beside(id, anchor, after)`.
- `Editor::keys` sends `⌥↑` / `⌥↓` through `reorder_step` and leaves `⌥←` / `⌥→` on the spatial `sibling_in_direction` path.
- The topic context menu offers the pair that matches the lane: `上移`/`下移` with `⌥↑`/`⌥↓`, or `左移`/`右移` with `⌥←`/`⌥→`; both items disappear at the lane edge.

## Drag Reordering
- `Canvas::show` (`canvas.rs`) keeps `self.drag = Some((id, offset))` while the primary button is down on a topic (`topic_lift` = pointer moved more than 4pt from `press_origin`, so a click or double click never starts a drag).
- With a drag live, the canvas auto-scrolls: `edge = 46.0`, `pull(d) = (1 - d/edge)^2 * 9`, applied to `self.pan` (and `view.origin`) when the pointer enters an edge band.
- Drop decision, in order: over a topic (`map.hit`) → its top/bottom quarter inserts (`insertion`) and its middle reparents (`target`); not over any topic → the nearest sibling of the same column within `reach = max(height, 24) + 24/z` vertically and `±24/z` horizontally becomes the insertion anchor, so the whole gap is a band.
- `after` is visual-to-file converted with `below ^ reversed_lane(parent, side)`; a mind map's left lane therefore answers the drop by what is painted, not by file order.
- A drop that stays within 28pt of any topic does nothing rather than `Action::Detach`; only clearly empty canvas floats the branch.
- Affordances: the insertion point is a 2px `rgb(43,104,191)` line plus 3px dot at the sibling's top/bottom edge; the reparent target is the teal `rgb(0x09866a)` ring from `draw_topic(..., drop = true, ...)` (`rect.expand(4.)`, `Stroke::new(2.5, ...)`).
- Covered by `canvas::tests::dropping_between_siblings_reorders_and_a_near_miss_does_not_detach`, which asserts both the emitted `Action`s and the painted line/ring through `DragHarness`.

## Presentation Player
- `PitchState` (`pitch.rs`) carries `active`, `slide`, `revealed`, `transition`, `reveal_age`, `notes`, `idle`, `help`, `entered`, `fullscreen`; `start()` resets it, `open_at(slide, revealed, notes)` seeds it for `--panel pitch:<slide>[:<revealed>][-notes]`.
- `build_deck(sheet)` reads the sheet once: the cover takes the root title, the sheet title as subtitle, the root's direct children as an agenda (up to 10) and the root note; `walk()` mirrors the outliner, honours `topic-slide-visibility = "skip"`, records the ancestor trail as the breadcrumb (`"Root · Branch"`), and marks a topic `at_once` when `slide-delivery` is `all-at-once`. Topics with neither bullets nor a note become `SlideKind::Section`.
- Deck theme/aspect come from the same helpers the sidebar preview uses (`slide_theme`, `slide_aspect`, `slide_delivery`, `palette` in `editor::slide_sidebar`), so the player and the preview can never disagree on colour.
- `advance` / `retreat` step `revealed` first and only then change slide; the cover always leaves on the first press (`reveals(cover) == 0`, fixing the old no-op first `Space`).
- `fit_frame(screen, aspect)` letterboxes the slide box inside the window for `16:9` / `4:3` / `9:16` / `3:4` and leaves `Auto` full-bleed; the mat behind it is `dim(bg)` (`×0.9` light, `×0.45` dark).
- Typography is relative to the box: `s = (stage.height()/720).clamp(0.55, 2.4)`; content bullets start at 30/26/22/18·s by count and shrink by `0.92` until the list fits or hits `12s`; `cap = 12.min(shown)` and an `还有 N 项未显示` line appears only when a fully revealed slide holds more.
- Input in `show()`: the first frame arms only, then `Esc` exits (and drops fullscreen / restores the cursor), `Space`/`→`/`↓`/`PageDown`/`Enter` advance, `←`/`↑`/`PageUp`/`Backspace` retreat, `Home`/`End` jump, `N` toggles the notes band, `F` toggles fullscreen, `H`/`?` re-shows the hint; a click advances and a right click retreats. After 2.2 s idle the chrome fades and `ViewportCommand::CursorVisible(false)` hides the pointer.
- `interface.rs`'s `pitch` branch calls `crate::pitch::show(...)` and then `finish_frame(ctx)` (it used to `return` early, which kept `--screenshot --panel pitch` from ever saving).

## Font Catalog

- `fonts.rs` is the single source of truth for typefaces. `system_font_index()` indexes `/System/Library/Fonts` (depth 2), `/Library/Fonts`, `~/Library/Fonts`, `/usr/share/fonts`, `C:/Windows/Fonts` and the downloadable `com_apple_MobileAsset_Font*` assets; `catalog()` then resolves about 40 curated families (`中文字体`, `无衬线`, `衬线`, `手写与展示`, `等宽代码`) by file name, appends up to 64 user-installed faces, and skips non-text fonts (`LastResort`, `Braille`, `Apple Symbols`, emoji, STIX subsets).
- `ensure_family(ctx, family)` resolves a document value (`fo:font-family`, `cjk-font-family`) to an `egui::FontFamily::Name`. The first call validates the bytes in a throwaway `egui::Context` (a `catch_unwind` render probe), stores them in a `Mutex<FontRegistry>`, and rebuilds the font definitions — so it returns `None` for exactly one frame and `Some` from the next one onward; `""`, `NeverMind` and `sans-serif` map to the built-in proportional family, `monospace` to `FontFamily::Monospace`.
- `rebuild_fonts` always starts from `interface::font_definitions()` and appends each loaded family as `custom:<family>` chained *before* the default proportional stack, so CSCJK fallbacks, `symbols` (`⇧⌥⌘`) and `lucide` icons survive every switch; `apply_global_system_font` / `reset_global_system_font` push the `系统字体` override into the same registry.
- `canvas.rs` stores `Node::font_family` from `Style::text("fo:font-family")` (and `Map::cjk_font` from `cjk-font-family`) and builds its `LayoutJob` with `FontId::new(size, family)`; the CJK override splits runs by codepoint range exactly as the old `Songti SC` special case did.
- The `样式 → 文本 → 字体` menu and the `画布` tab's `全局字体` / `中日韩字体` / `系统字体` pickers all read `fonts::catalog()` (grouped with separators, `fonts::display_label` for the closed state); picking a face writes the same document keys the renderer already read.

## Branch Styling
- `line-class` (short code after the last `.`): `curve` / `straight` / `elbow` (midpoint rail) / `roundedElbow` / `bracket`. `bracket` uses `branch_rail(a.x, b.x, side, z) = a.x + side*min(16z, span/2)`, so every sibling of one parent draws the same upright and the group reads as a single bracket. Classic documents keep `roundedElbow` when the value is empty and the parent is not the root.
- `arrow-end-class`: `none` / `triangle` / `dot` / `square` / `diamond` / `bar` / `circle`, all painted by `draw_endpoint` at the child-side anchor `b` (offset along `side`; `bar` is perpendicular to the line).
- `line-pattern`: `solid`, `dash`, `longDash`, `dot`, `dashDot` (all via `patterned_line`), `none` (draws nothing). `dashed_polyline` walks the polyline once and emits `Shape::line` runs per `(on, gap)` cycle, so multi-length patterns (dot-dash) need no special case; `unit = max(z, stroke.width, 0.5)` keeps dashes visible at high zoom.
- `export.rs` mirrors both tables (`stroke-dasharray` for `dash`/`longDash`/`dot`/`dashDot`, `M/L` path for `bracket`), so SVG export never disagrees with the canvas.
- `canvas::tests::every_branch_option_in_the_inspector_is_handled_by_the_painter` walks `BRANCHES` / `ENDPOINTS` / `PATTERNS` and fails if a menu entry has no painter branch or paints nothing — the guard against "点了没反应".

## Performance Layout Cache & Painless Export (M1)
- `canvas.rs` owns `Map` / `Node` / `Summary` / `Boundary` / `TopicImage` (no `'a` borrow) and caches the built `Map` (plus `id_index` and precomputed `boundaries`) on `Canvas::layout_cache` keyed by `(hash_value(sheet), layout, palette, dark_paper, fonts::generation(ctx), pixels_per_point)`.
- **Drag-restore invariant**: `Canvas::show_with_selection` temporarily moves `map.nodes[j].rect` during live drag preview, recording original rects in `saved_rects` and restoring them before putting `LayoutCache` back at frame end.
- `Canvas::cached_map_for` lets `floating_sibling_position`, `visible_ids`, and `navigation.rs` reuse the cached `Map` without rebuilding.
- **Auto-expand & Vector PDF (`pdf_export.rs`)**: `export::expand_folded_sheet` strips `"branch": "folded"` recursively when `export_expand_folded` is enabled (persisted as `"exportExpandFolded"` in `AppSettings` and toggleable from the export popup & Settings). `pdf_export::to_vector_pdf_pages` writes Flate-compressed multi-page PDF 1.4 (`ttf-parser` glyph outlining for Latin + CJK fallback stacks, `/ExtGState` alpha, vector branch shapes/endpoints, and `/XObject` embedded images).
- **Markdown assets & Home batch export**: `export::to_markdown_with_assets` extracts `xap:resources/...` images into `<stem>_assets/` and links `![title](<stem>_assets/img_N.ext)`. `Library::batch_mode` adds multi-select checkboxes and a `36pt` format bar (`PDF` / `PNG` / `SVG` / `MD`) dispatching `Choice::BatchExport` to `export::batch_export_files`.

## Freeform Mode & Enhanced Relationships (M2)
- **Freeform Mode (`editor.rs`, `canvas.rs`, `interface.rs`, `document.rs`)**: Sheets with `"mindcraftFreeform": true` snapshot all topic centers into `"position"` on entry (`set_freeform_mode`), allow free dragging of any topic (including root), refuse `.xmind` save/export (both UI & `Editor::save` / `save_extension` default to `.mindcraft`, UTI `local.mindcraft.document`), and allow reverting to Tree mode (stripping attached `"position"` without losing nodes).
- **Enhanced Relationships (`canvas.rs`, `editor.rs`, `export.rs`, `pdf_export.rs`)**: `Relation` supports `line-class` (`curve`/`straight`/`elbow`), `line-pattern` (`dash`/`solid`/`dot`/`longDash`/`dashDot`), `arrow-begin-class` & `arrow-end-class` (`none`/`arrow`/`triangle`/`dot`/`diamond`), `Action::FlipRelation`, and `Action::ResetRelationControl`, mirrored in SVG and Vector PDF exports.

## Local Folder Library & Bidirectional Markdown Sync (M3)
- **Local Multi-Level Folders (`library.rs`, `workspace.rs`)**: `Library::mounted_folders` persists under `"folders"` in `library.json`, renders a collapsible directory tree in the sidebar below `Removed` without shifting existing nav row coordinates, and opens `Page::Folder(PathBuf)` with clickable breadcrumbs and subfolder navigation.
- **Bidirectional `.md` Sync (`md_sync.rs`, `editor.rs`, `interface.rs`)**: Opening `.md`/`.markdown` preserves YAML frontmatter (`split_frontmatter`), writes back in-place on `⌘S` (`write_markdown_back`), and polls every 1s (`poll_markdown_sync`) to auto-reload clean external edits or surface a conflict modal when dirty.

## Inline Rich Text, Markdown Notes & Cross-Platform Parity (M4)
- **Inline Rich Text & Markdown Notes (`rich_text.rs`, `canvas.rs`, `topic_inspector.rs`, `interface.rs`)**: `rich_text::parse_inline` parses `==highlight==`, `**bold**`, `*italic*`, `~~strike~~`, `` `code` ``, and `{#RRGGBB|text}` into `LayoutJob` runs while `strip_inline_markup` keeps SVG/PDF exports clean; `Panel::Notes` offers `编辑` | `Markdown 预览` (`render_markdown_notes`).
- **Windows / Linux Parity (`library.rs`, `interface.rs`, `.github/workflows/{ci,release}.yml`)**: Non-macOS targets skip the 50pt traffic-light offset and use `Ctrl+` shortcut hints; CI & Release workflows cover `macos-latest`, `ubuntu-latest`, and `windows-latest`.

## Canvas Switches With A Warning Band
- `Editor::floating_flexible()` / `Editor::toggle_floating_flexible()` live in `map_inspector.rs` next to the inspector row they mirror (`floatingTopicFlexible` on the sheet; `true` = on, missing = off). The toolbar button in `interface.rs` (`\u{e124}`, after `自由模式`) and the `画布 → 高级选项` row call the same writer, so there is one piece of state.
- `Editor::notice: Option<(String, Instant)>` + `Editor::notice(text)` hold a warning that outlives the three-second bottom toast; `Editor::canvas_notice(ctx)` paints it centred under the toolbar (`Area` id `canvas-notice`, `Order::Foreground`, coral `ChromePalette::acc` border, `注意` heading, dismiss `×`) and clears itself after nine seconds.
- Canvas reads the switch at `canvas.rs` drag time (`floating_free`), which is why the wording talks about where a drag may leave a floating topic rather than about layout: with the switch off, `settle_overlapping_topics` and the drag preview keep floats clear of their neighbours.

## Complex Figure Polish (hand-drawn, tapered, topic overlap)
- **Hand-drawn figures (`canvas.rs`)**: `sketch_phase(id)` hashes the topic id with FNV-1a into a stable phase, `sketch_branch` samples the branch bezier in **world space** (`bezier_at` / `bezier_tangent`) and offsets it along the normal by three incommensurate sines faded with `sin(pi*t).max(0.).sqrt()`, and `sketch_passes` stacks three passes (thin/faint, full, wide/fainter) into uneven ink. `sketch_outline` does the same for topic borders: the silhouette is resampled every `11*z` and nudged `1.1*z`, so `topic_body` inks two passes (`ink = border.width.max(1.2*z)`) whenever `Node::hand_drawn` is set.
- **Tapered branches**: `tapered_branch` samples the world-space curve and emits an `egui::Mesh` triangle strip with `hw = tip + (root - tip) * (1-t)^1.4`, `root = (w*1.9).max(2.6)`, `tip = (w*0.14).max(0.22)`; a mesh (not `convex_polygon`) is required because epaint only fills convex polygons.
- **Topic overlap (`topicOverlapping`)**: `Map::build_with_theme` calls `settle_overlapping_topics()` unless the sheet says `"overlap"`. `settle_rect(rect, occupied, gap)` keeps x and pushes along y (`(hit.height()+rect.height())*0.5 + gap`, upward when the topic leans above the blocker, at most 64 rounds); the settled delta translates the whole `[i, end)` subtree, and the drag preview reuses the same solver so the preview equals the landing spot. `TOPIC_GAP = 10.0`.
- **Brush units**: `draw_edges` builds `stroke = Stroke::new(n.line.width * v.z, …)` for screen painting, but `sketch_passes` / `tapered_branch` place their geometry through `View` — they take `n.line.width` (map units) and multiply once, otherwise the ink thickened by `z²` and a 200 % zoom drew a wedge twice as fat as the sheet asked for. Inside `sketch_passes` the pen widths are therefore derived from `width * v.z` while the wobble amplitude stays in map units.
- **Hand-drawn + line pattern**: `topic_body` routes the two `sketch_outline` passes through `patterned_line`, so a dashed or dotted border keeps its rhythm instead of being inked solid.
- **Subtree footprint**: `settle_overlapping_topics` settles the union of `[i, end)` rather than the topic rect alone — children ride along, so a wide child could otherwise end up under a neighbour whose parent had already been pushed clear.
- Guards: `canvas::tests::{floating_topics_only_lie_on_top_of_each_other_when_the_sheet_allows_it, settling_keeps_x_and_moves_a_topic_to_the_side_it_leans_to, settling_keeps_whole_subtrees_apart_not_just_the_topics, hand_drawn_branches_keep_their_shape_at_every_zoom, sketch_outline_wobbles_but_stays_inside_the_topic, tapered_branches_narrow_from_the_parent_to_the_child, tapered_branches_thicken_once_per_zoom_level, hand_drawn_borders_keep_their_line_pattern}`.
