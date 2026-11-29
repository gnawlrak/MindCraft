# Contributing to MindCraft

Thank you for your interest in contributing to **MindCraft**!

## Development Setup

1. Clone the repository and enter the Rust crate directory:
   ```zsh
   cd app
   ```
2. Run the full test suite (all tests must pass offline with `--locked`):
   ```zsh
   cargo test --locked
   ```
3. Build and run in Release mode:
   ```zsh
   cargo run --release --locked
   ```
4. On macOS, verify the `.app` bundle build and signature:
   ```zsh
   zsh package.zsh
   codesign --verify --strict MindCraft.app
   ```

## Guidelines

- **Keep dependencies minimal**: Avoid adding new crates to `Cargo.toml` unless strictly necessary.
- **Clean-room originality**: All code, icons, templates, and documentation contributed must be original work or properly licensed under permissive terms compatible with MIT.
- **Tests**: Add unit tests for new layout, serialization, import/export, or UI interaction logic.
- **Warnings**: Ensure `cargo test --locked` and `cargo build --release --locked` produce zero crate warnings.
