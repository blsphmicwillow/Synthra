//! Brings over what the retired Tauri app kept inside its web view.
//!
//! The old app's Projects list lived in the web view's localStorage
//! (`openbeats.projects.v1`), not in files. An automatic update installs this
//! app over the old one without a chance to save those songs. So the first
//! time this app starts, it looks for that storage and copies every song in
//! it into the Projects library:
//!
//! - Linux (WebKitGTK) and macOS (WKWebView) keep localStorage in SQLite, in
//!   an `ItemTable` whose values are UTF-16 text.
//! - Windows (WebView2) keeps it in LevelDB, under keys of the form
//!   `_<origin>\0\x01<key>`, with values that start with 0 (UTF-16) or 1
//!   (Latin-1).
//!
//! The web view's files are only read, never changed. A marker file in the
//! library folder records that the import ran, so it runs once.

pub mod leveldb;
pub mod sqlite;

use crate::model::Project;
use std::path::{Path, PathBuf};

/// The localStorage key of the old Projects list.
pub const LIBRARY_KEY: &str = "openbeats.projects.v1";
/// Written to the library folder once the import has run.
pub const MARKER: &str = ".imported-from-tauri";

/// Folders a scan looks at, at most.
const MAX_VISITED: usize = 20_000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    /// Songs copied into the library.
    pub imported: Vec<String>,
    /// Songs that could not be read, by name.
    pub skipped: Vec<String>,
}

/// Where the old app's web view kept its data on this system.
pub fn default_roots() -> Vec<PathBuf> {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let home = env("HOME").or_else(|| env("USERPROFILE"));
    let mut roots = Vec::new();
    const ID: &str = "studio.openbeats.app";
    if cfg!(target_os = "windows") {
        for base in [env("LOCALAPPDATA"), env("APPDATA")].into_iter().flatten() {
            roots.push(base.join(ID));
        }
    } else if cfg!(target_os = "macos") {
        if let Some(h) = &home {
            roots.push(h.join("Library/WebKit").join(ID));
            roots.push(h.join("Library/WebKit/openbeats"));
        }
    } else {
        let data = env("XDG_DATA_HOME").or_else(|| home.as_ref().map(|h| h.join(".local/share")));
        if let Some(d) = data {
            roots.push(d.join(ID));
            roots.push(d.join("openbeats"));
        }
    }
    roots
}

/// localStorage stores found under `roots`.
#[derive(Clone, Debug, PartialEq)]
pub enum Store {
    Sqlite(PathBuf),
    LevelDb(PathBuf),
}

pub fn find_stores(roots: &[PathBuf]) -> Vec<Store> {
    let mut out = Vec::new();
    let mut visited = 0;
    let mut stack: Vec<(PathBuf, u32)> = roots.iter().map(|r| (r.clone(), 0)).collect();
    while let Some((dir, depth)) = stack.pop() {
        visited += 1;
        if visited > MAX_VISITED {
            break;
        }
        let Ok(read) = std::fs::read_dir(&dir) else {
            continue;
        };
        for item in read.flatten() {
            let path = item.path();
            let name = item.file_name().to_string_lossy().into_owned();
            let Ok(kind) = item.file_type() else { continue };
            if kind.is_dir() {
                // This app's own folders hold songs and media, not web data.
                if matches!(name.as_str(), "projects" | "playlist-media" | "media") {
                    continue;
                }
                if name.eq_ignore_ascii_case("leveldb")
                    && dir
                        .file_name()
                        .is_some_and(|p| p.eq_ignore_ascii_case("Local Storage"))
                {
                    out.push(Store::LevelDb(path));
                } else if depth < 8 {
                    stack.push((path, depth + 1));
                }
            } else if kind.is_file()
                && (name.ends_with(".localstorage") || name == "localstorage.sqlite3")
            {
                out.push(Store::Sqlite(path));
            }
        }
    }
    out.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
    out
}

/// The Projects list's JSON text in one store, if it has one.
pub fn read_library(store: &Store) -> Result<Option<String>, String> {
    match store {
        Store::Sqlite(path) => {
            let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
            let mut wal_path = path.clone().into_os_string();
            wal_path.push("-wal");
            let wal = std::fs::read(PathBuf::from(wal_path)).ok();
            let db = sqlite::Db::open(&bytes, wal.as_deref())?;
            for row in db.rows("ItemTable")? {
                let key = match row.first() {
                    Some(sqlite::Value::Text(k) | sqlite::Value::Blob(k)) => k,
                    _ => continue,
                };
                if key.as_slice() != LIBRARY_KEY.as_bytes() {
                    continue;
                }
                return Ok(match row.get(1) {
                    Some(sqlite::Value::Blob(v)) => Some(utf16_or_utf8(v)),
                    Some(sqlite::Value::Text(v)) => Some(String::from_utf8_lossy(v).into_owned()),
                    _ => None,
                });
            }
            Ok(None)
        }
        Store::LevelDb(dir) => {
            let suffix_latin1 = [b"\0\x01".as_slice(), LIBRARY_KEY.as_bytes()].concat();
            let mut suffix_utf16 = b"\0\0".to_vec();
            for u in LIBRARY_KEY.encode_utf16() {
                suffix_utf16.extend_from_slice(&u.to_le_bytes());
            }
            let entry = leveldb::find(dir, |k| {
                k.starts_with(b"_") && (k.ends_with(&suffix_latin1) || k.ends_with(&suffix_utf16))
            })?;
            Ok(entry.and_then(|e| e.value).map(|v| chromium_value(&v)))
        }
    }
}

