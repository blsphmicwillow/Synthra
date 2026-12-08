use openbeats_app::library;
use openbeats_app::old_app::{self, Store};
use std::path::{Path, PathBuf};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("synthra-oldapp-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn names(dir: &Path) -> Vec<String> {
    let mut n: Vec<String> = library::list(dir).into_iter().map(|e| e.name).collect();
    n.sort();
    n
}

#[test]
fn webkit_projects_list_is_imported_once() {
    let root = temp_dir("webkit");
    // WebKitGTK's layout under the old app's data folder.
    let store = root.join("localstorage");
    std::fs::create_dir_all(&store).unwrap();
    std::fs::copy(
        fixture("old-webkit.localstorage"),
        store.join("tauri_localhost_0.localstorage"),
    )
    .unwrap();
    // This app's own folders sit beside it and are not scanned as web data.
    let lib = root.join("projects");
    assert_eq!(
        old_app::find_stores(std::slice::from_ref(&root)),
        vec![Store::Sqlite(store.join("tauri_localhost_0.localstorage"))]
    );

    let report = old_app::import_once(&lib, std::slice::from_ref(&root)).unwrap();
    let mut imported = report.imported.clone();
    imported.sort();
    assert_eq!(imported, ["Café sketch", "Late Night"]);
    assert_eq!(report.skipped, ["Broken one"]);
    assert_eq!(
        names(&lib),
        ["Café sketch", "Late Night"],
        "no second Tutorial"
    );
    let late = library::list(&lib)
        .into_iter()
        .find(|e| e.name == "Late Night")
        .unwrap();
    assert_eq!(library::load(&lib, &late.id).unwrap().bpm, 100.0);

    // Once only, even if the user later deletes an imported song.
    library::delete(&lib, &late.id).unwrap();
    assert_eq!(old_app::import_once(&lib, &[root]), None);
    assert_eq!(names(&lib), ["Café sketch"]);
}

#[test]
fn songs_that_only_reached_the_write_ahead_log_are_found() {
    let root = temp_dir("wal");
    let deep = root.join("storage/abc/def/LocalStorage");
    std::fs::create_dir_all(&deep).unwrap();
    std::fs::copy(
        fixture("old-webkit-wal.localstorage"),
        deep.join("localstorage.sqlite3"),
    )
    .unwrap();
    std::fs::copy(
        fixture("old-webkit-wal.localstorage-wal"),
        deep.join("localstorage.sqlite3-wal"),
    )
    .unwrap();
    let lib = root.join("projects");
    let report = old_app::import_once(&lib, &[root]).unwrap();
    assert_eq!(report.imported, ["Only in the log"]);
}

#[test]
fn a_song_saved_in_this_app_is_not_overwritten() {
    let root = temp_dir("keep");
    std::fs::copy(
        fixture("old-webkit.localstorage"),
        root.join("tauri_localhost_0.localstorage"),
    )
    .unwrap();
    let lib = root.join("projects");
    let mut mine = library::blank_project();
    mine.bpm = 77.0;
    library::save(&lib, &mine, "Late Night").unwrap();
    let report = old_app::import_once(&lib, &[root]).unwrap();
    assert_eq!(report.imported, ["Café sketch"]);
    let late = library::list(&lib)
        .into_iter()
        .find(|e| e.name == "Late Night")
        .unwrap();
    assert_eq!(library::load(&lib, &late.id).unwrap().bpm, 77.0);
}

fn varint(out: &mut Vec<u8>, mut v: usize) {
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

#[test]
fn webview2_projects_list_is_imported() {
    let root = temp_dir("webview2");
    let dir = root.join("EBWebView/Default/Local Storage/leveldb");
    std::fs::create_dir_all(&dir).unwrap();
    let demo: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/demo.synthra")).unwrap();
    let list = serde_json::json!([
        {"id": "prj_1", "name": "Window song", "updatedAt": 5, "project": demo["project"]},
        {"id": "prj_2", "name": "Second song", "updatedAt": 6, "project": demo["project"]},
    ])
    .to_string();
    let key = b"_http://tauri.localhost\0\x01openbeats.projects.v1".to_vec();
    let mut value = vec![0u8];
    for u in list.encode_utf16() {
        value.extend_from_slice(&u.to_le_bytes());
    }
    let mut batch = 7u64.to_le_bytes().to_vec();
    batch.extend_from_slice(&1u32.to_le_bytes());
    batch.push(1);
    varint(&mut batch, key.len());
    batch.extend_from_slice(&key);
    varint(&mut batch, value.len());
    batch.extend_from_slice(&value);
    // Split into log fragments across 32 KiB blocks, as LevelDB writes it.
    let mut log = Vec::new();
    let mut rest = batch.as_slice();
    let mut first = true;
    while !rest.is_empty() {
        let room = 32_768 - log.len() % 32_768 - 7;
        let (part, tail) = rest.split_at(room.min(rest.len()));
        let kind = match (first, tail.is_empty()) {
            (true, true) => 1,
            (true, false) => 2,
            (false, false) => 3,
            (false, true) => 4,
        };
        log.extend_from_slice(&[0, 0, 0, 0]);
        log.extend_from_slice(&(part.len() as u16).to_le_bytes());
        log.push(kind);
        log.extend_from_slice(part);
        rest = tail;
        first = false;
    }
    assert!(log.len() > 32_768, "the record spans blocks");
    std::fs::write(dir.join("000003.log"), log).unwrap();

    let lib = root.join("projects");
    let report = old_app::import_once(&lib, &[root]).unwrap();
    assert_eq!(report.imported, ["Window song", "Second song"]);
}

#[test]
fn nothing_to_import_writes_the_marker_and_reports_nothing() {
    let root = temp_dir("none");
    let lib = root.join("projects");
    assert_eq!(old_app::import_once(&lib, &[root.join("missing")]), None);
    assert!(lib.join(old_app::MARKER).exists());
}
