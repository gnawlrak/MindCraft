# Handoff

## Completed in Latest Session
- Executed full **Option A UI Redesign** with unified Coral Red (`#D9464E` / `#EB5E66`) brand accent:
  1. Aligned macOS traffic lights (`TRAFFIC_LIGHT_CENTER_Y = 22.0`) inside the 44pt top bar (`macos_window.rs`).
  2. Separated `Panel::Slide` from `Panel::Format` (`editor.rs`, `format_sidebar.rs`, `topic_inspector.rs`, `workspace.rs`), leaving Format as a clean 2-tab (`样式` | `画布`) inspector.
  3. Unified Coral Red brand accent across `interface.rs`, `library.rs`, `settings.rs`, `canvas.rs`, `zones.rs`, `topic_inspector.rs`, `map_inspector.rs`, and `gantt.rs`.
  4. Rebuilt Editor chrome as docked native panels: 44pt unified toolbar (with exposed Undo/Redo + segmented `导图 | 大纲 | 甘特图 | 演说` switcher), multi-tab strip below the toolbar, 280pt/276pt docked sidebars, and 28pt bottom status bar (fixing Outliner bottom occlusion).
  5. Updated Gantt axis headers from `D1/D2` to real calendar dates (`MM/DD` via `format_gantt_day`).
  6. De-homogenized Home (`library.rs`) into a full-height macOS sidebar + 52pt top action bar and Settings (`settings.rs`) into a macOS left-rail modal.
- Verified `cargo test --locked --manifest-path "app/Cargo.toml"`: **128 passed, 0 failed**.
- Verified `cargo check --release --manifest-path "app/Cargo.toml"`: **exit 0**.
- Prepared `v0.2.0` release: bumped `Cargo.toml` / `Cargo.lock` / `Info.plist`, refreshed `docs/images/*.png`, updated `README.md` & `app/README.md`, and packaged `MindCraft-0.2.0-macos-arm64.dmg`.

## Open TODOs
- Run interactive visual smoke check on macOS (`cargo run --manifest-path "app/Cargo.toml"`) to capture updated Light/Dark screenshots for `README.md` if desired.
- TODO: ~~Remove or `#[allow(dead_code)]` unused `concentric_radius` / `window_corner_radius` / `sidebar_corner_radius` helpers in `app/src/macos_window.rs`~~ — done: each now carries `#[allow(dead_code)]` plus a comment, because `WINDOW_CORNER_RADIUS` is still refreshed from the live NSWindow in `patch_traffic_lights`.

## Post-release Drift Fixes
- Crate renamed `branchbook` → `mindcraft`; user data moved from `Branchbook/` to `MindCraft/` with a one-time, non-destructive migration in `app/src/paths.rs` (renames the folder, falls back to copying `library.json`, `recovery/`, `markers/`; never clobbers existing data). The `.xmind` key `branchbookPalette` stays for document compatibility.
- `CHANGELOG.md` gained `[Unreleased]` and `[0.2.0]` entries.
- Test counts synced (`docs/atlas/dev-rules.md`, both handoffs, both READMEs) — now **135** after the pitch-player rewrite.
- Added sibling reordering to the canvas context menu and made `⌥↑` / `⌥↓` a lane-bounded step (`Map::reorder_target`, `Canvas::reorder_step`).
- Removed the stale `app/target/MindCraft-0.1.0-macos-arm64.dmg` and rewrote `capture/README.md`, which wrongly claimed `/Applications/Xmind.app` was an unanalysable folder.

## Drag Reordering (latest)
- The canvas could not reorder by dragging: entering the gap between two siblings left the 8pt halo, failed the 25% edge test, and fell through to `Action::Detach`, so the branch was torn out as a floating topic. The whole gap is now a drop band and `Detach` requires 28pt of clearance.
- Added edge auto-scroll (`edge = 46.0`, quadratic pull into `self.pan`) and raised the drag threshold to 4pt so clicks stay clicks.
- Reused the affordances that already existed — the blue insertion line and the teal `drop` ring from `draw_topic` — and removed a duplicate blue frame that briefly painted around the reparent target.
- Suite is **128 passed**; `canvas::tests::dropping_between_siblings_reorders_and_a_near_miss_does_not_detach` asserts both actions and painted shapes through a `DragHarness` (which must reuse one `Document` across frames, and must release the pointer after capturing, or `drag_cancelled` sticks).

