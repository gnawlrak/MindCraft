# Development Rules

- **Test Command**: `cargo test --manifest-path "app/Cargo.toml"` (all 168 unit tests must pass without skipped assertions).
- **Release Check**: `cargo check --release --manifest-path "app/Cargo.toml"`.
- **Packaging**: `app/package.zsh` builds the macOS `.app` bundle.
- **UI & Theme Rules**:
  - Keep `ChromePalette`, `LibraryPalette`, `SettingsModal`, `canvas::FOCUS`, and `gantt` aligned on the Coral Red brand accent (`#D9464E` light / `#EB5E66` dark).
  - Do NOT alter `canvas::PALETTES` or `centralTopic` `#3949ab` workbook defaults, as `.xmind` document compatibility and layout tests depend on them.
  - Keep `SidePanel::left("search-navigation")` content inside a bounded child `UiBuilder::new().max_rect(rect)` with `clip_rect` so `resizable(true)` never drifts across frames.
  - Keep `doc-tabs` rendered strictly inside `Editor::update_workspace`'s `tab_bar` callback (below `editor-toolbar`) so macOS traffic lights (`x=20..74, y=15..29`) are never overlapped.
