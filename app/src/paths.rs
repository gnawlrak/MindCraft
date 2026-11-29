//! Per-user data locations, with a one-time move of state written by builds
//! that still carried the pre-release crate name (`Branchbook`).

use std::fs;
use std::path::{Path, PathBuf};

/// Folder name used under the platform application-data root.
pub const DATA_DIR: &str = "MindCraft";

/// Folder name written by builds whose crate was still called `branchbook`.
const LEGACY_DATA_DIR: &str = "Branchbook";

/// Entries worth carrying over when the folder cannot simply be renamed.
const KNOWN_ENTRIES: [&str; 3] = ["library.json", "recovery", "markers"];

fn base_dir() -> Option<PathBuf> {
    let home = || std::env::var_os("HOME").map(PathBuf::from);
    if cfg!(target_os = "macos") {
        Some(home()?.join("Library/Application Support"))
    } else if cfg!(windows) {
        Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?))
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| home().map(|h| h.join(".local/share")))
    }
}

/// Current data folder, migrating a legacy `Branchbook` folder on first use.
pub fn data_dir() -> Option<PathBuf> {
    let base = base_dir()?;
    let current = base.join(DATA_DIR);
    migrate(&base.join(LEGACY_DATA_DIR), &current);
    Some(current)
}

/// A named sub-folder of [`data_dir`], such as `recovery` or `markers`.
pub fn subdir(name: &str) -> Option<PathBuf> {
    data_dir().map(|dir| dir.join(name))
}

/// Move `legacy` into `current` at most once. Existing data is never overwritten
/// and nothing is deleted that could not be moved: a failed rename falls back to
/// copying the known entries and leaving the original tree in place.
pub fn migrate(legacy: &Path, current: &Path) {
    if current.exists() || !legacy.is_dir() {
        return;
    }
    if let Some(parent) = current.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if fs::rename(legacy, current).is_ok() {
        return;
    }
    if fs::create_dir_all(current).is_err() {
        return;
    }
    for name in KNOWN_ENTRIES {
        copy_entry(&legacy.join(name), &current.join(name));
    }
}

fn copy_entry(from: &Path, to: &Path) {
    if from.is_file() {
        let _ = fs::copy(from, to);
    } else if from.is_dir() && !to.exists() {
        let _ = fs::create_dir_all(to);
        copy_tree(from, to);
    }
}

fn copy_tree(from: &Path, to: &Path) {
    let Ok(entries) = fs::read_dir(from) else {
        return;
    };
    for entry in entries.flatten() {
        let target = to.join(entry.file_name());
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => {
                let _ = fs::create_dir_all(&target);
                copy_tree(&entry.path(), &target);
            }
            _ => {
                let _ = fs::copy(entry.path(), target);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("mindcraft-paths-{name}-{}-{nonce}", std::process::id()))
    }

    #[test]
    fn migrate_moves_legacy_tree_and_never_clobbers_existing_data() {
        let root = scratch("migrate");
        let legacy = root.join(LEGACY_DATA_DIR);
        let current = root.join(DATA_DIR);
        fs::create_dir_all(legacy.join("recovery")).unwrap();
        fs::create_dir_all(legacy.join("markers")).unwrap();
        fs::write(legacy.join("library.json"), b"{\"version\":1}").unwrap();
        fs::write(legacy.join("recovery/autosave.xmind"), b"snapshot").unwrap();
        fs::write(legacy.join("markers/index.json"), b"{\"markers\":{}}").unwrap();

        migrate(&legacy, &current);
        assert!(current.join("library.json").is_file());
        assert!(current.join("recovery/autosave.xmind").is_file());
        assert!(current.join("markers/index.json").is_file());
        assert!(!legacy.exists(), "legacy folder should be gone after the move");

        // A second launch must not resurrect the legacy folder over newer data.
        fs::write(current.join("library.json"), b"{\"version\":2}").unwrap();
        fs::create_dir_all(&legacy).unwrap();
        fs::write(legacy.join("library.json"), b"{\"version\":1}").unwrap();
        migrate(&legacy, &current);
        assert_eq!(fs::read_to_string(current.join("library.json")).unwrap(), "{\"version\":2}");
        assert!(legacy.exists(), "an existing current folder leaves the legacy one alone");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn migrate_is_a_no_op_without_a_legacy_folder() {
        let root = scratch("missing");
        let current = root.join(DATA_DIR);
        migrate(&root.join(LEGACY_DATA_DIR), &current);
        assert!(!current.exists());
    }
}