## 0.2.1 Release (published)
- PR #4 (`feat/reorder-siblings`) merged as `3a0f541`; tag `v0.2.1`; release "MindCraft 0.2.1 — 拖拽换序可用" is latest, asset `MindCraft-0.2.1-macos-arm64.dmg` 7,488,630 B, sha256 `21c12af618350392f842a7c3a24e1cc156757544e11bc927c78cb1c793548612` (matches the locally built DMG byte for byte; the DMG is not produced by `app/package.zsh` but by `hdiutil create -srcfolder` over a staging folder holding the `.app` plus an `/Applications` symlink).
- Version bumped in `app/Cargo.toml`, `app/Cargo.lock`, `app/packaging/Info.plist` (build 3) and both READMEs; `CHANGELOG.md` moved `[Unreleased]` to `[0.2.1] - 2026-11-29` and left a fresh empty `[Unreleased]`.
- Local `main` was a divergent 0.1.0 fragment (`fe8a0fe`, kept as branch `archive/v0.1.0-local`) and now tracks `origin/main`.

## Presentation Player (latest)
- `pitch.rs` is now a real presentation player rather than a simplified overlay: it shares `editor::slide_sidebar::{palette, slide_theme, slide_aspect, slide_delivery}` (so it can never disagree with the sidebar preview), letterboxes `16:9` / `4:3` / `9:16` / `3:4` over a `dim(bg)` mat, prints the ancestor breadcrumb, distinguishes `SlideKind::Cover | Section | Content`, honours `all-at-once` vs one-by-one delivery, and builds the cover from the sheet title + root agenda + root note.
- Typography scales with the slide box (`s = (stage.height()/720).clamp(0.55, 2.4)`), and bullet type steps down from 30/26/22/18 until the list fits (floor `12s`); `cap = 12.min(shown)` keeps huge lists readable and reports `还有 N 项未显示`.
- Interaction: first frame arms only, then `Space`/`→`/`↓`/`PageDown`/`Enter` advance, `←`/`↑`/`PageUp`/`Backspace` retreat, `Home`/`End` jump, `N` notes, `F` fullscreen, `H`/`?` hint, `Esc` exit; click advances, right click retreats. Idle > 2.2 s fades the chrome and hides the cursor; the footer carries a progress line, `N / total`, and the key hint.

- Two old defects are gone: the cover swallowed the first `Space` (`reveals(cover) == 0`), and `if idx > 9 { break }` silently dropped the 11th+ topic.
- `--panel pitch` / `pitch:<slide>` / `pitch:<slide>:<revealed>` / `-notes` drive screenshots; `interface.rs`'s pitch branch now falls through to `finish_frame`, otherwise the capture never saved.
- Evidence: `app/shots/pitch/*.png` (9 frames, reviewed); untouched editor/home frames are pixel-identical to `app/shots/post-merge/*` (`changed=0/3,587,200`).

## Expanded Font Support (latest)
- Added `app/src/fonts.rs`: discovers 30+ curated macOS/system fonts across `中文字体` (PingFang SC, Hiragino Sans GB, Heiti SC, Heiti Light, Songti SC, Kaiti SC, Yuanti SC, Hiragino Mincho), `无衬线`, `衬线`, `手写与展示`, `等宽代码`, plus user-installed fonts from `/Library/Fonts` & `~/Library/Fonts`.
- Lazy-loads selected font families on demand (`fonts::ensure_family`), deferring `FontFamily::Name` usage until `ctx.set_fonts` takes effect on the next frame (avoiding mid-frame egui panics), validates font bytes via `catch_unwind` before registration, and preserves `"cjk"`, `"symbols"` (`⇧`/`⌥`/`⌘`), and `"lucide"` icon fallbacks.
- Wired per-topic `fo:font-family`, global `fo:font-family`, and `cjk-font-family` rendering in `canvas.rs`, and upgraded the font pickers in `topic_inspector.rs` & `map_inspector.rs` (`fonts::apply_global_system_font` / `reset_global_system_font`).
- Verified `cargo test --locked --manifest-path "app/Cargo.toml"`: **144 passed, 0 failed** (including `switching_font_mid_frame_never_panics_and_renders_on_next_frame` and `all_curated_catalog_fonts_load_and_render_without_panic`).

