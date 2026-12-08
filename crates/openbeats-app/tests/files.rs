use openbeats_app::files;
use openbeats_app::library;
use openbeats_app::model::ProjectFile;
use std::path::{Path, PathBuf};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("synthra-files-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn demo() -> openbeats_app::model::Project {
    ProjectFile::parse(include_str!("fixtures/demo.synthra"))
        .unwrap()
        .project
}

#[test]
fn old_names_still_open_and_save_beside_as_synthra() {
    for name in [
        "a.synthra",
        "a.SYNTHRA",
        "a.obeats",
        "a.obeatspack",
        "a.synthrapack",
        "a.json",
    ] {
        assert!(files::is_project(Path::new(name)), "{name}");
    }
    assert!(!files::is_project(Path::new("a.mid")));
    assert!(files::is_legacy(Path::new("x/a.obeats")));
    assert!(!files::is_legacy(Path::new("x/a.synthra")));
    assert_eq!(
        files::save_path(Path::new("x/a.obeats")),
        PathBuf::from("x/a.synthra")
    );
    assert_eq!(
        files::save_path(Path::new("x/a.synthra")),
        PathBuf::from("x/a.synthra")
    );
    assert_eq!(files::project_name("Song"), "Song.synthra");
}

#[test]
fn file_arguments_pick_the_first_project() {
    let dir = temp_dir("args");
    let song = dir.join("song.obeats");
    std::fs::write(&song, "{}").unwrap();
    let args = [
        "synthra",
        "--flag",
        "missing.synthra",
        song.to_str().unwrap(),
    ]
    .map(std::ffi::OsString::from);
    assert_eq!(files::from_args(args), Some(song));
    assert_eq!(
        files::from_args(["synthra"].map(std::ffi::OsString::from)),
        None
    );
}

#[test]
fn library_reads_old_entries_and_moves_them_on_save() {
    let dir = temp_dir("library");
    let mut p = demo();
    p.name = "Old song".into();
    std::fs::write(
        dir.as_path().join("prj_old.obeats"),
        ProjectFile::new(p.clone()).to_text(),
    )
    .unwrap();

    let list = library::list(dir.as_path());
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, "prj_old");
    assert_eq!(
        library::load(dir.as_path(), "prj_old").unwrap().name,
        "Old song"
    );

    // Saving under the same name replaces the entry with a .synthra file.
    let id = library::save(dir.as_path(), &p, "Old song").unwrap();
    assert_eq!(id, "prj_old");
    assert!(dir.as_path().join("prj_old.synthra").exists());
    assert!(!dir.as_path().join("prj_old.obeats").exists());
    assert_eq!(library::list(dir.as_path()).len(), 1);

    library::delete(dir.as_path(), "prj_old").unwrap();
    assert!(library::list(dir.as_path()).is_empty());
}
