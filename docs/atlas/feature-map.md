# Feature Map

| Feature | Primary Modules | Key Tests |
| --- | --- | --- |
| Home Library, Local Folders, Templates & Batch Export | `library.rs`, `templates.rs`, `export.rs` | `library::tests::*` (`mounted_folder_scans_multilevel_tree_and_persists`), `templates::tests::*` |
| Freeform Mode (`.mindcraft`) & Enhanced Relationships | `editor.rs`, `canvas.rs`, `interface.rs`, `document.rs` | `editor::tests::freeform_mode_snapshots_positions_guards_xmind_and_restores_tree`, `editor::tests::enhanced_relationship_styles_flip_and_reset_undo_cleanly` |
| Bidirectional Markdown Sync | `md_sync.rs`, `editor.rs`, `interface.rs` | `md_sync::tests::frontmatter_round_trip_and_bidirectional_write_and_external_reload` |
| Topic Inline Rich Text & Markdown Notes Preview | `rich_text.rs`, `canvas.rs`, `topic_inspector.rs`, `interface.rs` | `rich_text::tests::*` |
| Multi-Tab & Global Shortcuts | `workspace.rs` | `workspace::tests::command_shortcuts_switch_and_close_tabs` |
| Editor 44pt Toolbar (incl. `自由模式` + `灵活自由主题` switches with warning band), 28pt Status Bar & Sidebars | `interface.rs`, `editor.rs`, `map_inspector.rs` | `interface::chrome_tests::*` |
| Mind Map Canvas, Layout Cache & Layouts | `canvas.rs`, `layouts.rs`, `navigation.rs`, `zones.rs` | `canvas::tests::*` (`layout_cache_hits_*`, `drag_preview_*`, `large_3000_node_*`), `layouts::tests::*`, `editor::zones::tests::*` |
| Format Inspector (2-tab `样式`/`画布`) & Font Catalog | `format_sidebar.rs`, `topic_inspector.rs`, `map_inspector.rs`, `fonts.rs` | `editor::format_sidebar::tests::*`, `fonts::tests::*` |
| Branch Styles (5 line shapes × 7 arrow ends × 6 line patterns) | `canvas.rs` (`branch_rail`, `draw_endpoint`, `patterned_line`, `dashed_polyline`), `format_sidebar.rs`, `topic_inspector.rs`, `export.rs` | `canvas::tests::every_branch_option_in_the_inspector_is_handled_by_the_painter`, `canvas::tests::dash_patterns_keep_their_own_rhythm`, `canvas::tests::bracket_rail_sits_next_to_the_parent_and_siblings_share_it` |
| Slide Sidebar & Preview | `slide_sidebar.rs` | `editor::slide_sidebar::tests::*` |
| Fullscreen Pitch Player (themed deck, aspect letterbox, breadcrumbs, notes, auto-hiding chrome) | `pitch.rs`, `slide_sidebar.rs` | `pitch::tests::*` |
| Outliner | `outliner.rs`, `editor.rs` | `editor::tests::outliner_indent_outdent_and_move_sibling_undo_cleanly` |
| Sibling Reordering (右键 `上移`/`下移`, `⌥↑`/`⌥↓`) | `canvas.rs`, `navigation.rs`, `editor.rs` | `canvas::tests::reorder_target_steps_one_slot_inside_the_painted_lane`, `editor::tests::option_arrows_step_the_topic_inside_its_painted_lane` |
| Drag Reordering (gap band, near-miss guard, edge auto-scroll) | `canvas.rs` | `canvas::tests::dropping_between_siblings_reorders_and_a_near_miss_does_not_detach` |
| Gantt Chart (Real Calendar Dates) | `gantt.rs`, `task_sidebar.rs` | `gantt::tests::*`, `editor::task_sidebar::tests::*` |
| Search & Replace | `search_sidebar.rs` | `editor::search_sidebar::tests::*` |
| Settings Modal (macOS Left-Rail) | `settings.rs` | `settings::tests::*` |
| `.xmind` Persistence, Thumbnails & Export Suite (Vector PDF, MD Assets, Auto-Expand, Batch) | `document.rs`, `import.rs`, `export.rs`, `pdf_export.rs` | `document::tests::*`, `import::tests::*`, `export::tests::*` |
| macOS Window & Finder Open | `macos_window.rs` | `macos_window::tests::*` |
| Hand-drawn & Tapered Figures, Topic Overlap | `canvas.rs` (`sketch_phase`, `sketch_branch`, `sketch_passes`, `sketch_outline`, `tapered_branch`, `settle_rect`, `settle_overlapping_topics`) | `canvas::tests::{hand_drawn_branches_keep_their_shape_at_every_zoom, sketch_outline_wobbles_but_stays_inside_the_topic, tapered_branches_narrow_from_the_parent_to_the_child, floating_topics_only_lie_on_top_of_each_other_when_the_sheet_allows_it, settling_keeps_x_and_moves_a_topic_to_the_side_it_leans_to}` |
