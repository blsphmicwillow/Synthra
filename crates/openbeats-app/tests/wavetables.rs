use openbeats_app::model::ProjectFile;
use openbeats_app::{bundle, media, render, wavetables};

fn demo() -> openbeats_app::model::Project {
    ProjectFile::parse(include_str!("fixtures/demo.synthra"))
        .unwrap()
        .project
}

/// A two-frame table (sine, then saw) as a 16-bit mono WAV.
fn table_wav() -> Vec<u8> {
    let n = openbeats_audio::wavetable::FRAME;
    let mut samples = Vec::with_capacity(n * 2);
    for i in 0..n {
        samples.push((std::f32::consts::TAU * i as f32 / n as f32).sin() * 0.8);
    }
    for i in 0..n {
        samples.push((2.0 * i as f32 / n as f32 - 1.0) * 0.8);
    }
    openbeats_audio::export::wav_bytes(&samples, 48_000, 1, 16)
}

#[test]
fn wavetable_channels_play_their_table_and_travel_in_bundles() {
    let media_dir = std::env::temp_dir().join(format!("synthra-wt-media-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&media_dir);
    std::env::set_var("OPENBEATS_MEDIA_DIR", &media_dir);

    let mut project = demo();
    let lead = project
        .channels
        .iter()
        .find(|c| c.name == "Lead")
        .unwrap()
        .id
        .clone();
    project
        .channels
        .iter_mut()
        .find(|c| c.id == lead)
        .unwrap()
        .preset = "wavetable".into();

    // With no file of its own the channel plays the built-in table.
    let mut snapshot = openbeats_audio::sequencer::PlaybackProject::from_json(
        &openbeats_app::playback::song_snapshot_json(&project, 0).to_string(),
    )
    .unwrap();
    openbeats_app::playback::attach_samples(&project, &mut snapshot.channels);
    let ch = snapshot.channels.iter().find(|c| c.id == lead).unwrap();
    assert_eq!(ch.wavetable.as_ref().unwrap().frames(), 8);
    // Other channels carry no table.
    assert!(snapshot
        .channels
        .iter()
        .filter(|c| c.id != lead)
        .all(|c| c.wavetable.is_none()));

    let imported = media::import_bytes("morph.wav", table_wav()).unwrap();
    wavetables::load(&mut project, &lead, &imported).unwrap();
    let model = project.channels.iter().find(|c| c.id == lead).unwrap();
    assert_eq!(
        wavetables::own_table_name(model).as_deref(),
        Some("morph.wav")
    );
    assert_eq!(wavetables::table_for(model).frames(), 2);
    assert!(bundle::media_refs(&project)
        .iter()
        .any(|r| r["hash"] == imported.media_ref["hash"]));

    let audio = render::render(&project, render::Range::Song, |_| true).unwrap();
    assert!(render::peak(&audio) > 0.05);

    // A file that is not audio is refused and changes nothing.
    let bad = media::import_bytes("notes.wav", b"RIFF not really".to_vec());
    if let Ok(bad) = bad {
        let before = project.clone();
        assert!(wavetables::load(&mut project, &lead, &bad).is_err());
        assert_eq!(project, before);
    }

    wavetables::use_builtin(&mut project, &lead);
    let model = project.channels.iter().find(|c| c.id == lead).unwrap();
    assert_eq!(wavetables::own_table_name(model), None);
    assert_eq!(wavetables::table_for(model).frames(), 8);
}
