use openbeats_app::midi::*;

#[test]
fn parses_messages() {
    assert_eq!(
        parse(&[0x90, 60, 127]),
        Some(MidiEvent::On {
            pitch: 60,
            velocity: 1.0
        })
    );
    assert_eq!(parse(&[0x91, 60, 0]), Some(MidiEvent::Off { pitch: 60 }));
    assert_eq!(parse(&[0x80, 61, 40]), Some(MidiEvent::Off { pitch: 61 }));
    assert_eq!(
        parse(&[0xb0, 64, 100]),
        Some(MidiEvent::Sustain { down: true })
    );
    assert_eq!(
        parse(&[0xb3, 7, 127]),
        Some(MidiEvent::Cc {
            controller: 7,
            value: 1.0,
            channel: 3
        })
    );
    assert_eq!(parse(&[0xf8]), None);
    assert_eq!(parse(&[0xe0, 0, 64]), None);
}

#[test]
fn takes_snap_and_respect_the_pedal() {
    let mut t = Take::new(1.0);
    assert!(t.note_on(60, 0.5, 0.2).is_empty());
    let done = t.note_off(60, 1.6);
    assert_eq!(
        done,
        vec![RecordedNote {
            pitch: 60,
            start: 0.0,
            len: 1.0,
            vel: 0.5
        }]
    );

    t.sustain(true, 2.0);
    t.note_on(62, 0.8, 2.0);
    assert!(t.note_off(62, 2.5).is_empty(), "held by the pedal");
    let done = t.sustain(false, 4.1);
    assert_eq!(done[0].len, 2.0);

    let mut raw = Take::new(0.0);
    raw.note_on(64, 1.0, 1.25);
    // Re-striking a held key ends the first note.
    let ended = raw.note_on(64, 1.0, 2.0);
    assert_eq!(ended[0].len, 0.75);
    assert_eq!(raw.finish(3.0).len(), 1);
}

#[test]
fn takes_wrap_into_the_pattern() {
    let mut p = openbeats_app::model::ProjectFile::parse(include_str!("fixtures/demo.synthra"))
        .unwrap()
        .project;
    let ch = p.channels[0].id.clone();
    let len = p.pattern_steps(&p.current_pattern) as f64;
    let before = p.notes(&ch).len();
    p.write_take(
        &ch,
        &[RecordedNote {
            pitch: 72,
            start: len + 3.0,
            len: 0.5,
            vel: 0.7,
        }],
    );
    let n = p.notes(&ch).last().unwrap();
    assert_eq!((p.notes(&ch).len(), n.start, n.len), (before + 1, 3.0, 0.5));
}

#[test]
fn midi_learn_links_and_drives_knobs() {
    let mut p = openbeats_app::model::ProjectFile::parse(include_str!("fixtures/demo.synthra"))
        .unwrap()
        .project;
    let ch = p.channels[0].id.clone();
    let pan = Target::Channel {
        id: ch.clone(),
        param: "pan",
    };
    learn(&mut p, 10, 0, &pan);
    assert_eq!(link_label(&p, &pan).as_deref(), Some("CC 10 · ch 1"));
    assert!(apply_cc(&mut p, 10, 0, 64.0 / 127.0));
    assert_eq!(p.channels[0].pan, 0.0, "centre detent");
    apply_cc(&mut p, 10, 0, 1.0);
    assert_eq!(p.channels[0].pan, 1.0);
    // The same CC learned onto another knob moves the link.
    let gain = Target::Strip {
        id: 0,
        param: "gain",
    };
    learn(&mut p, 10, 0, &gain);
    assert!(link_label(&p, &pan).is_none());
    apply_cc(&mut p, 10, 0, 0.5);
    assert_eq!(p.strips[0].gain, 0.65);
    assert!(!apply_cc(&mut p, 11, 0, 0.5));
    unlink(&mut p, &gain);
    assert!(link_label(&p, &gain).is_none());
}

mod expression {
    use openbeats_app::midi::{Expression, NoteExpression};

    fn bend(raw: u16) -> [u8; 2] {
        [(raw & 0x7f) as u8, (raw >> 7) as u8]
    }

    fn semis(e: &NoteExpression) -> f32 {
        12.0 * e.bend.log2()
    }

    #[test]
    fn mpe_member_channels_bend_only_their_own_note() {
        let mut x = Expression::default();
        // Two notes, each on its own member channel (2 and 3).
        assert!(x.feed(&[0x91, 60, 100]).is_empty());
        assert!(x.feed(&[0x92, 64, 100]).is_empty());
        // Full bend up on channel 2: +48 semitones for note 60 only.
        let [lsb, msb] = bend(16_383);
        let out = x.feed(&[0xe1, lsb, msb]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].pitch, 60);
        assert!((semis(&out[0]) - 48.0).abs() < 0.01, "{}", semis(&out[0]));
        // Pressure on channel 3 reaches note 64, keeping its (zero) bend.
        let out = x.feed(&[0xd2, 127]);
        assert_eq!(
            out,
            vec![NoteExpression {
                pitch: 64,
                bend: 1.0,
                pressure: Some(1.0)
            }]
        );
    }

    #[test]
    fn the_master_channel_moves_every_note_and_adds_to_member_bends() {
        let mut x = Expression::default();
        x.feed(&[0x91, 60, 100]);
        x.feed(&[0x92, 64, 100]);
        let [lsb, msb] = bend(8192 + 4096); // half up on channel 2: +24
        x.feed(&[0xe1, lsb, msb]);
        let [lsb, msb] = bend(16_383); // full up on channel 1 (master): +2
        let mut out = x.feed(&[0xe0, lsb, msb]);
        out.sort_by_key(|e| e.pitch);
        assert_eq!(out.len(), 2);
        assert!((semis(&out[0]) - 26.0).abs() < 0.01, "{}", semis(&out[0]));
        assert!((semis(&out[1]) - 2.0).abs() < 0.01, "{}", semis(&out[1]));
    }

    #[test]
    fn a_plain_keyboard_wheel_bends_by_two_semitones_and_centre_is_no_bend() {
        let mut x = Expression::default();
        x.feed(&[0x90, 60, 100]);
        let [lsb, msb] = bend(0);
        let out = x.feed(&[0xe0, lsb, msb]);
        assert!((semis(&out[0]) + 2.0).abs() < 0.01);
        let [lsb, msb] = bend(8192);
        assert_eq!(x.feed(&[0xe0, lsb, msb])[0].bend, 1.0);
        // Released notes are no longer bent; poly aftertouch names its note.
        x.feed(&[0x80, 60, 0]);
        assert!(x.feed(&[0xe0, lsb, msb]).is_empty());
        assert_eq!(x.feed(&[0xa0, 67, 64])[0].pitch, 67);
        // A member channel bent before its note starts bends it at once.
        let [lsb, msb] = bend(16_383);
        x.feed(&[0xe3, lsb, msb]);
        let out = x.feed(&[0x93, 50, 90]);
        assert_eq!(out.len(), 1);
        assert!((semis(&out[0]) - 48.0).abs() < 0.01);
        // Garbage is ignored.
        assert!(x.feed(&[]).is_empty());
        assert!(x.feed(&[0xe0, 1]).is_empty());
    }
}