## Branch Styles (latest)
- The `分支` inspector went from 3 line shapes / 3 arrow ends / 4 patterns to **5 / 7 / 6**: added `圆角折角`, `方括号` (shared sibling rail via `branch_rail`), arrow ends `方块` / `菱形` / `竖杠` / `空心圆`, and patterns `长虚线` / `点划线` (new `dashed_polyline` cycle walker; `dashDot` uses two dash lengths per cycle).
- `export.rs` learned the same tables (`12,6` long dash, `10,4,2,4` dash-dot, `bracket` polyline), so SVG export matches the canvas.
- Suite is **144 passed**; the new guard test walks the inspector tables and fails when an option has no painter branch, which is the failure mode behind "点了没反应".
- Evidence: `app/shots/branches/{01-branch-styles,03-endpoint-matrix,04-endpoint-zoom,05-bracket}.png` (reviewed).

## 0.2.2 Release (published)
- PR #6 (`feat/font-catalog`) merged to `main`, tagged `v0.2.2` (`https://github.com/gnawlrak/MindCraft/releases/tag/v0.2.2`), asset `MindCraft-0.2.2-macos-arm64.dmg` (7,512,098 B).
- Included 30+ lazy-loaded fonts, 5 branch shapes / 7 arrow ends / 6 line patterns + bracket rail, and rewritten fullscreen pitch player.

## M1 — Performance Layout Cache & Painless Export Suite (`feat/m1-perf-and-export`, latest)
- **A1 Layout Cache (`canvas.rs`, `navigation.rs`, `fonts.rs`)**: Made `Map` / `Node` / `Summary` / `Boundary` / `TopicImage` owned (no `'a` lifetime) with `id_index` + precomputed `boundaries`; cached `Map` on `Canvas::layout_cache` keyed by `(hash_value(sheet), layout, palette, dark_paper, fonts::generation(ctx), pixels_per_point)` with drag-preview `saved_rects` restore; reused cache in `navigation.rs`.
- **A2.1 Auto-Expand Folded (`settings.rs`, `editor.rs`, `workspace.rs`, `interface.rs`, `export.rs`)**: Added `export_expand_folded` (`"exportExpandFolded"`, default `true`) in Settings and export popup, plus `expand_folded_sheet`.
- **A2.2 True Multi-Page Vector PDF (`pdf_export.rs`, `export.rs`, `document.rs`, `canvas.rs`)**: Added `ttf-parser 0.25` + `flate2 1` (`rust_backend`, already in `Cargo.lock`). Renders Flate-compressed PDF 1.4 pages with outlined Latin/CJK glyphs, `/ExtGState` alpha, vector boundaries/edges/endpoints, topic shapes, and `/XObject` embedded images; added `导出全部画布为 PDF…` (`pdf-all`).
- **A2.3 Markdown Image Extraction (`export.rs`, `editor.rs`)**: `to_markdown_with_assets` extracts `xap:resources/...` images into `<stem>_assets/` and emits `![title](<stem>_assets/img_N.ext)`.
- **A2.4 Home Batch Export (`library.rs`, `workspace.rs`, `export.rs`)**: Added `批量导出` mode in `Library` (`PDF` / `PNG` / `SVG` / `MD` to chosen folder via `batch_export_files`).
- Verified `cargo test --locked --manifest-path "app/Cargo.toml"`: **152 passed, 0 failed**; `cargo check --release` exit 0.

## Agreed M1–M4 Roadmap (All Completed on `feat/m1-perf-and-export`)
- **M1 (`feat(m1)`)**: A1 Layout Cache (`canvas.rs`, `navigation.rs`, `fonts.rs`) + A2 Painless Export Suite (`pdf_export.rs` multi-page vector PDF, `export_expand_folded`, `to_markdown_with_assets`, Home `batch_mode`).
- **M2 (`feat(m2)`)**: C4 Freeform Mode toggle with explicit warning (refuses `.xmind`, defaults to `.mindcraft`, reversible to Tree mode) + B2 Enhanced relationship routing (`curve`/`straight`/`elbow`, patterns, dual arrows, flip/reset).
- **M3 (`feat(m3)`)**: A3 Local multi-level folder library (`mounted_folders`, tree sidebar, breadcrumbs) + A4 Bidirectional real-time `.md` editing (`md_sync.rs`, frontmatter preservation, 1s external polling + conflict dialog).
- **M4 (`feat(m4)`)**: B1 Topic inline rich text (`rich_text.rs`) & Markdown notes preview (`Panel::Notes`) + B3 Windows/Linux desktop parity & cross-platform CI/Release workflows (`.github/workflows/{ci,release}.yml`).
- Verified `cargo test --locked --manifest-path "app/Cargo.toml"`: **163 passed, 0 failed**; `cargo check --release` exit 0.

