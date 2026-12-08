use openbeats_app::cli;
use openbeats_app::model::ProjectFile;
use serde_json::Value;
use std::path::PathBuf;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("synthra-cli-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn demo_in(dir: &std::path::Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, include_str!("fixtures/demo.synthra")).unwrap();
    path
}

/// Runs a command; returns (exit code, parsed stdout or Null, stderr).
fn run(args: &[&str]) -> (i32, Value, String) {
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = cli::run(&args, &mut out, &mut err);
    let json = serde_json::from_slice(&out).unwrap_or(Value::Null);
    (code, json, String::from_utf8(err).unwrap())
}

fn load(path: &std::path::Path) -> openbeats_app::model::Project {
    ProjectFile::parse(&std::fs::read_to_string(path).unwrap())
        .unwrap()
        .project
}

#[test]
fn only_known_words_are_commands() {
    let words = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(cli::is_command(&words(&["info", "x.synthra"])));
    assert!(cli::is_command(&words(&["--help"])));
    assert!(!cli::is_command(&words(&[])));
    assert!(!cli::is_command(&words(&["song.synthra"])));
}

#[test]
fn info_and_notes_describe_the_project() {
    let dir = temp_dir("info");
    let path = demo_in(&dir, "demo.synthra");
    let p = path.to_str().unwrap();
    let (code, info, _) = run(&["info", p]);
    assert_eq!(code, 0);
    assert_eq!(info["name"], "Neon Drift (demo)");
    assert_eq!(info["bpm"], 118.0);
    assert!(info["channels"].as_array().unwrap().len() >= 4);

    let (code, notes, _) = run(&["notes", p, "--channel", "kick"]);
    assert_eq!(code, 0, "channel names match without case");
    let channels = notes["channels"].as_object().unwrap();
    assert_eq!(channels.len(), 1);
    let list = channels.values().next().unwrap()["notes"]
        .as_array()
        .unwrap();
    assert!(!list.is_empty());
    let starts: Vec<f64> = list.iter().map(|n| n["start"].as_f64().unwrap()).collect();
    assert!(starts.windows(2).all(|w| w[0] <= w[1]), "sorted by time");
}

#[test]
fn edits_are_saved_and_leave_the_current_pattern_alone() {
    let dir = temp_dir("edit");
    let path = demo_in(&dir, "demo.synthra");
    let p = path.to_str().unwrap();
    let before = load(&path);
    let bass = before.patterns[1].id.clone();

    let (code, added, err) = run(&[
        "add-note",
        p,
        "--channel",
        "Kick",
        "--pitch",
        "40",
        "--start",
        "5",
        "--len",
        "2",
        "--pattern",
        &bass,
        "--vel",
        "0.5",
    ]);
    assert_eq!(code, 0, "{err}");
    let after = load(&path);
    assert_eq!(after.current_pattern, before.current_pattern);
    let kick = after
        .channels
        .iter()
        .find(|c| c.name == "Kick")
        .unwrap()
        .id
        .clone();
    let note = after.pattern(&bass).unwrap().notes[&kick]
        .iter()
        .find(|n| n.id == added["added"].as_str().unwrap())
        .unwrap();
    assert_eq!(
        (note.pitch, note.start, note.len, note.vel),
        (40.0, 5.0, 2.0, 0.5)
    );

    let (code, cleared, _) = run(&["clear-notes", p, "--channel", &kick, "--pattern", &bass]);
    assert_eq!(code, 0);
    assert_eq!(cleared["removed"], 1);
    assert!(load(&path).pattern(&bass).unwrap().notes[&kick].is_empty());

    for (key, value) in [
        ("bpm", "140"),
        ("swing", "0.25"),
        ("name", "Night run"),
        ("loop", "off"),
    ] {
        assert_eq!(run(&["set", p, key, value]).0, 0, "{key}");
    }
    let after = load(&path);
    assert_eq!(after.bpm, 140.0);
    assert_eq!(after.swing, 0.25);
    assert_eq!(after.name, "Night run");
    assert!(!after.loop_enabled);
    assert!(!dir.join("demo.synthra.tmp").exists());
}

#[test]
fn wrong_use_is_refused_without_touching_the_file() {
    let dir = temp_dir("wrong");
    let path = demo_in(&dir, "demo.synthra");
    let p = path.to_str().unwrap();
    let original = std::fs::read(&path).unwrap();
    for args in [
        vec!["set", p, "bpm", "9000"],
        vec!["set", p, "colour", "red"],
        vec![
            "add-note",
            p,
            "--channel",
            "Kick",
            "--pitch",
            "200",
            "--start",
            "0",
            "--len",
            "1",
        ],
        vec![
            "add-note",
            p,
            "--channel",
            "Kick",
            "--pitch",
            "60",
            "--start",
            "0",
        ],
        vec![
            "add-note",
            p,
            "--channel",
            "Kick",
            "--pitch",
            "x",
            "--start",
            "0",
            "--len",
            "1",
        ],
        vec!["render", p, "out.xyz"],
        vec!["info"],
    ] {
        let (code, _, err) = run(&args);
        assert_eq!(code, 2, "{args:?}");
        assert!(err.contains("synthra:"), "{err}");
    }
    let (code, _, err) = run(&["notes", p, "--channel", "Nobody"]);
    assert_eq!(code, 1);
    assert!(err.contains("no channel 'Nobody'"), "{err}");
    let (code, _, _) = run(&["info", dir.join("missing.synthra").to_str().unwrap()]);
    assert_eq!(code, 1);
    assert_eq!(std::fs::read(&path).unwrap(), original);
}

#[test]
fn an_old_obeats_file_is_saved_as_synthra_beside_it() {
    let dir = temp_dir("legacy");
    let path = demo_in(&dir, "old.obeats");
    let original = std::fs::read(&path).unwrap();
    let (code, out, _) = run(&["set", path.to_str().unwrap(), "bpm", "100"]);
    assert_eq!(code, 0);
    assert!(out["saved"].as_str().unwrap().ends_with("old.synthra"));
    assert_eq!(
        std::fs::read(&path).unwrap(),
        original,
        "the old file stays as it was"
    );
    assert_eq!(load(&dir.join("old.synthra")).bpm, 100.0);
}

#[test]
fn render_bounces_the_song_to_a_wav() {
    let dir = temp_dir("render");
    let path = demo_in(&dir, "demo.synthra");
    let wav = dir.join("bounce.wav");
    let (code, out, err) = run(&[
        "render",
        path.to_str().unwrap(),
        wav.to_str().unwrap(),
        "--pattern",
        "--rate",
        "44100",
    ]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out["sample_rate"], 44_100);
    assert!(out["peak"].as_f64().unwrap() > 0.05, "the bounce has sound");
    let bytes = std::fs::read(&wav).unwrap();
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(
        u32::from_le_bytes(bytes[24..28].try_into().unwrap()),
        44_100
    );
}