/// WebKit stores localStorage values as UTF-16LE; very old files used UTF-8.
fn utf16_or_utf8(v: &[u8]) -> String {
    if v.len() % 2 == 0 {
        let units: Vec<u16> = v
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        if let Ok(s) = String::from_utf16(&units) {
            if s.trim_start().starts_with(['[', '{']) {
                return s;
            }
        }
    }
    String::from_utf8_lossy(v).into_owned()
}

/// Chromium's localStorage value: a format byte, then UTF-16LE (0) or
/// Latin-1 (1).
fn chromium_value(v: &[u8]) -> String {
    match v.split_first() {
        Some((0, rest)) => {
            let units: Vec<u16> = rest
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            String::from_utf16_lossy(&units)
        }
        Some((1, rest)) => rest.iter().map(|&b| b as char).collect(),
        _ => String::from_utf8_lossy(v).into_owned(),
    }
}

/// The songs in a Projects list, newest version of each id.
pub fn parse_library(text: &str) -> (Vec<(String, Project)>, Vec<String>) {
    let mut songs: Vec<(String, f64, Project)> = Vec::new();
    let mut skipped = Vec::new();
    let Ok(serde_json::Value::Array(list)) = serde_json::from_str::<serde_json::Value>(text) else {
        return (Vec::new(), vec!["the old Projects list".into()]);
    };
    for item in list {
        let id = item["id"].as_str().unwrap_or_default().to_string();
        let name = item["name"]
            .as_str()
            .or(item["project"]["name"].as_str())
            .unwrap_or("Untitled")
            .to_string();
        // The old app seeded its own Tutorial; this one has its own.
        if id == crate::library::TUTORIAL_ID {
            continue;
        }
        let updated = item["updatedAt"].as_f64().unwrap_or(0.0);
        match serde_json::from_value::<Project>(item["project"].clone()) {
            Ok(mut project) => {
                project.name = name.clone();
                match songs.iter_mut().find(|(n, _, _)| *n == name) {
                    Some(existing) if existing.1 >= updated => {}
                    Some(existing) => *existing = (name, updated, project),
                    None => songs.push((name, updated, project)),
                }
            }
            Err(_) => skipped.push(name),
        }
    }
    (songs.into_iter().map(|(n, _, p)| (n, p)).collect(), skipped)
}

/// Copies the old app's Projects list into `library` once. Returns `None`
/// when the import already ran or there was nothing to bring over.
pub fn import_once(library: &Path, roots: &[PathBuf]) -> Option<Report> {
    let marker = library.join(MARKER);
    if marker.exists() {
        return None;
    }
    let mut texts: Vec<String> = Vec::new();
    for store in find_stores(roots) {
        if let Ok(Some(text)) = read_library(&store) {
            texts.push(text);
        }
    }
    let mut report = Report::default();
    for text in &texts {
        let (songs, skipped) = parse_library(text);
        report.skipped.extend(skipped);
        for (name, project) in songs {
            if report.imported.contains(&name) {
                continue;
            }
            // A song already in the library under the same name is kept as it
            // is: it was saved by this app, so it is the newer copy.
            if crate::library::list(library).iter().any(|e| e.name == name) {
                continue;
            }
            match crate::library::save(library, &project, &name) {
                Ok(_) => report.imported.push(name),
                Err(_) => report.skipped.push(name),
            }
        }
    }
    // Mark the import done only once the library folder exists, so a failed
    // first run tries again next time.
    if std::fs::create_dir_all(library).is_ok() {
        let _ = std::fs::write(&marker, format!("{}\n", report.imported.len()));
    }
    (!report.imported.is_empty() || !report.skipped.is_empty()).then_some(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chromium_values_in_both_encodings() {
        assert_eq!(chromium_value(b"\x01caf\xe9"), "café");
        let mut utf16 = vec![0u8];
        for u in "[\"é\"]".encode_utf16() {
            utf16.extend_from_slice(&u.to_le_bytes());
        }
        assert_eq!(chromium_value(&utf16), "[\"é\"]");
    }

    #[test]
    fn webkit_values_are_utf16() {
        let mut v = Vec::new();
        for u in "[{\"a\":1}]".encode_utf16() {
            v.extend_from_slice(&u.to_le_bytes());
        }
        assert_eq!(utf16_or_utf8(&v), "[{\"a\":1}]");
        assert_eq!(utf16_or_utf8(b"[1, 2]"), "[1, 2]");
    }
}