## 0.3.0 Release (published)
- PR #7 (`feat/m1-perf-and-export`) merged into `main` (`9a712fb`), tagged `v0.3.0` (`https://github.com/gnawlrak/MindCraft/releases/tag/v0.3.0`), asset `MindCraft-0.3.0-macos-arm64.dmg`.
- Version bumped to `0.3.0` (build 5) in `app/Cargo.toml`, `app/Cargo.lock`, `app/packaging/Info.plist`, `CHANGELOG.md`, `README.md`, and `app/README.md`.
- Local `main` synced with `origin/main` (**163 passed, 0 failed**), and `/Applications/MindCraft.app` updated in-place to `0.3.0` (build 5).

## Complex Figure Polish (latest)
- `手绘风格` no longer flickers with zoom: branch strokes are sampled in world space from a per-topic FNV phase (three passes) and topic borders are resampled and wobbled by `sketch_outline`; `sin(pi)` is negative in `f32`, so the end fade is clamped before the square root (that clamp removed a `NaN` vertex).
- `渐细分支` now paints a `egui::Mesh` wedge (`(1-t)^1.4`, `1.9w → 0.14w`) instead of a `convex_polygon`, which used to triangulate the concave band into blobs.
- `主题层叠` is wired into layout: `settle_overlapping_topics()` pushes overlapping floating topics apart vertically (subtree included) unless `topicOverlapping == "overlap"`; the drag preview shares `settle_rect`, so preview and landing agree.
- Evidence: `app/shots/polish/{before,after}-{hand-drawn,tapered,overlap-off,overlap-on}.png`, `app/shots/polish/VERIFICATION.md`.
- Verified `cargo test --locked`: **163 passed, 0 failed**; `cargo clippy --all-targets` 0 errors.

## Flexible Floating Topic Toggle (latest)
- `灵活自由主题` (`floatingTopicFlexible`) has a toolbar switch next to `自由模式` (Lucide `move`, `\u{e124}`); the canvas inspector row still works, and both read the same sheet key, so they cannot drift.
- Flipping it writes `true` / removes the key through `Editor::toggle_floating_flexible()` (`map_inspector.rs`) and raises a nine-second warning band: `Editor::notice()` stores `(text, Instant)` in `Editor::notice`, `Editor::canvas_notice()` paints it under the toolbar with a coral border, `注意` heading and a dismiss button. The three-second bottom toast is deliberately not reused — this switch changes where topics may land, so the sentence has to stay readable.
- Verified `cargo test --locked`: **164 passed, 0 failed** (`interface::chrome_tests::the_flexible_floating_toggle_sits_in_the_toolbar_and_warns_when_flipped` also fails when the button is removed, when the banner heading changes, or when the wording loses its consequence clause); `cargo clippy --all-targets` 0 errors.
- Evidence: `app/shots/polish/toolbar-{off,on}.png` (switch inactive / active), `app/shots/polish/toolbar-notice{,-on}.png` (warning band, off→on and on→off wording).

## Review Pass (latest)
- Ran `open-code-review` over `origin/main..HEAD` (`ocr_review.sh --from origin/main --to HEAD --effort medium`); it reported three findings in `app/src/canvas.rs` and all three held up when checked against the code: brush width units (`stroke.width` is already `v.z`-scaled), the overlap solver measuring one rect instead of the subtree, and hand-drawn borders swallowing `border-line-pattern`.
- Fixed all three; each carries a guard test that fails when the fix is reverted (`tapered_branches_thicken_once_per_zoom_level` measures the mesh through `draw_edges` at z=1 and z=2, `settling_keeps_whole_subtrees_apart_not_just_the_topics`, `hand_drawn_borders_keep_their_line_pattern` asserts no stroke runs round the whole topic).
- 168 tests pass; frames at 100 % are pixel-identical to the previous pass, so the change only shows up while zoomed.
