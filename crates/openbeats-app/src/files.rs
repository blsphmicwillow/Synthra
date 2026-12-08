//! Project file names. Synthra saves `.synthra` projects and `.synthrapack`
//! bundles. The older `.obeats` / `.obeatspack` names still open, and saving
//! one writes a `.synthra` file beside it, leaving the old file untouched.

use std::path::{Path, PathBuf};

pub const PROJECT: &str = "synthra";
pub const BUNDLE: &str = "synthrapack";
pub const LEGACY_PROJECT: &str = "obeats";
pub const LEGACY_BUNDLE: &str = "obeatspack";

/// Every extension File ▸ Open reads as a Synthra project or bundle.
pub const OPENABLE: [&str; 5] = [PROJECT, BUNDLE, LEGACY_PROJECT, LEGACY_BUNDLE, "json"];

fn ext(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

/// True for a name Synthra opens itself (not an import such as MIDI).
pub fn is_project(path: &Path) -> bool {
    OPENABLE.contains(&ext(path).as_str())
}

/// True for the old `.obeats` / `.obeatspack` names.
pub fn is_legacy(path: &Path) -> bool {
    matches!(ext(path).as_str(), LEGACY_PROJECT | LEGACY_BUNDLE)
}

/// Where Save writes a project that was opened from `path`: the same file,
/// except that an old `.obeats` (or `.json`) becomes `.synthra` beside it.
pub fn save_path(path: &Path) -> PathBuf {
    if ext(path) == PROJECT {
        path.to_path_buf()
    } else {
        path.with_extension(PROJECT)
    }
}

/// `name.synthra`, for a new file.
pub fn project_name(stem: &str) -> String {
    format!("{stem}.{PROJECT}")
}

/// The first argument that names an existing project file, as passed by the
/// desktop when a `.synthra` (or old `.obeats`) file is double-clicked.
pub fn from_args(args: impl IntoIterator<Item = std::ffi::OsString>) -> Option<PathBuf> {
    args.into_iter()
        .skip(1)
        .map(PathBuf::from)
        .find(|p| is_project(p) && p.is_file())
}
