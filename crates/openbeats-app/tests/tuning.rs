use openbeats_app::model::ProjectFile;
use openbeats_app::tuning;
use openbeats_audio::sequencer::PlaybackProject;
use openbeats_audio::tuning::Tuning;

fn demo() -> openbeats_app::model::Project {
    ProjectFile::parse(include_str!("fixtures/demo.synthra"))
        .unwrap()
        .project
}

#[test]
fn a_channel_tuning_is_saved_and_reaches_the_engine() {
    let mut project = demo();
    let id = project.channels[2].id.clone();
    let scale = Tuning::parse_scl("Pelog-ish\n5\n120.0\n270.0\n540.0\n670.0\n2/1\n").unwrap();
    assert!(tuning::set(&mut project, &id, Some(scale.clone())));
    assert!(!tuning::set(&mut project, "nope", None));

    // Through a save and a load.
    let text = ProjectFile::new(project).to_text();
    let project = ProjectFile::parse(&text).unwrap().project;
    assert_eq!(tuning::of(&project.channels[2]), Some(scale.clone()));
    assert_eq!(tuning::of(&project.channels[0]), None);

    let json = openbeats_app::playback::pattern_snapshot_json(&project, 0);
    let snapshot = PlaybackProject::from_json(&json.to_string()).unwrap();
    let tuned = snapshot.channels.iter().find(|c| c.id == id).unwrap();
    assert_eq!(tuned.tuning.as_ref(), Some(&scale));
    assert!(snapshot
        .channels
        .iter()
        .filter(|c| c.id != id)
        .all(|c| c.tuning.is_none()));
}

#[test]
fn a_damaged_tuning_plays_in_standard_tuning() {
    let mut project = demo();
    project.channels[0].extra.insert(
        "tuning".into(),
        serde_json::json!({"name": "bad", "cents": [0.0]}),
    );
    project.channels[1]
        .extra
        .insert("tuning".into(), serde_json::json!("not a tuning"));
    assert_eq!(tuning::of(&project.channels[0]), None);
    assert_eq!(tuning::of(&project.channels[1]), None);
    let json = openbeats_app::playback::pattern_snapshot_json(&project, 0);
    assert!(PlaybackProject::from_json(&json.to_string()).is_ok());
}

#[test]
fn reads_a_scala_file_from_disk() {
    let dir = std::env::temp_dir().join(format!("synthra-tuning-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("just.scl");
    // Latin-1 in the description, as some older files have.
    let bytes = b"! just.scl\nJust intonation (\xe9)\n3\n5/4\n3/2\n2/1\n".to_vec();
    std::fs::write(&path, &bytes).unwrap();
    let t = tuning::load(&path).unwrap();
    assert_eq!(t.name, "Just intonation (é)");
    assert_eq!(t.cents.len(), 3);
    assert!(tuning::load(&dir.join("missing.scl")).is_err());
}
